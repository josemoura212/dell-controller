use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use crate::automatico::Automatico;
use crate::{Registro, registrar, servidor};

const DEPOIS_DO_ERRO: Duration = Duration::from_secs(1);
const IMAGENS: &str = "/usr/local/share/dell-controller/avisos";
const TEMPO_CURTO_MS: u32 = 1800;
const TEMPO_LONGO_MS: u32 = 2400;

#[derive(Debug, PartialEq, Eq)]
struct Visto {
    modo: String,
    luz: String,
    perfil: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Aviso {
    titulo: String,
    corpo: String,
    imagem: Option<&'static str>,
    tempo_ms: u32,
}

struct Rotulo {
    titulo: String,
    corpo: &'static str,
    imagem: Option<&'static str>,
}

fn campo<'a>(linha: &'a str, nome: &str) -> Option<&'a str> {
    linha
        .split_whitespace()
        .filter_map(|par| par.split_once('='))
        .find(|(chave, _)| *chave == nome)
        .map(|(_, valor)| valor)
}

fn ler_status(linha: &str) -> Option<Visto> {
    Some(Visto {
        modo: campo(linha, "modo")?.to_owned(),
        luz: campo(linha, "luz")?.to_owned(),
        perfil: campo(linha, "perfil")
            .filter(|nome| *nome != "-")
            .map(str::to_owned),
    })
}

fn ler_mudanca(linha: &str) -> Option<u64> {
    campo(linha, "mudanca")?.parse().ok()
}

fn ler_id(saida: &str) -> Option<u32> {
    saida.trim().parse().ok()
}

fn proximo_visto(resultado: &Result<u64>) -> u64 {
    resultado.as_ref().map_or(0, |mudanca| *mudanca)
}

fn rotulo_do_modo(modo: &str) -> Rotulo {
    let (titulo, corpo, imagem) = match modo {
        "silencio" => ("Silêncio", "Reduz o ruído das ventoinhas", Some("silencio")),
        "auto" => ("Automático", "Ajusta conforme a temperatura", Some("auto")),
        "max" => ("G-Mode", "Ventoinhas no máximo", Some("gmode")),
        outro => (outro, "Modo das ventoinhas", None),
    };
    Rotulo {
        titulo: titulo.to_owned(),
        corpo,
        imagem,
    }
}

fn rotulo_da_luz(luz: &str) -> Rotulo {
    let tipo = luz.split_once(':').map_or(luz, |(tipo, _)| tipo);
    let (titulo, corpo, imagem) = match tipo {
        "fixa" => ("Luz fixa", "Teclado em cor única", "luz"),
        "zonas" => ("Quatro zonas", "Teclado com cor por zona", "luz"),
        "respirar" => ("Respirando", "Luz do teclado pulsando", "luz"),
        "espectro" => ("Espectro", "Luz do teclado muda de cor", "luz"),
        "arcoiris" => ("Arco-íris", "Cores correndo pelo teclado", "luz"),
        "apagada" | "-" => ("Luz apagada", "Teclado sem iluminação", "luz-apagada"),
        outra => (outra, "Luz do teclado", "luz"),
    };
    Rotulo {
        titulo: titulo.to_owned(),
        corpo,
        imagem: Some(imagem),
    }
}

fn montar_aviso(antes: &Visto, agora: &Visto) -> Option<Aviso> {
    let modo_mudou = antes.modo != agora.modo;
    let luz_mudou = antes.luz != agora.luz;
    if !modo_mudou && !luz_mudou {
        return None;
    }
    let modo = rotulo_do_modo(&agora.modo);
    let luz = rotulo_da_luz(&agora.luz);
    let perfil_novo = agora
        .perfil
        .as_deref()
        .filter(|nome| antes.perfil.as_deref() != Some(*nome));
    if let Some(nome) = perfil_novo {
        return Some(Aviso {
            titulo: format!("Perfil: {nome}"),
            corpo: format!("{} · {}", modo.titulo, luz.titulo),
            imagem: modo.imagem,
            tempo_ms: TEMPO_LONGO_MS,
        });
    }
    if modo_mudou && luz_mudou {
        return Some(Aviso {
            titulo: format!("{} · {}", modo.titulo, luz.titulo),
            corpo: modo.corpo.to_owned(),
            imagem: modo.imagem,
            tempo_ms: TEMPO_LONGO_MS,
        });
    }
    let rotulo = if modo_mudou { modo } else { luz };
    Some(Aviso {
        titulo: rotulo.titulo,
        corpo: rotulo.corpo.to_owned(),
        imagem: rotulo.imagem,
        tempo_ms: TEMPO_CURTO_MS,
    })
}

