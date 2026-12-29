mod automatico;
mod avisos;
mod comando;
mod controle;
mod curva;
mod limites;
mod luz;
mod maquina;
mod perfis;
mod placa;
mod servidor;
mod teclas;

use std::env;
use std::io::{self, ErrorKind, Write};
use std::process::ExitCode;

use anyhow::{Result, anyhow, bail};

pub(crate) fn registrar(mensagem: &str) {
    // Se o próprio stderr falhar, não sobra canal para avisar.
    let _ = writeln!(io::stderr(), "{mensagem}");
}

/// Escreve no journal só os erros que não estavam na volta anterior.
#[derive(Debug, Default)]
pub(crate) struct Registro {
    anteriores: Vec<String>,
}

impl Registro {
    pub(crate) fn anotar(&mut self, erros: Vec<String>) {
        for erro in erros.iter().filter(|erro| !self.anteriores.contains(erro)) {
            registrar(erro);
        }
        self.anteriores = erros;
    }
}

fn imprimir(texto: &str) -> Result<()> {
    match writeln!(io::stdout(), "{texto}") {
        Err(erro) if erro.kind() != ErrorKind::BrokenPipe => Err(erro.into()),
        _ => Ok(()),
    }
}

fn cliente(linha: &str) -> Result<String> {
    let resposta = servidor::pedir(linha)?;
    if let Some(erro) = resposta.strip_prefix("erro: ") {
        bail!("{erro}");
    }
    Ok(resposta)
}

fn rodar(argumentos: &[String]) -> Result<()> {
    let palavras: Vec<&str> = argumentos.iter().map(String::as_str).collect();
    match palavras.as_slice() {
        [] => imprimir(&comando::legivel(&cliente("status")?)),
        ["daemon"] => servidor::rodar(),
        ["restaurar"] => maquina::restaurar(),
        ["avisos"] => {
            avisos::vigiar();
            Ok(())
        }
        resto => imprimir(&cliente(&resto.join(" "))?),
    }
}

fn argumentos() -> Result<Vec<String>> {
    env::args_os()
        .skip(1)
        .map(|argumento| {
            argumento
                .into_string()
                .map_err(|_| anyhow!("argumento não é UTF-8"))
        })
        .collect()
}

fn main() -> ExitCode {
    match argumentos().and_then(|argumentos| rodar(&argumentos)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            registrar(&format!("erro: {erro:#}"));
            ExitCode::FAILURE
        }
    }
}
