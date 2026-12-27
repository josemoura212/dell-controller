use std::io::{self, Write};

use anyhow::{Context, Result, bail};
use rusb::{DeviceHandle, GlobalContext};

use crate::elc_constants::{ADD_ACTION, DIMMING, POWER_ANIMATION, START_SERIES};
use crate::hid_report::{hid_get_input_report, hid_set_output_report};

const REPORT_LEN: usize = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Action {
    pub(crate) effect: u8,
    pub(crate) duration: u16,
    pub(crate) tempo: u16,
    pub(crate) color: [u8; 3],
}

impl Action {
    const fn to_bytes(self) -> [u8; 8] {
        let [duration_high, duration_low] = self.duration.to_be_bytes();
        let [tempo_high, tempo_low] = self.tempo.to_be_bytes();
        let [red, green, blue] = self.color;
        [
            self.effect,
            duration_high,
            duration_low,
            tempo_high,
            tempo_low,
            red,
            green,
            blue,
        ]
    }
}

fn action_fragment(actions: &[Action]) -> Result<Vec<u8>> {
    if actions.len() > 3 {
        bail!("o controlador aceita no máximo 3 ações por comando");
    }
    let mut fragment = vec![ADD_ACTION];
    for action in actions {
        fragment.extend_from_slice(&action.to_bytes());
    }
    Ok(fragment)
}

pub(crate) struct Elc {
    handle: DeviceHandle<GlobalContext>,
}

impl Elc {
    pub(crate) const fn new(handle: DeviceHandle<GlobalContext>) -> Self {
        Self { handle }
    }

    pub(crate) fn claim(&self) -> Result<()> {
        match self.handle.kernel_driver_active(0) {
            Ok(true) => {
                self.handle
                    .detach_kernel_driver(0)
                    .context("soltar o driver do kernel")?;
            }
            Ok(false) => {}
            Err(erro) => {
                let _ = writeln!(
                    io::stderr(),
                    "teclado: driver do kernel não verificado: {erro}"
                );
            }
        }
        self.handle
            .claim_interface(0)
            .context("reservar a interface USB do teclado")
    }

    pub(crate) fn reset(&self) {
        if let Err(erro) = self.handle.reset() {
            let _ = writeln!(io::stderr(), "teclado: reset do USB falhou: {erro}");
        }
    }

    fn run_command(&self, fragment: &[u8]) -> Result<()> {
        let mut report = vec![0x03];
        report.extend_from_slice(fragment);
        report.resize(REPORT_LEN, 0x00);
        hid_set_output_report(&self.handle, &report).context("enviar comando ao teclado")?;
        // O controlador responde a cada comando; o protocolo original sempre lê antes do próximo.
        let mut reply = [0; REPORT_LEN];
        hid_get_input_report(&self.handle, &mut reply).context("ler resposta do teclado")
    }

    pub(crate) fn animation(&self, subcommand: u16, animation: u16) -> Result<()> {
        let mut fragment = vec![POWER_ANIMATION];
        fragment.extend_from_slice(&subcommand.to_be_bytes());
        fragment.extend_from_slice(&animation.to_be_bytes());
        self.run_command(&fragment)
    }

    pub(crate) fn start_series(&self, zones: &[u8], loop_count: u8) -> Result<()> {
        let mut fragment = vec![START_SERIES, loop_count];
        fragment.extend_from_slice(&u16::try_from(zones.len())?.to_be_bytes());
        fragment.extend_from_slice(zones);
        self.run_command(&fragment)
    }

    pub(crate) fn add_action(&self, actions: &[Action]) -> Result<()> {
        self.run_command(&action_fragment(actions)?)
    }

    pub(crate) fn dim(&self, zones: &[u8], dimming: u8) -> Result<()> {
        let mut fragment = vec![DIMMING, dimming];
        fragment.extend_from_slice(&u16::try_from(zones.len())?.to_be_bytes());
        fragment.extend_from_slice(zones);
        self.run_command(&fragment)
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, action_fragment};

    #[test]
    fn acao_vai_em_big_endian() {
        let action = Action {
            effect: 2,
            duration: 500,
            tempo: 1,
            color: [1, 2, 3],
        };
        assert_eq!(action.to_bytes(), [2, 0x01, 0xf4, 0x00, 0x01, 1, 2, 3]);
    }

    #[test]
    fn no_maximo_3_acoes_por_comando() {
        let action = Action {
            effect: 2,
            duration: 500,
            tempo: 1,
            color: [1, 2, 3],
        };
        assert_eq!(action_fragment(&[action; 3]).unwrap().len(), 25);
        assert!(action_fragment(&[action; 4]).is_err());
    }
}