fn notificar(aviso: &Aviso, anterior: Option<u32>) -> Result<Option<u32>> {
    let mut comando = Command::new("notify-send");
    comando.args(["-a", "Dell Controller", "-e", "-p", "-t"]);
    comando.arg(aviso.tempo_ms.to_string());
    if let Some(id) = anterior {
        comando.args(["-r", &id.to_string()]);
    }
    if let Some(nome) = aviso.imagem {
        let caminho = Path::new(IMAGENS).join(format!("{nome}.svg"));
        if caminho.is_file() {
            comando.arg("-i").arg(caminho);
        }
    }
    let saida = comando
        .args([
            "-h",
            "string:x-canonical-private-synchronous:dell-controller",
            "--",
        ])
        .args([&aviso.titulo, &aviso.corpo])
        .stderr(Stdio::inherit())
        .output()
        .context("chamar notify-send")?;
    ensure!(
        saida.status.success(),
        "notify-send terminou com {}",
        saida.status
    );
    Ok(ler_id(&String::from_utf8_lossy(&saida.stdout)))
}

fn consultar(
    visto: u64,
    antes: &mut Option<Visto>,
    id: &mut Option<u32>,
    automatico: &mut Automatico,
) -> Result<u64> {
    let linha = servidor::pedir(&format!("aguardar {visto}"))?;
    let (agora, mudanca) = ler_status(&linha)
        .zip(ler_mudanca(&linha))
        .with_context(|| format!("resposta sem modo, luz ou mudanca: {linha}"))?;
    automatico.volta(&linha);
    let aviso = antes.as_ref().and_then(|antes| montar_aviso(antes, &agora));
    *antes = Some(agora);
    if let Some(aviso) = aviso {
        // Falha do notify-send não pode atrasar a volta do Automatico.
        match notificar(&aviso, *id) {
            Ok(novo) => *id = novo,
            Err(erro) => registrar(&format!("avisos: {erro:#}")),
        }
    }
    Ok(mudanca)
}

