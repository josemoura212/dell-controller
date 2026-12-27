use std::io::{self, Write};
use std::process::{Command, ExitCode};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use ksni::blocking::TrayMethods;
use ksni::menu::{RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Icon, MenuItem, ToolTip, Tray};

const DELL: &str = "/usr/local/bin/dell";
const INTERVALO: Duration = Duration::from_secs(1);
const LADO: i32 = 64;
/// Cabeça branca e olhos pretos: o quanto falta para o branco diz onde pintar o olho.
/// Gerado de `assets/bandeja.svg` por `ferramentas/gerar-icone.sh`.
const ICONE: &[u8] = include_bytes!("../assets/bandeja-64.argb");

type Cor = [u8; 3];

/// Cores que dependem do fundo da barra.
#[derive(Debug)]
struct Tema {
    cabeca: Cor,
    apagado: Cor,
}

const BARRA_ESCURA: Tema = Tema {
    cabeca: [0xF1, 0xF3, 0xF5],
    apagado: [0, 0, 0],
};
const BARRA_CLARA: Tema = Tema {
    cabeca: [0x1A, 0x1D, 0x23],
    apagado: [0x7A, 0x82, 0x90],
};
const ROXO: Cor = [0xA0, 0x00, 0xFF];
const VERDE_NEON: Cor = [0x39, 0xFF, 0x14];

const MODOS: [(&str, &str); 3] = [
    ("Silêncio", "silencio"),
    ("Automático", "auto"),
    ("Máximo", "max"),
];
const LUZES: [(&str, &str); 10] = [
    ("Branca", "fixa FFFFFF"),
    ("Vermelha", "fixa FF0000"),
    ("Laranja", "fixa FF6000"),
    ("Verde", "fixa 00FF00"),
    ("Azul", "fixa 0000FF"),
    ("Roxa", "fixa 8000FF"),
    ("Respirar azul", "respirar 0000FF"),
    ("Espectro", "espectro"),
    ("Arco-íris", "arcoiris"),
    ("Apagada", "apagada"),
];
const BRILHOS: [(&str, &str); 4] = [("25%", "25"), ("50%", "50"), ("75%", "75"), ("100%", "100")];
const VELOCIDADES: [(&str, &str); 3] =
    [("Lenta", "lenta"), ("Média", "media"), ("Rápida", "rapida")];

fn campo<'a>(status: &'a str, nome: &str) -> &'a str {
    status
        .split_whitespace()
        .filter_map(|par| par.split_once('='))
        .find(|(chave, _)| *chave == nome)
        .map_or("-", |(_, valor)| valor)
}

fn misturar(de: Cor, para: Cor, parte: u8) -> Cor {
    let peso = u32::from(parte);
    let resto = u32::from(u8::MAX.saturating_sub(parte));
    let canal = |a: u8, b: u8| {
        let soma = u32::from(a)
            .saturating_mul(resto)
            .saturating_add(u32::from(b).saturating_mul(peso));
        u8::try_from(soma / 255).unwrap_or(u8::MAX)
    };
    let ([r0, g0, b0], [r1, g1, b1]) = (de, para);
    [canal(r0, r1), canal(g0, g1), canal(b0, b1)]
}

fn cor_dos_olhos(status: Option<&str>, apagado: Cor) -> Cor {
    let Some(status) = status else {
        return apagado;
    };
    if campo(status, "modo") == "max" {
        return VERDE_NEON;
    }
    if matches!(campo(status, "luz"), "-" | "apagada") {
        return apagado;
    }
    let brilho: u32 = campo(status, "brilho").parse().unwrap_or(0);
    let parte = u8::try_from(brilho.saturating_mul(255) / 100).unwrap_or(u8::MAX);
    misturar(apagado, ROXO, parte)
}

fn pintar(olhos: Cor, cabeca: Cor) -> Vec<u8> {
    let (pontos, _) = ICONE.as_chunks::<4>();
    pontos
        .iter()
        .flat_map(|[alfa, claro, ..]| {
            let [r, g, b] = misturar(olhos, cabeca, *claro);
            [*alfa, r, g, b]
        })
        .collect()
}

