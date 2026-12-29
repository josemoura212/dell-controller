//! Acesso ao sysfs. Os dispositivos são achados pelo nome, porque a numeração muda.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, bail};

use crate::comando::{ENERGIA_EQUILIBRADA, Leitura};
use crate::controle::{
    Alvo, PERFIL_NORMAL, PERFIL_SILENCIO, PICO_DE_FABRICA, TETO_GPU_MAXIMO, Temperaturas,
    WATTS_INICIAIS,
};
use crate::placa;

const HWMON: &str = "/sys/class/hwmon";
const PERFIS: &str = "/sys/class/platform-profile";
const ZONAS_TERMICAS: &str = "/sys/class/thermal";
const LIMITE: &str = "/sys/class/powercap/intel-rapl-mmio:0/constraint_0_power_limit_uw";
const PICO: &str = "/sys/class/powercap/intel-rapl-mmio:0/constraint_1_power_limit_uw";
const ENERGIA: &str = "/sys/class/powercap/intel-rapl:0/energy_uj";
const CPUS: &str = "/sys/devices/system/cpu";
const MICRO: u64 = 1_000_000;
// O processador só anda de 100 em 100 MHz.
const PASSO_KHZ: u64 = 100_000;

fn ler(caminho: &Path) -> Result<String> {
    let texto =
        fs::read_to_string(caminho).with_context(|| format!("ler {}", caminho.display()))?;
    Ok(texto.trim().to_owned())
}

fn numero(caminho: &Path, divisor: u64) -> Option<u32> {
    let valor: u64 = ler(caminho).ok()?.parse().ok()?;
    u32::try_from(valor.checked_div(divisor)?).ok()
}

fn ajustar(caminho: &Path, valor: &str) -> Result<()> {
    if ler(caminho).is_ok_and(|atual| atual == valor) {
        return Ok(());
    }
    // O valor fica fora da mensagem para ela não mudar a cada volta e encher o journal.
    fs::write(caminho, valor).with_context(|| format!("gravar em {}", caminho.display()))
}

fn limitar(caminho: &str, watts: u32) -> Result<()> {
    let microwatts = u64::from(watts).saturating_mul(MICRO).to_string();
    ajustar(Path::new(caminho), &microwatts)
}

fn anotar(erros: &mut Vec<String>, resultado: Result<()>) -> bool {
    let Err(erro) = resultado else {
        return true;
    };
    erros.push(format!("{erro:#}"));
    false
}

fn entradas(base: &str) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(base)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entrada| entrada.path())
}

fn achar(base: &str, arquivo: &str, nome: &str) -> Option<PathBuf> {
    entradas(base).find(|pasta| ler(&pasta.join(arquivo)).is_ok_and(|valor| valor == nome))
}

fn frequencias() -> impl Iterator<Item = PathBuf> {
    entradas(CPUS)
        .map(|cpu| cpu.join("cpufreq"))
        .filter(|pasta| pasta.join("cpuinfo_max_freq").exists())
}

fn watts(antes: u64, agora: u64, micros: u64) -> Option<u32> {
    let gasto = agora.checked_sub(antes)?;
    u32::try_from(gasto.checked_div(micros)?).ok()
}

/// Consumo real do processador, tirado do contador de energia entre uma volta e outra.
#[derive(Debug, Default)]
pub(crate) struct Consumo(Option<(u64, Instant)>);

impl Consumo {
    pub(crate) fn medir(&mut self) -> Option<u32> {
        let energia = ler(Path::new(ENERGIA)).ok()?.parse().ok()?;
        let agora = Instant::now();
        let (antes, quando) = self.0.replace((energia, agora))?;
        let micros = u64::try_from(agora.duration_since(quando).as_micros()).ok()?;
        watts(antes, energia, micros)
    }
}

#[derive(Debug)]
pub(crate) struct Aplicacao {
    pub(crate) erros: Vec<String>,
    pub(crate) boost_escrito: bool,
}

#[derive(Debug)]
pub(crate) struct Maquina {
    hwmon: Option<PathBuf>,
    perfil: Option<PathBuf>,
    zona_cpu: Option<PathBuf>,
}

impl Maquina {
    pub(crate) fn descobrir() -> Self {
        Self {
            hwmon: achar(HWMON, "name", "alienware_wmi"),
            perfil: achar(PERFIS, "name", "alienware-wmi"),
            zona_cpu: achar(ZONAS_TERMICAS, "type", "x86_pkg_temp"),
        }
    }

    fn sensor(&self, arquivo: &str, divisor: u64) -> Option<u32> {
        numero(&self.hwmon.as_ref()?.join(arquivo), divisor)
    }

    fn cpu_c(&self) -> Option<u32> {
        let zona = self
            .zona_cpu
            .as_ref()
            .and_then(|zona| numero(&zona.join("temp"), 1000));
        zona.or_else(|| self.sensor("temp1_input", 1000))
    }

    pub(crate) fn temperaturas(&self) -> Option<Temperaturas> {
        let cpu = self.cpu_c()?;
        let gpu = self.sensor("temp2_input", 1000)?;
        Some(Temperaturas { cpu, placa: gpu })
    }