pub(crate) fn vigiar() {
    let mut antes = None;
    let mut id = None;
    let mut visto = 0;
    let mut registro = Registro::default();
    let mut automatico = Automatico::iniciar();
    loop {
        let resultado = consultar(visto, &mut antes, &mut id, &mut automatico);
        visto = proximo_visto(&resultado);
        let falhou = resultado.is_err();
        registro.anotar(
            resultado
                .err()
                .map(|erro| format!("avisos: {erro:#}"))
                .into_iter()
                .collect(),
        );
        if falhou {
            thread::sleep(DEPOIS_DO_ERRO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aviso_entre(antes: &str, agora: &str) -> Option<Aviso> {
        montar_aviso(&ler_status(antes).unwrap(), &ler_status(agora).unwrap())
    }

    fn aviso(titulo: &str, corpo: &str, imagem: &'static str, tempo_ms: u32) -> Aviso {
        Aviso {
            titulo: titulo.to_owned(),
            corpo: corpo.to_owned(),
            imagem: Some(imagem),
            tempo_ms,
        }
    }

    #[test]
    fn avisa_cada_modo() {
        let casos = [
            (
                "auto",
                "silencio",
                "Silêncio",
                "Reduz o ruído das ventoinhas",
                "silencio",
            ),
            (
                "max",
                "auto",
                "Automático",
                "Ajusta conforme a temperatura",
                "auto",
            ),
            ("auto", "max", "G-Mode", "Ventoinhas no máximo", "gmode"),
        ];
        for (de, para, titulo, corpo, imagem) in casos {
            let antes = format!("modo={de} luz=fixa:FFFFFF perfil=-");
            let agora = format!("modo={para} luz=fixa:FFFFFF perfil=-");
            assert_eq!(
                aviso_entre(&antes, &agora),
                Some(aviso(titulo, corpo, imagem, TEMPO_CURTO_MS))
            );
        }
    }

    #[test]
    fn avisa_cada_efeito_de_luz() {
        let casos = [
            ("fixa:FFFFFF", "Luz fixa", "Teclado em cor única", "luz"),
            (
                "zonas:FF0000,00FF00,0000FF,FFFF00",
                "Quatro zonas",
                "Teclado com cor por zona",
                "luz",
            ),
            (
                "respirar:0000FF",
                "Respirando",
                "Luz do teclado pulsando",
                "luz",
            ),
            ("espectro", "Espectro", "Luz do teclado muda de cor", "luz"),
            (
                "arcoiris",
                "Arco-íris",
                "Cores correndo pelo teclado",
                "luz",
            ),
            (
                "apagada",
                "Luz apagada",
                "Teclado sem iluminação",
                "luz-apagada",
            ),
        ];
        for (luz, titulo, corpo, imagem) in casos {
            let agora = format!("modo=auto luz={luz}");
            assert_eq!(
                aviso_entre("modo=auto luz=fixa:000000", &agora),
                Some(aviso(titulo, corpo, imagem, TEMPO_CURTO_MS))
            );
        }
    }

    #[test]
    fn avisa_modo_e_luz_juntos() {
        assert_eq!(
            aviso_entre("modo=auto luz=apagada", "modo=max luz=arcoiris"),
            Some(aviso(
                "G-Mode · Arco-íris",
                "Ventoinhas no máximo",
                "gmode",
                TEMPO_LONGO_MS
            ))
        );
        assert_eq!(
            aviso_entre("modo=max luz=fixa:FFFFFF", "modo=silencio luz=apagada"),
            Some(aviso(
                "Silêncio · Luz apagada",
                "Reduz o ruído das ventoinhas",
                "silencio",
                TEMPO_LONGO_MS
            ))
        );
    }

    #[test]
    fn avisa_perfil_aplicado() {
        assert_eq!(
            aviso_entre(
                "modo=auto luz=apagada perfil=-",
                "modo=silencio luz=fixa:FFFFFF perfil=trabalho"
            ),
            Some(aviso(
                "Perfil: trabalho",
                "Silêncio · Luz fixa",
                "silencio",
                TEMPO_LONGO_MS
            ))
        );
        assert_eq!(
            aviso_entre(
                "modo=silencio luz=fixa:FFFFFF perfil=trabalho",
                "modo=max luz=arcoiris perfil=jogo"
            ),
            Some(aviso(
                "Perfil: jogo",
                "G-Mode · Arco-íris",
                "gmode",
                TEMPO_LONGO_MS
            ))
        );
    }

    #[test]
    fn perfil_salvo_sem_mudar_o_estado_nao_avisa() {
        assert_eq!(
            aviso_entre(
                "modo=auto luz=fixa:FFFFFF brilho=80 perfil=-",
                "modo=auto luz=fixa:FFFFFF brilho=80 perfil=jogo"
            ),
            None
        );
        assert_eq!(
            aviso_entre(
                "modo=auto luz=fixa:FFFFFF brilho=80 perfil=-",
                "modo=auto luz=fixa:FFFFFF brilho=20 perfil=jogo"
            ),
            None
        );
    }

    #[test]
    fn sem_o_campo_perfil_ou_com_o_mesmo_perfil_avisa_como_modo() {
        let esperado = Some(aviso(
            "G-Mode",
            "Ventoinhas no máximo",
            "gmode",
            TEMPO_CURTO_MS,
        ));
        assert_eq!(
            aviso_entre("modo=auto luz=apagada", "modo=max luz=apagada"),
            esperado
        );
        assert_eq!(
            aviso_entre(
                "modo=auto luz=apagada perfil=jogo",
                "modo=max luz=apagada perfil=jogo"
            ),
            esperado
        );
    }

    #[test]
    fn nada_mudou_nao_avisa() {
        assert_eq!(
            aviso_entre(
                "modo=auto cpu_c=72 luz=fixa:FFFFFF brilho=80 perfil=-",
                "modo=auto cpu_c=90 luz=fixa:FFFFFF brilho=20 perfil=-"
            ),
            None
        );
    }

    #[test]
    fn le_a_mudanca_no_fim_do_status() {
        let linha = "modo=auto luz=fixa:FFFFFF perfil=- mudanca=17";
        assert_eq!(ler_mudanca(linha), Some(17));
        assert_eq!(ler_mudanca("modo=auto luz=apagada"), None);
        assert_eq!(ler_mudanca("modo=auto mudanca=x"), None);
        assert_eq!(ler_mudanca("erro: comando inválido: aguardar 0"), None);
        assert!(ler_status(linha).is_some());
    }

    #[test]
    fn le_o_id_do_notify_send() {
        assert_eq!(ler_id("42\n"), Some(42));
        assert_eq!(ler_id("  7 "), Some(7));
        assert_eq!(ler_id(""), None);
        assert_eq!(ler_id("abc\n"), None);
        assert_eq!(ler_id("-1"), None);
        assert_eq!(ler_id("99999999999"), None);
    }

    #[test]
    fn recomeca_do_zero_depois_de_erro() {
        assert_eq!(proximo_visto(&Ok(9)), 9);
        assert_eq!(proximo_visto(&Err(anyhow::anyhow!("serviço parado"))), 0);
    }
}