fn resumo(status: Option<&str>) -> Vec<String> {
    let Some(status) = status else {
        return vec!["Serviço desligado".to_owned()];
    };
    let ver = |nome| campo(status, nome);
    let mut linhas = vec![
        format!(
            "Processador: {} °C · {} MHz · limite {} W",
            ver("cpu_c"),
            ver("cpu_mhz"),
            ver("limite_w")
        ),
        format!(
            "Placa: {} °C · {} MHz · {} de {} W",
            ver("gpu_c"),
            ver("gpu_mhz"),
            ver("gpu_w"),
            ver("gpu_limite_w")
        ),
        format!("Ventoinhas: {} e {} rpm", ver("cpu_rpm"), ver("gpu_rpm")),
    ];
    if ver("corte") == "sim" {
        linhas.push("Proteção de calor ligada".to_owned());
    }
    linhas
}

#[derive(Debug)]
struct Bandeja {
    comandos: Sender<Option<String>>,
    status: Option<String>,
    tema: &'static Tema,
}

impl Bandeja {
    fn enviar(&self, comando: Option<String>) {
        // Canal fechado é o programa encerrando.
        let _ = self.comandos.send(comando);
    }

    fn opcoes(
        &self,
        nome: &'static str,
        opcoes: &'static [(&'static str, &'static str)],
    ) -> MenuItem<Self> {
        let atual = self.status.as_deref().map_or("-", |s| campo(s, nome));
        let selected = opcoes
            .iter()
            .position(|(_, valor)| valor.replace(' ', ":") == atual)
            .unwrap_or(usize::MAX);
        RadioGroup {
            selected,
            select: Box::new(move |bandeja: &mut Self, indice| {
                if let Some((_, valor)) = opcoes.get(indice) {
                    bandeja.enviar(Some(format!("{nome} {valor}")));
                }
            }),
            options: opcoes
                .iter()
                .map(|(texto, _)| RadioItem {
                    label: (*texto).to_owned(),
                    enabled: self.status.is_some(),
                    ..Default::default()
                })
                .collect(),
        }
        .into()
    }
}

fn submenu(texto: &str, item: MenuItem<Bandeja>) -> MenuItem<Bandeja> {
    SubMenu {
        label: texto.to_owned(),
        submenu: vec![item],
        ..Default::default()
    }
    .into()
}

impl Tray for Bandeja {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "dell-controller".to_owned()
    }

    fn title(&self) -> String {
        "Dell Controller".to_owned()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon {
            width: LADO,
            height: LADO,
            data: pintar(
                cor_dos_olhos(self.status.as_deref(), self.tema.apagado),
                self.tema.cabeca,
            ),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Dell Controller".to_owned(),
            description: resumo(self.status.as_deref()).join("\n"),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut itens: Vec<MenuItem<Self>> = resumo(self.status.as_deref())
            .into_iter()
            .map(|label| {
                StandardItem {
                    label,
                    enabled: false,
                    ..Default::default()
                }
                .into()
            })
            .collect();
        itens.extend([
            MenuItem::Separator,
            self.opcoes("modo", &MODOS),
            MenuItem::Separator,
            submenu("Luz do teclado", self.opcoes("luz", &LUZES)),
            submenu(
                "Velocidade dos efeitos",
                self.opcoes("velocidade", &VELOCIDADES),
            ),
            submenu("Brilho", self.opcoes("brilho", &BRILHOS)),
            MenuItem::Separator,
            StandardItem {
                label: "Fechar o ícone".to_owned(),
                activate: Box::new(|bandeja: &mut Self| bandeja.enviar(None)),
                ..Default::default()
            }
            .into(),
        ]);
        itens
    }
}