    pub(crate) fn leitura(&self) -> Leitura {
        let cpu_mhz = frequencias()
            .filter_map(|pasta| numero(&pasta.join("scaling_cur_freq"), 1000))
            .max();
        Leitura {
            cpu_c: self.cpu_c(),
            gpu_c: self.sensor("temp2_input", 1000),
            cpu_rpm: self.sensor("fan1_input", 1),
            gpu_rpm: self.sensor("fan2_input", 1),
            boost: self.sensor("fan1_boost", 1),
            limite_w: numero(Path::new(LIMITE), MICRO),
            cpu_mhz,
            ..Leitura::default()
        }
    }

    fn escrever_perfil(&self, perfil: &str) -> Result<()> {
        let pasta = self
            .perfil
            .as_ref()
            .context("platform-profile alienware-wmi não encontrado")?;
        ajustar(&pasta.join("profile"), perfil)
    }

    fn escrever_boost(&self, boost: u8, erros: &mut Vec<String>) -> bool {
        let Some(hwmon) = self.hwmon.as_ref() else {
            erros.push("hwmon alienware_wmi não encontrado".to_owned());
            return false;
        };
        let valor = boost.to_string();
        let primeira = anotar(erros, ajustar(&hwmon.join("fan1_boost"), &valor));
        let segunda = anotar(erros, ajustar(&hwmon.join("fan2_boost"), &valor));
        primeira && segunda
    }

    pub(crate) fn aplicar(&self, alvo: Alvo) -> Aplicacao {
        let mut erros = Vec::new();
        // Ao silenciar, o boost é zerado ainda no perfil manual, onde a escrita com certeza vale.
        let boost_antes = alvo.perfil == PERFIL_SILENCIO;
        if !boost_antes {
            anotar(&mut erros, self.escrever_perfil(alvo.perfil));
        }
        let boost_escrito = alvo
            .boost
            .is_some_and(|boost| self.escrever_boost(boost, &mut erros));
        if boost_antes {
            anotar(&mut erros, self.escrever_perfil(alvo.perfil));
        }
        anotar(&mut erros, limitar(LIMITE, alvo.watts));
        anotar(&mut erros, limitar(PICO, alvo.pico));
        Aplicacao {
            erros,
            boost_escrito,
        }
    }
}

/// Chamado quando o serviço para: ventoinha de volta ao firmware, perfil equilibrado e teto da placa.
pub(crate) fn restaurar() -> Result<()> {
    let maquina = Maquina::descobrir();
    let mut erros = Vec::new();
    maquina.escrever_boost(0, &mut erros);
    anotar(&mut erros, maquina.escrever_perfil(PERFIL_NORMAL));
    anotar(&mut erros, limitar(LIMITE, WATTS_INICIAIS));
    anotar(&mut erros, limitar(PICO, PICO_DE_FABRICA));
    anotar(&mut erros, placa::aplicar_teto(TETO_GPU_MAXIMO));
    erros.extend(definir_energia(ENERGIA_EQUILIBRADA));
    erros.extend(limitar_frequencia(100));
    if !erros.is_empty() {
        bail!("{}", erros.join("; "));
    }
    Ok(())
}

// Repetido a cada volta: o power-profiles-daemon vê o perfil `quiet` da Dell, passa para
// `power-saver` e continua nele depois que o modo muda.
pub(crate) fn definir_energia(preferencia: &str) -> Vec<String> {
    let mut erros = Vec::new();
    for pasta in frequencias() {
        let arquivo = pasta.join("energy_performance_preference");
        if arquivo.exists() {
            anotar(&mut erros, ajustar(&arquivo, preferencia));
        }
    }
    erros
}

fn teto_em_khz(maximo: u64, percentual: u32) -> Option<u64> {
    if percentual >= 100 {
        return Some(maximo);
    }
    maximo
        .checked_mul(u64::from(percentual))?
        .checked_div(100 * PASSO_KHZ)?
        .checked_mul(PASSO_KHZ)
}

pub(crate) fn limitar_frequencia(percentual: u32) -> Vec<String> {
    let mut erros = Vec::new();
    for pasta in frequencias() {
        let resultado = ler(&pasta.join("cpuinfo_max_freq")).and_then(|maximo| {
            let teto =
                teto_em_khz(maximo.parse()?, percentual).context("frequência máxima inválida")?;
            ajustar(&pasta.join("scaling_max_freq"), &teto.to_string())
        });
        anotar(&mut erros, resultado);
    }
    erros
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watts_saem_da_energia_gasta_no_intervalo() {
        assert_eq!(watts(1_000_000, 71_000_000, 1_000_000), Some(70));
        assert_eq!(watts(0, 35_000_000, 500_000), Some(70));
    }

    #[test]
    fn teto_de_frequencia_cai_no_passo_de_100_mhz() {
        assert_eq!(teto_em_khz(4_600_000, 100), Some(4_600_000));
        assert_eq!(teto_em_khz(4_600_000, 87), Some(4_000_000));
        assert_eq!(teto_em_khz(3_400_000, 87), Some(2_900_000));
    }

    #[test]
    fn contador_que_deu_a_volta_nao_vira_consumo() {
        assert_eq!(watts(262_000_000_000, 5_000_000, 1_000_000), None);
        assert_eq!(watts(0, 1, 0), None);
    }
}
