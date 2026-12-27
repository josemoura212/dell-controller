//! O nvidia-smi roda em threads próprias: com a placa fora do barramento ele trava, e o laço
//! térmico não pode esperar por ele.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::controle::TETO_GPU_MAXIMO;
use crate::servidor::travar;
use crate::{Registro, registrar};

const NVIDIA_SMI: &str = "/usr/bin/nvidia-smi";
const CLOCK_MINIMO: u32 = 210;
const PRAZO: Duration = Duration::from_secs(5);
const NOVA_TENTATIVA: Duration = Duration::from_secs(5);
const VOLTA: Duration = Duration::from_secs(1);
const PASSO_DE_ESPERA: Duration = Duration::from_millis(100);
const VALIDADE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LeituraPlaca {
    pub(crate) mhz: Option<u32>,
    pub(crate) watts: Option<u32>,
    pub(crate) limite_w: Option<u32>,
}

fn ler_linha(linha: &str) -> LeituraPlaca {
    let mut campos = linha.split(',').map(|campo| {
        let inteiro = campo.trim().split('.').next();
        inteiro.and_then(|texto| texto.parse().ok())
    });
    LeituraPlaca {
        mhz: campos.next().flatten(),
        watts: campos.next().flatten(),
        limite_w: campos.next().flatten(),
    }
}

#[derive(Debug)]
pub(crate) struct Placa {
    teto: AtomicU32,
    leitura: Mutex<Option<(LeituraPlaca, Instant)>>,
}

impl Default for Placa {
    fn default() -> Self {
        Self {
            teto: AtomicU32::new(TETO_GPU_MAXIMO),
            leitura: Mutex::new(None),
        }
    }
}

impl Placa {
    pub(crate) fn definir_teto(&self, mhz: u32) {
        self.teto.store(mhz, Ordering::Relaxed);
    }

    pub(crate) fn leitura(&self) -> LeituraPlaca {
        let ultima = *travar(&self.leitura);
        let recente = ultima.filter(|(_, quando)| quando.elapsed() < VALIDADE);
        recente.map_or_default(|(leitura, _)| leitura)
    }
}

fn esperar(filho: &mut Child) -> Result<Option<ExitStatus>> {
    let inicio = Instant::now();
    while inicio.elapsed() < PRAZO {
        if let Some(situacao) = filho.try_wait().context("esperar o nvidia-smi")? {
            return Ok(Some(situacao));
        }
        thread::sleep(PASSO_DE_ESPERA);
    }
    Ok(None)
}

pub(crate) fn aplicar_teto(mhz: u32) -> Result<()> {
    let faixa = format!("{CLOCK_MINIMO},{}", mhz.min(TETO_GPU_MAXIMO));
    let mut filho = Command::new(NVIDIA_SMI)
        .args(["-lgc", &faixa])
        .stdout(Stdio::piped())
        .spawn()
        .context("chamar nvidia-smi -lgc")?;
    let Some(situacao) = esperar(&mut filho)? else {
        // Registrado antes do wait: com a placa travada o processo pode não morrer.
        registrar("placa: nvidia-smi -lgc passou de 5 s; encerrando");
        let morto = filho.kill();
        filho.wait().context("recolher o nvidia-smi")?;
        morto.context("encerrar o nvidia-smi")?;
        bail!("nvidia-smi -lgc não respondeu");
    };
    if !situacao.success() {
        let mut saida = String::new();
        if let Some(mut stdout) = filho.stdout.take() {
            stdout
                .read_to_string(&mut saida)
                .context("ler o erro do nvidia-smi")?;
        }
        bail!("nvidia-smi -lgc terminou com {situacao}: {}", saida.trim());
    }
    Ok(())
}

fn manter_teto(placa: &Placa) {
    let mut aplicado = None;
    let mut registro = Registro::default();
    loop {
        let desejado = placa.teto.load(Ordering::Relaxed);
        let mut pausa = VOLTA;
        if aplicado != Some(desejado) {
            let erro = aplicar_teto(desejado).err();
            aplicado = erro.is_none().then_some(desejado);
            if erro.is_some() {
                pausa = NOVA_TENTATIVA;
            }
            registro.anotar(
                erro.map(|erro| format!("placa: {erro:#}"))
                    .into_iter()
                    .collect(),
            );
        }
        thread::sleep(pausa);
    }
}

fn consumir(placa: &Placa, saida: Option<ChildStdout>, registro: &mut Registro) -> Result<()> {
    for linha in BufReader::new(saida.context("nvidia-smi sem saída")?).lines() {
        let leitura = ler_linha(&linha.context("ler o nvidia-smi")?);
        if leitura.mhz.is_some() {
            registro.anotar(Vec::new());
        }
        *travar(&placa.leitura) = Some((leitura, Instant::now()));
    }
    Ok(())
}

fn ler_ate_morrer(placa: &Placa, registro: &mut Registro) -> Result<()> {
    let mut filho = Command::new(NVIDIA_SMI)
        .args(["--query-gpu=clocks.gr,power.draw,enforced.power.limit"])
        .args(["--format=csv,noheader,nounits", "-lms", "2000"])
        .stdout(Stdio::piped())
        .spawn()
        .context("abrir a leitura do nvidia-smi")?;
    let resultado = consumir(placa, filho.stdout.take(), registro);
    let morto = filho.kill();
    let situacao = filho.wait().context("recolher o nvidia-smi")?;
    morto.context("encerrar o nvidia-smi")?;
    resultado?;
    bail!("a leitura do nvidia-smi terminou com {situacao}")
}

fn acompanhar(placa: &Placa) {
    let mut registro = Registro::default();
    loop {
        if let Err(erro) = ler_ate_morrer(placa, &mut registro) {
            registro.anotar(vec![format!("placa: {erro:#}")]);
        }
        *travar(&placa.leitura) = None;
        thread::sleep(NOVA_TENTATIVA);
    }
}

pub(crate) fn iniciar(placa: &Arc<Placa>) -> Result<()> {
    let teto = Arc::clone(placa);
    thread::Builder::new().spawn(move || manter_teto(&teto))?;
    let leitura = Arc::clone(placa);
    thread::Builder::new().spawn(move || acompanhar(&leitura))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_a_linha_do_nvidia_smi() {
        let lida = ler_linha("1920, 78.45, 45.00");
        assert_eq!(
            lida,
            LeituraPlaca {
                mhz: Some(1920),
                watts: Some(78),
                limite_w: Some(45)
            }
        );
        assert_eq!(ler_linha("[N/A], [N/A], [N/A]"), LeituraPlaca::default());
    }
}