fn dell(comando: &str) -> Result<String> {
    let saida = Command::new(DELL)
        .args(comando.split_whitespace())
        .output()
        .with_context(|| format!("chamar {DELL}"))?;
    if !saida.status.success() {
        bail!("{}", String::from_utf8_lossy(&saida.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&saida.stdout).trim().to_owned())
}

fn tema_do_sistema() -> &'static Tema {
    let saida = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output();
    // Sem gsettings não há como saber o tema: fica o ícone para barra escura.
    if saida.is_ok_and(|saida| saida.stdout.trim_ascii() == b"'prefer-light'") {
        &BARRA_CLARA
    } else {
        &BARRA_ESCURA
    }
}

fn registrar(mensagem: &str) {
    // Se o próprio stderr falhar, não sobra canal para avisar.
    let _ = writeln!(io::stderr(), "{mensagem}");
}

fn avisar_falha(comando: &str, erro: &str) {
    registrar(&format!("{comando}: {erro}"));
    let aviso = Command::new("notify-send")
        .args(["-a", "Dell Controller", "Comando não aplicado", erro])
        .status();
    if let Err(falha) = aviso {
        registrar(&format!("chamar notify-send: {falha}"));
    }
}

fn rodar() -> Result<()> {
    let (comandos, pedidos) = mpsc::channel();
    let bandeja = Bandeja {
        comandos,
        status: None,
        tema: tema_do_sistema(),
    };
    // A barra pode subir depois deste programa no login.
    let icone = bandeja
        .assume_sni_available(true)
        .spawn()
        .context("criar o ícone na bandeja")?;
    let mut espera = Duration::ZERO;
    let mut falha_anterior = None;
    loop {
        match pedidos.recv_timeout(espera) {
            Ok(Some(comando)) => {
                if let Err(erro) = dell(&comando) {
                    avisar_falha(&comando, &format!("{erro:#}"));
                }
            }
            Ok(None) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        espera = INTERVALO;
        let lido = dell("status");
        let falha = lido.as_ref().err().map(|erro| format!("{erro:#}"));
        if falha != falha_anterior
            && let Some(texto) = &falha
        {
            registrar(&format!("status: {texto}"));
        }
        falha_anterior = falha;
        icone
            .update(|bandeja| {
                bandeja.status = lido.ok();
                bandeja.tema = tema_do_sistema();
            })
            .context("o ícone foi encerrado")?;
    }
}

fn main() -> ExitCode {
    match rodar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            registrar(&format!("erro: {erro:#}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = "modo=auto cpu_c=72 gpu_c=64 cpu_rpm=3200 gpu_rpm=2900 boost=122 \
        limite_w=45 cpu_mhz=3850 luz=fixa:FF6000 brilho=80 gpu_mhz=1920 gpu_w=78 \
        gpu_limite_w=45 corte=sim";

    #[test]
    fn le_os_campos_do_status() {
        assert_eq!(campo(STATUS, "luz"), "fixa:FF6000");
        assert_eq!(campo(STATUS, "cpu_c"), "72");
        assert_eq!(campo(STATUS, "outro"), "-");
    }

    #[test]
    fn resumo_mostra_a_protecao_e_o_servico_desligado() {
        assert_eq!(resumo(Some(STATUS)).len(), 4);
        assert_eq!(resumo(None), ["Serviço desligado"]);
    }

    #[test]
    fn olhos_seguem_o_modo_e_o_brilho() {
        let apagado = BARRA_ESCURA.apagado;
        assert_eq!(cor_dos_olhos(None, apagado), apagado);
        let cor = |status| cor_dos_olhos(Some(status), apagado);
        assert_eq!(cor("modo=auto luz=apagada brilho=100"), apagado);
        assert_eq!(cor("modo=auto luz=espectro brilho=0"), apagado);
        assert_eq!(cor("modo=auto luz=espectro brilho=100"), ROXO);
        assert_eq!(cor("modo=max luz=apagada brilho=0"), VERDE_NEON);
        let [meio, ..] = cor("modo=auto luz=espectro brilho=50");
        assert!((70..=90).contains(&meio), "{meio}");
    }

    #[test]
    fn icone_tem_64_por_64_em_argb() {
        assert_eq!(ICONE.len(), 64 * 64 * 4);
    }
}
