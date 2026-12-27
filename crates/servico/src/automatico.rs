use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::perfis::Nome;
use crate::{Registro, registrar, servidor};

const ESTABILIDADE: Duration = Duration::from_secs(1);
const ESPERA_MIN: Duration = Duration::from_secs(1);
const ESPERA_MAX: Duration = Duration::from_secs(30);
const FONTES_DE_ENERGIA: &str = "/sys/class/power_supply";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Regras {
    programas: Vec<(String, Nome)>,
    bateria: Option<Nome>,
    tomada: Option<Nome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Origem {
    Programa(String),
    Tomada,
    Bateria,
}

impl Regras {
    fn ler(texto: &str) -> (Self, Vec<String>) {
        let mut regras = Self::default();
        let mut avisos = Vec::new();
        for (indice, linha) in texto.lines().enumerate() {
            let linha = linha.trim();
            if linha.is_empty() || linha.starts_with('#') {
                continue;
            }
            if let Err(erro) = regras.acrescentar(linha) {
                avisos.push(format!(
                    "programas, linha {}: {erro:#}",
                    indice.saturating_add(1)
                ));
            }
        }
        (regras, avisos)
    }

    fn acrescentar(&mut self, linha: &str) -> Result<()> {
        let (chave, valor) = linha.split_once('=').context("falta o \"=\"")?;
        let chave = chave.trim();
        let perfil = Nome::ler(valor.trim())?;
        match chave {
            "" => bail!("classe vazia"),
            "@bateria" => self.bateria = Some(perfil),
            "@tomada" => self.tomada = Some(perfil),
            outra if outra.starts_with('@') => bail!("chave desconhecida: {outra}"),
            classe => self.programas.push((classe.to_lowercase(), perfil)),
        }
        Ok(())
    }

    fn alvo(&self, foco: &str, tomada: Option<bool>) -> Option<(Origem, Nome)> {
        if let Some((_, perfil)) = self.programas.iter().find(|(classe, _)| classe == foco) {
            return Some((Origem::Programa(foco.to_owned()), *perfil));
        }
        match tomada {
            Some(true) => self.tomada.map(|perfil| (Origem::Tomada, perfil)),
            Some(false) => self.bateria.map(|perfil| (Origem::Bateria, perfil)),
            None => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Ativa {
    origem: Origem,
    aplicado: Nome,
    guardado: Option<Nome>,
}

#[derive(Debug)]
struct Decisor {
    foco: String,
    desde: Instant,
    ativa: Option<Ativa>,
}

fn trocar(destino: Nome, atual: Option<Nome>) -> Option<Nome> {
    (atual != Some(destino)).then_some(destino)
}

impl Decisor {
    const fn novo(agora: Instant) -> Self {
        Self {
            foco: String::new(),
            desde: agora,
            ativa: None,
        }
    }

    fn decidir(
        &mut self,
        regras: &Regras,
        foco: &str,
        tomada: Option<bool>,
        perfil: Option<Nome>,
        agora: Instant,
    ) -> Option<Nome> {
        if foco != self.foco {
            foco.clone_into(&mut self.foco);
            self.desde = agora;
        }
        if agora.saturating_duration_since(self.desde) < ESTABILIDADE {
            return None;
        }
        let alvo = regras.alvo(&self.foco, tomada);
        match (self.ativa.take(), alvo) {
            (None, None) => None,
            (None, Some((origem, destino))) => {
                self.ativa = Some(Ativa {
                    origem,
                    aplicado: destino,
                    guardado: perfil,
                });
                trocar(destino, perfil)
            }
            (Some(ativa), None) => {
                let a_mao = perfil != Some(ativa.aplicado);
                if a_mao {
                    None
                } else {
                    ativa.guardado.and_then(|guardado| trocar(guardado, perfil))
                }
            }
            (Some(ativa), Some((origem, destino))) => {
                let a_mao = perfil != Some(ativa.aplicado);
                if a_mao && ativa.origem == origem {
                    self.ativa = Some(ativa);
                    return None;
                }
                self.ativa = Some(Ativa {
                    origem,
                    aplicado: destino,
                    guardado: ativa.guardado,
                });
                trocar(destino, perfil)
            }
        }
    }
}

fn ler_evento(linha: &[u8]) -> Option<String> {
    let resto = linha.trim_ascii_end().strip_prefix(b"activewindow>>")?;
    let classe = resto.split(|byte| *byte == b',').next()?;
    let classe = str::from_utf8(classe).ok()?;
    Some(classe.trim().to_lowercase())
}

fn perfil_do_status(linha: &str) -> Option<&str> {
    linha
        .split_whitespace()
        .find_map(|par| par.strip_prefix("perfil="))
}

fn tomada_ligada(fontes: &[(String, String)]) -> Option<bool> {
    let redes: Vec<bool> = fontes
        .iter()
        .filter(|(tipo, _)| tipo == "Mains")
        .map(|(_, online)| online == "1")
        .collect();
    if redes.is_empty() {
        None
    } else {
        Some(redes.contains(&true))
    }
}

fn ler_fontes() -> Vec<(String, String)> {
    let Ok(pasta) = fs::read_dir(FONTES_DE_ENERGIA) else {
        return Vec::new();
    };
    pasta
        .filter_map(Result::ok)
        .filter_map(|item| {
            let tipo = fs::read_to_string(item.path().join("type")).ok()?;
            let online = fs::read_to_string(item.path().join("online")).ok()?;
            Some((tipo.trim().to_owned(), online.trim().to_owned()))
        })
        .collect()
}

fn caminho_das_regras() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|caminho| caminho.is_absolute())
        .or_else(|| env::var_os("HOME").map(|casa| PathBuf::from(casa).join(".config")))?;
    Some(base.join("dell-controller").join("programas"))
}

#[derive(Debug, Default)]
struct Arquivo {
    caminho: Option<PathBuf>,
    modificado: Option<SystemTime>,
    regras: Regras,
}

impl Arquivo {
    fn atualizar(&mut self) {
        let Some(caminho) = &self.caminho else {
            return;
        };
        let modificado = fs::metadata(caminho)
            .and_then(|dados| dados.modified())
            .ok();
        if modificado == self.modificado {
            return;
        }
        self.modificado = modificado;
        if modificado.is_none() {
            self.regras = Regras::default();
            return;
        }
        match fs::read_to_string(caminho) {
            Ok(texto) => {
                let (regras, avisos) = Regras::ler(&texto);
                for aviso in avisos {
                    registrar(&format!("automático: {aviso}"));
                }
                self.regras = regras;
            }
            Err(erro) => {
                registrar(&format!("automático: ler {}: {erro}", caminho.display()));
                self.regras = Regras::default();
            }
        }
    }
}

fn conectar() -> Result<UnixStream> {
    let instancia = env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .context("HYPRLAND_INSTANCE_SIGNATURE ausente (sem Hyprland?)")?;
    let pasta = env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR ausente")?;
    let caminho = PathBuf::from(pasta)
        .join("hypr")
        .join(instancia)
        .join(".socket2.sock");
    UnixStream::connect(&caminho).with_context(|| format!("conectar em {}", caminho.display()))
}

fn ler_eventos(conexao: UnixStream, envio: &Sender<String>) -> Result<()> {
    let mut leitor = BufReader::new(conexao);
    let mut linha = Vec::new();
    loop {
        linha.clear();
        let lidos = leitor
            .read_until(b'\n', &mut linha)
            .context("ler o socket do Hyprland")?;
        ensure!(lidos != 0, "o socket do Hyprland fechou");
        if let Some(classe) = ler_evento(&linha) {
            envio
                .send(classe)
                .map_err(|_| anyhow!("o receptor de foco parou"))?;
        }
    }
}

fn escutar(envio: &Sender<String>) {
    let mut registro = Registro::default();
    let mut espera = ESPERA_MIN;
    loop {
        let erro = match conectar() {
            Ok(conexao) => {
                espera = ESPERA_MIN;
                ler_eventos(conexao, envio).err()
            }
            Err(erro) => Some(erro),
        };
        if envio.send(String::new()).is_err() {
            return;
        }
        registro.anotar(
            erro.map(|erro| format!("automático: {erro:#}"))
                .into_iter()
                .collect(),
        );
        thread::sleep(espera);
        espera = espera.saturating_mul(2).min(ESPERA_MAX);
    }
}

fn aplicar(perfil: Nome) {
    match servidor::pedir(&format!("perfil usar {perfil}")) {
        Ok(resposta) if resposta == "ok" => {}
        Ok(resposta) => registrar(&format!("automático: perfil {perfil}: {resposta}")),
        Err(erro) => registrar(&format!("automático: perfil {perfil}: {erro:#}")),
    }
}

#[derive(Debug)]
pub(crate) struct Automatico {
    arquivo: Arquivo,
    foco: Receiver<String>,
    foco_atual: String,
    decisor: Decisor,
}

impl Automatico {
    pub(crate) fn iniciar() -> Self {
        let (envio, foco) = mpsc::channel();
        let escuta = thread::Builder::new()
            .name("automatico-hyprland".to_owned())
            .spawn(move || escutar(&envio));
        if let Err(erro) = escuta {
            registrar(&format!(
                "automático: não foi possível ouvir o Hyprland: {erro}"
            ));
        }
        Self {
            arquivo: Arquivo {
                caminho: caminho_das_regras(),
                ..Arquivo::default()
            },
            foco,
            foco_atual: String::new(),
            decisor: Decisor::novo(Instant::now()),
        }
    }

    pub(crate) fn volta(&mut self, status: &str) {
        self.arquivo.atualizar();
        while let Ok(classe) = self.foco.try_recv() {
            self.foco_atual = classe;
        }
        let Some(perfil) = perfil_do_status(status) else {
            return;
        };
        let destino = self.decisor.decidir(
            &self.arquivo.regras,
            &self.foco_atual,
            tomada_ligada(&ler_fontes()),
            Nome::ler(perfil).ok(),
            Instant::now(),
        );
        if let Some(destino) = destino {
            aplicar(destino);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nome(texto: &str) -> Nome {
        Nome::ler(texto).unwrap()
    }

    fn regras(texto: &str) -> Regras {
        let (regras, avisos) = Regras::ler(texto);
        assert_eq!(avisos, Vec::<String>::new());
        regras
    }

    fn em(inicio: Instant, ms: u64) -> Instant {
        inicio.checked_add(Duration::from_millis(ms)).unwrap()
    }

    #[test]
    fn le_regras_e_avisa_das_linhas_invalidas() {
        let texto = "# jogos\n\
                     Cyberpunk2077.exe = jogo\n\
                     @bateria = economia\n\
                     @tomada = normal\n\
                     \n\
                     sem igual\n\
                     = jogo\n\
                     firefox = Nome Ruim\n\
                     @nada = jogo\n\
                     steam = \n\
                     outro = jogo # comentário no fim\n";
        let (lidas, avisos) = Regras::ler(texto);
        assert_eq!(
            lidas,
            Regras {
                programas: vec![("cyberpunk2077.exe".to_owned(), nome("jogo"))],
                bateria: Some(nome("economia")),
                tomada: Some(nome("normal")),
            }
        );
        assert_eq!(avisos.len(), 6);
        assert!(avisos[0].starts_with("programas, linha 6:"));
        assert!(avisos[5].starts_with("programas, linha 11:"));
    }

    #[test]
    fn arquivo_vazio_nao_gera_regras() {
        assert_eq!(Regras::ler(""), (Regras::default(), Vec::new()));
        assert_eq!(Regras::ler("# nada\n  \n"), (Regras::default(), Vec::new()));
    }

    #[test]
    fn classe_vale_sem_diferenciar_maiusculas_e_so_inteira() {
        let regras = regras("Steam_App_1 = jogo\n");
        assert!(regras.alvo("steam_app_1", None).is_some());
        assert_eq!(regras.alvo("steam_app_10", None), None);
        assert_eq!(regras.alvo("steam_app", None), None);
    }

    #[test]
    fn evento_do_hyprland() {
        assert_eq!(
            ler_evento(b"activewindow>>Firefox,Titulo\n"),
            Some("firefox".to_owned())
        );
        assert_eq!(
            ler_evento(b"activewindow>>kitty,ls, -la, e mais\n"),
            Some("kitty".to_owned())
        );
        assert_eq!(ler_evento(b"activewindow>>,\n"), Some(String::new()));
        assert_eq!(ler_evento(b"activewindow>>\n"), Some(String::new()));
        assert_eq!(ler_evento(b"activewindowv2>>abc\n"), None);
        assert_eq!(ler_evento(b"workspace>>1\n"), None);
        assert_eq!(ler_evento(b""), None);
    }

    #[test]
    fn evento_com_utf8_invalido() {
        assert_eq!(ler_evento(b"activewindow>>\xff\xfe,titulo\n"), None);
        assert_eq!(
            ler_evento(b"activewindow>>game,t\xc3\x28tulo\n"),
            Some("game".to_owned())
        );
    }

    #[test]
    fn perfil_do_status_ignora_perfis_e_traco() {
        let linha = "modo=auto perfis=a,b perfil=jogo";
        assert_eq!(perfil_do_status(linha), Some("jogo"));
        assert_eq!(perfil_do_status("modo=auto perfis=a"), None);
        assert_eq!(Nome::ler("-").ok(), None);
    }

    #[test]
    fn tomada_so_conta_fonte_mains() {
        let par = |tipo: &str, online: &str| (tipo.to_owned(), online.to_owned());
        assert_eq!(tomada_ligada(&[]), None);
        assert_eq!(tomada_ligada(&[par("Battery", "1")]), None);
        assert_eq!(
            tomada_ligada(&[par("Battery", "1"), par("Mains", "0")]),
            Some(false)
        );
        assert_eq!(
            tomada_ligada(&[par("USB", "0"), par("Mains", "1")]),
            Some(true)
        );
    }

    #[test]
    fn so_troca_depois_de_um_segundo_no_mesmo_programa() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        let normal = Some(nome("normal"));
        assert_eq!(decisor.decidir(&regras, "game", None, normal, t0), None);
        assert_eq!(
            decisor.decidir(&regras, "game", None, normal, em(t0, 900)),
            None
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, normal, em(t0, 1_000)),
            Some(nome("jogo"))
        );
    }

    #[test]
    fn trocar_de_janela_reinicia_a_espera() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        let normal = Some(nome("normal"));
        decisor.decidir(&regras, "game", None, normal, t0);
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, normal, em(t0, 800)),
            None
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, normal, em(t0, 1_500)),
            None
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, normal, em(t0, 2_500)),
            Some(nome("jogo"))
        );
    }

    #[test]
    fn programa_ganha_de_energia_e_energia_ganha_do_que_havia() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n@bateria = economia\n@tomada = tomada\n");
        let mut decisor = Decisor::novo(t0);
        let normal = Some(nome("normal"));
        assert_eq!(
            decisor.decidir(&regras, "", Some(false), normal, em(t0, 1_000)),
            Some(nome("economia"))
        );
        assert_eq!(
            decisor.decidir(
                &regras,
                "game",
                Some(false),
                Some(nome("economia")),
                em(t0, 1_100)
            ),
            None
        );
        assert_eq!(
            decisor.decidir(
                &regras,
                "game",
                Some(false),
                Some(nome("economia")),
                em(t0, 2_100)
            ),
            Some(nome("jogo"))
        );
        assert_eq!(
            decisor.decidir(
                &regras,
                "kitty",
                Some(true),
                Some(nome("jogo")),
                em(t0, 3_200)
            ),
            None
        );
        assert_eq!(
            decisor.decidir(
                &regras,
                "kitty",
                Some(true),
                Some(nome("jogo")),
                em(t0, 4_300)
            ),
            Some(nome("tomada"))
        );
    }

    #[test]
    fn sem_tomada_conhecida_energia_nao_age() {
        let t0 = Instant::now();
        let regras = regras("@bateria = economia\n@tomada = tomada\n");
        let mut decisor = Decisor::novo(t0);
        assert_eq!(
            decisor.decidir(&regras, "", None, Some(nome("normal")), em(t0, 2_000)),
            None
        );
    }

    #[test]
    fn volta_ao_perfil_de_antes_ao_sair_da_regra() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        decisor.decidir(&regras, "game", None, Some(nome("noite")), t0);
        assert_eq!(
            decisor.decidir(&regras, "game", None, Some(nome("noite")), em(t0, 1_000)),
            Some(nome("jogo"))
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, Some(nome("jogo")), em(t0, 1_400)),
            None
        );
        decisor.decidir(&regras, "kitty", None, Some(nome("jogo")), em(t0, 2_000));
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, Some(nome("jogo")), em(t0, 3_000)),
            Some(nome("noite"))
        );
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, Some(nome("noite")), em(t0, 3_400)),
            None
        );
    }

    #[test]
    fn de_uma_regra_para_outra_guarda_o_perfil_de_fora() {
        let t0 = Instant::now();
        let regras = regras("a = jogo\nb = video\n");
        let mut decisor = Decisor::novo(t0);
        decisor.decidir(&regras, "a", None, Some(nome("noite")), t0);
        decisor.decidir(&regras, "a", None, Some(nome("noite")), em(t0, 1_000));
        decisor.decidir(&regras, "b", None, Some(nome("jogo")), em(t0, 1_100));
        assert_eq!(
            decisor.decidir(&regras, "b", None, Some(nome("jogo")), em(t0, 2_100)),
            Some(nome("video"))
        );
        decisor.decidir(&regras, "kitty", None, Some(nome("video")), em(t0, 2_200));
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, Some(nome("video")), em(t0, 3_200)),
            Some(nome("noite"))
        );
    }

    #[test]
    fn perfil_traco_nao_tem_o_que_devolver() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        decisor.decidir(&regras, "game", None, None, t0);
        assert_eq!(
            decisor.decidir(&regras, "game", None, None, em(t0, 1_000)),
            Some(nome("jogo"))
        );
        decisor.decidir(&regras, "kitty", None, Some(nome("jogo")), em(t0, 1_500));
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, Some(nome("jogo")), em(t0, 2_500)),
            None
        );
    }

    #[test]
    fn mudanca_a_mao_nao_e_reaplicada_nem_desfeita() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        decisor.decidir(&regras, "game", None, Some(nome("noite")), t0);
        decisor.decidir(&regras, "game", None, Some(nome("noite")), em(t0, 1_000));
        assert_eq!(
            decisor.decidir(&regras, "game", None, Some(nome("manual")), em(t0, 1_400)),
            None
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, None, em(t0, 5_000)),
            None
        );
        decisor.decidir(&regras, "kitty", None, None, em(t0, 5_100));
        assert_eq!(
            decisor.decidir(&regras, "kitty", None, None, em(t0, 6_200)),
            None
        );
    }

    #[test]
    fn perfil_que_a_regra_pediu_e_nao_pegou_nao_e_repetido() {
        let t0 = Instant::now();
        let regras = regras("game = jogo\n");
        let mut decisor = Decisor::novo(t0);
        decisor.decidir(&regras, "game", None, Some(nome("noite")), t0);
        assert_eq!(
            decisor.decidir(&regras, "game", None, Some(nome("noite")), em(t0, 1_000)),
            Some(nome("jogo"))
        );
        assert_eq!(
            decisor.decidir(&regras, "game", None, Some(nome("noite")), em(t0, 1_400)),
            None
        );
    }

    #[test]
    fn sem_regras_nada_muda() {
        let t0 = Instant::now();
        let mut decisor = Decisor::novo(t0);
        let regras = Regras::default();
        assert_eq!(
            decisor.decidir(
                &regras,
                "game",
                Some(false),
                Some(nome("noite")),
                em(t0, 5_000)
            ),
            None
        );
    }
}
