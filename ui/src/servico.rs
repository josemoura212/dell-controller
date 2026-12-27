use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use crate::status::Status;
use crate::warn;

const SOQUETE: &str = "/run/dell-controller/sock";
const LIMITE: Duration = Duration::from_secs(2);
const INTERVALO: Duration = Duration::from_secs(1);
const AGRUPAR: Duration = Duration::from_millis(80);

#[derive(Debug)]
pub(crate) enum Pedido {
    Comando(String),
    Consultar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Falha {
    Desligado,
    SemResposta,
    Outra(String),
}

impl Falha {
    pub(crate) fn mensagem(&self) -> String {
        match self {
            Self::Desligado => {
                "Serviço dell-controller desligado. Inicie o serviço pelo sistema.".to_owned()
            }
            Self::SemResposta => "Sem resposta do dell-controller há 2 s.".to_owned(),
            Self::Outra(detalhe) => format!("Falha ao falar com o dell-controller: {detalhe}"),
        }
    }
}

impl From<io::Error> for Falha {
    fn from(erro: io::Error) -> Self {
        match erro.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => Self::Desligado,
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => Self::SemResposta,
            _ => Self::Outra(erro.to_string()),
        }
    }
}

#[derive(Debug)]
pub(crate) enum Resposta {
    Status(Status),
    Recusado(String),
    Falha(Falha),
}

pub(crate) fn iniciar() -> io::Result<(Sender<Pedido>, smol::channel::Receiver<Resposta>)> {
    let (pedidos, fila) = mpsc::channel();
    let (saida, respostas) = smol::channel::unbounded();
    thread::Builder::new()
        .name("servico".to_owned())
        .spawn(move || atender(&fila, &saida))?;
    Ok((pedidos, respostas))
}

fn atender(fila: &Receiver<Pedido>, saida: &smol::channel::Sender<Resposta>) {
    let mut ultima_falha = None;
    let mut pedido = Ok(Pedido::Consultar);
    while !matches!(pedido, Err(RecvTimeoutError::Disconnected)) {
        for comando in juntar(pedido.ok(), fila) {
            if let Some(motivo) = enviar(&comando)
                && saida.send_blocking(Resposta::Recusado(motivo)).is_err()
            {
                return;
            }
        }
        if saida.send_blocking(consultar(&mut ultima_falha)).is_err() {
            return;
        }
        pedido = fila.recv_timeout(INTERVALO);
    }
}

/// Arrastar o brilho ou a cor gera um pedido por movimento: só o último de cada tipo vai ao serviço.
fn juntar(primeiro: Option<Pedido>, fila: &Receiver<Pedido>) -> Vec<String> {
    let Some(Pedido::Comando(primeiro)) = primeiro else {
        return Vec::new();
    };
    thread::sleep(AGRUPAR);
    let mut comandos = vec![primeiro];
    for pedido in fila.try_iter() {
        if let Pedido::Comando(comando) = pedido {
            enfileirar(&mut comandos, comando);
        }
    }
    comandos
}

fn enfileirar(comandos: &mut Vec<String>, novo: String) {
    comandos.retain(|antigo| chave(antigo) != chave(&novo));
    comandos.push(novo);
}

/// Salvar e esquecer mudam a lista, não a velocidade: um não substitui o outro nem o ajuste da barra.
/// Cada comando de perfil vale por si: usar um e salvar outro no mesmo instante são dois pedidos.
fn chave(comando: &str) -> &str {
    let Some((verbo, resto)) = comando.split_once(' ') else {
        return comando;
    };
    let muda_a_lista =
        verbo == "velocidade" && matches!(resto.split(' ').next(), Some("salvar" | "esquecer"));
    if muda_a_lista || verbo == "perfil" {
        comando
    } else {
        verbo
    }
}

/// Devolve o motivo quando o serviço recusa. Falha de transporte aparece na consulta que vem em seguida.
fn enviar(comando: &str) -> Option<String> {
    match trocar(comando) {
        Ok(resposta) if resposta == "ok" => None,
        Ok(resposta) => {
            warn(&format!("comando \"{comando}\" recusado: {resposta}"));
            Some(resposta.trim_start_matches("erro: ").to_owned())
        }
        Err(falha) => {
            warn(&format!("comando \"{comando}\": {}", falha.mensagem()));
            None
        }
    }
}

fn consultar(ultima: &mut Option<Falha>) -> Resposta {
    let lido = trocar("status").and_then(|linha| Status::ler(&linha).map_err(Falha::Outra));
    match lido {
        Ok(status) => {
            *ultima = None;
            Resposta::Status(status)
        }
        Err(falha) => {
            // Uma linha por mudança: a consulta repete a cada segundo e encheria o journal.
            if ultima.as_ref() != Some(&falha) {
                warn(&falha.mensagem());
                *ultima = Some(falha.clone());
            }
            Resposta::Falha(falha)
        }
    }
}

fn trocar(linha: &str) -> Result<String, Falha> {
    let mut soquete = UnixStream::connect(SOQUETE)?;
    soquete.set_read_timeout(Some(LIMITE))?;
    soquete.set_write_timeout(Some(LIMITE))?;
    writeln!(soquete, "{linha}")?;
    let mut resposta = String::new();
    BufReader::new(soquete.take(1024)).read_line(&mut resposta)?;
    if resposta.is_empty() {
        return Err(Falha::SemResposta);
    }
    Ok(resposta.trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::enfileirar;

    #[test]
    fn fica_o_ultimo_de_cada_tipo() {
        let mut comandos = vec!["brilho 10".to_owned()];
        for novo in ["luz fixa FF0000", "brilho 20", "brilho 30"] {
            enfileirar(&mut comandos, novo.to_owned());
        }
        assert_eq!(comandos, ["luz fixa FF0000", "brilho 30"]);
    }

    #[test]
    fn perfis_nao_se_substituem_mas_curva_vale_a_ultima() {
        let mut comandos = Vec::new();
        for novo in [
            "perfil usar jogo",
            "perfil salvar noite",
            "curva padrao",
            "curva silenciosa",
        ] {
            enfileirar(&mut comandos, novo.to_owned());
        }
        assert_eq!(
            comandos,
            [
                "perfil usar jogo",
                "perfil salvar noite",
                "curva silenciosa"
            ]
        );
    }

    #[test]
    fn velocidade_solta_vale_a_ultima_mas_lista_nao_se_perde() {
        let mut comandos = Vec::new();
        for novo in [
            "velocidade 1800",
            "velocidade salvar",
            "velocidade esquecer 2500",
            "velocidade esquecer 3000",
            "velocidade lenta",
            "velocidade esquecer 2500",
        ] {
            enfileirar(&mut comandos, novo.to_owned());
        }
        assert_eq!(
            comandos,
            [
                "velocidade salvar",
                "velocidade esquecer 3000",
                "velocidade lenta",
                "velocidade esquecer 2500",
            ]
        );
    }
}
