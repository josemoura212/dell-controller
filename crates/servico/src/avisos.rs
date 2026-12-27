use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use crate::automatico::Automatico;
use crate::{Registro, servidor};

const INTERVALO: Duration = Duration::from_millis(400);

#[derive(Debug, PartialEq, Eq)]
struct Visto {
    modo: String,
    luz: String,
}

fn ler_status(linha: &str) -> Option<Visto> {
    let campo = |nome: &str| {
        let mut pares = linha
            .split_whitespace()
            .filter_map(|par| par.split_once('='));
        pares
            .find(|(chave, _)| *chave == nome)
            .map(|(_, valor)| valor.to_owned())
    };
    Some(Visto {
        modo: campo("modo")?,
        luz: campo("luz")?,
    })
}

fn texto_do_aviso(antes: &Visto, agora: &Visto) -> Option<String> {
    let mut linhas = Vec::new();
    if antes.modo != agora.modo {
        let modo = match agora.modo.as_str() {
            "auto" => "Automático",
            "max" => "G-Mode",
            "silencio" => "Silêncio",
            outro => outro,
        };
        linhas.push(format!("Modo: {modo}"));
    }
    if antes.luz != agora.luz {
        let tipo = agora
            .luz
            .split_once(':')
            .map_or(agora.luz.as_str(), |(tipo, _)| tipo);
        let luz = match tipo {
            "fixa" => "cor fixa",
            "zonas" => "quatro zonas",
            "respirar" => "respirando",
            "espectro" => "espectro",
            "arcoiris" => "arco-íris",
            "apagada" => "apagada",
            outra => outra,
        };
        linhas.push(format!("Luz: {luz}"));
    }
    (!linhas.is_empty()).then(|| linhas.join(" · "))
}

fn notificar(texto: &str) -> Result<()> {
    let situacao = Command::new("notify-send")
        .args(["-a", "Dell Controller", "-t", "2000"])
        .args([
            "-h",
            "string:x-canonical-private-synchronous:dell-controller",
        ])
        .arg(texto)
        .status()
        .context("chamar notify-send")?;
    ensure!(situacao.success(), "notify-send terminou com {situacao}");
    Ok(())
}

fn consultar(antes: &mut Option<Visto>, automatico: &mut Automatico) -> Result<()> {
    let linha = servidor::pedir("status")?;
    let agora = ler_status(&linha).context("status sem modo ou luz")?;
    automatico.volta(&linha);
    let texto = antes
        .as_ref()
        .and_then(|antes| texto_do_aviso(antes, &agora));
    *antes = Some(agora);
    texto.map_or(Ok(()), |texto| notificar(&texto))
}

pub(crate) fn vigiar() {
    let mut antes = None;
    let mut registro = Registro::default();
    let mut automatico = Automatico::iniciar();
    loop {
        let erro = consultar(&mut antes, &mut automatico).err();
        registro.anotar(
            erro.map(|erro| format!("avisos: {erro:#}"))
                .into_iter()
                .collect(),
        );
        thread::sleep(INTERVALO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avisa_so_quando_modo_ou_luz_mudam() {
        let antes = ler_status("modo=auto cpu_c=72 luz=fixa:FFFFFF brilho=80").unwrap();
        let igual = ler_status("modo=auto cpu_c=90 luz=fixa:FFFFFF brilho=20").unwrap();
        let outro = ler_status("modo=max cpu_c=90 luz=apagada brilho=80").unwrap();
        assert_eq!(texto_do_aviso(&antes, &igual), None);
        assert_eq!(
            texto_do_aviso(&antes, &outro).unwrap(),
            "Modo: G-Mode · Luz: apagada"
        );
    }
}
