use std::fmt;

use anyhow::{Result, anyhow};
use rusb::{DeviceHandle, GlobalContext};

use crate::elc::{Action, Elc};
use crate::elc_constants::{
    AC_CHARGED, AC_CHARGING, AC_SLEEP, COLOR, DC_LOW, DC_ON, DC_SLEEP, DURATION_BATTERY_LOW,
    DURATION_MAX, FINISH_SAVE, MORPH, REMOVE, SET_DEFAULT, START_NEW, TEMPO_MIN, ZONES_ALL,
};

const SUPPORTED_VENDOR_ID: u16 = 0x187c;
const SUPPORTED_PRODUCT_IDS: [u16; 2] = [0x0550, 0x0551];
const OFF: [u8; 3] = [0, 0, 0];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Battery {
    Same,
    Half,
    Off,
}

impl Battery {
    fn color(self, color: [u8; 3]) -> [u8; 3] {
        match self {
            Self::Same => color,
            Self::Half => half(color),
            Self::Off => OFF,
        }
    }
}

pub struct KeyboardController {
    elc: Elc,
}

impl fmt::Debug for KeyboardController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyboardController").finish_non_exhaustive()
    }
}

fn open_device() -> Result<DeviceHandle<GlobalContext>> {
    let mut failure = None;
    for device in rusb::devices()?.iter() {
        let descriptor = device.device_descriptor()?;
        if descriptor.vendor_id() != SUPPORTED_VENDOR_ID
            || !SUPPORTED_PRODUCT_IDS.contains(&descriptor.product_id())
        {
            continue;
        }
        match device.open() {
            Ok(handle) => return Ok(handle),
            Err(error) => failure = Some(error),
        }
    }
    Err(failure.map_or_else(
        || anyhow!("teclado 187c:0550 ou 187c:0551 não encontrado"),
        |error| anyhow!("não foi possível abrir o teclado: {error}"),
    ))
}

const fn morph(color: [u8; 3], duration: u16) -> Action {
    Action {
        effect: MORPH,
        duration,
        tempo: TEMPO_MIN,
        color,
    }
}

const fn solid(color: [u8; 3], duration: u16) -> Action {
    Action {
        effect: COLOR,
        duration,
        tempo: TEMPO_MIN,
        color,
    }
}

fn half(color: [u8; 3]) -> [u8; 3] {
    color.map(|channel| channel / 2)
}

const fn breathing(color: [u8; 3], duration: u16) -> [Action; 3] {
    [
        morph(color, duration),
        morph(OFF, duration),
        morph(color, duration),
    ]
}

fn spectrum(duration: u16) -> [Action; 3] {
    [RED, GREEN, BLUE].map(|color| morph(color, duration))
}

fn rainbow(duration: u16) -> [[Action; 3]; 4] {
    let phases = [
        [RED, GREEN, BLUE],
        [GREEN, BLUE, RED],
        [BLUE, RED, GREEN],
        [RED, BLUE, GREEN],
    ];
    phases.map(|colors| colors.map(|color| morph(color, duration)))
}

impl KeyboardController {
    pub fn new() -> Result<Self> {
        let elc = Elc::new(open_device()?);
        elc.reset();
        elc.claim()?;
        Ok(Self { elc })
    }

    fn save_animation(&self, animation: u16, body: impl FnOnce() -> Result<()>) -> Result<()> {
        self.elc.animation(REMOVE, animation)?;
        self.elc.animation(START_NEW, animation)?;
        body()?;
        self.elc.animation(FINISH_SAVE, animation)?;
        self.elc.animation(SET_DEFAULT, animation)
    }

    fn apply_color(&self, animation: u16, color: [u8; 3]) -> Result<()> {
        self.save_animation(animation, || {
            self.elc.start_series(&ZONES_ALL, 1)?;
            self.elc.add_action(&[solid(color, DURATION_MAX)])
        })
    }

    fn apply_morph(&self, animation: u16, color: [u8; 3], duration: u16) -> Result<()> {
        self.save_animation(animation, || {
            self.elc.start_series(&ZONES_ALL, 1)?;
            self.elc.add_action(&breathing(color, duration))
        })
    }

    fn apply_zones(&self, animation: u16, colors: [[u8; 3]; 4]) -> Result<()> {
        self.save_animation(animation, || {
            for (zone, color) in ZONES_ALL.into_iter().zip(colors) {
                self.elc.start_series(&[zone], 1)?;
                self.elc.add_action(&[solid(color, DURATION_MAX)])?;
            }
            Ok(())
        })
    }

    fn battery_flashing(&self) -> Result<()> {
        self.save_animation(DC_LOW, || {
            self.elc.start_series(&ZONES_ALL, 1)?;
            self.elc.add_action(&[solid(RED, DURATION_BATTERY_LOW)])?;
            self.elc.add_action(&[solid(OFF, DURATION_BATTERY_LOW)])
        })
    }

    fn finish(&self) -> Result<()> {
        self.battery_flashing()?;
        self.elc.reset();
        Ok(())
    }

    // Nos efeitos em ciclo só `Off` age na bateria: as cores na bateria sempre foram as da tomada.
    fn save_cycle(&self, battery: Battery, body: &impl Fn() -> Result<()>) -> Result<()> {
        for animation in [AC_CHARGED, AC_CHARGING, DC_ON] {
            if animation == DC_ON && battery == Battery::Off {
                self.apply_color(animation, OFF)?;
            } else {
                self.save_animation(animation, body)?;
            }
        }
        Ok(())
    }

    pub fn set_static(&self, color: [u8; 3], battery: Battery) -> Result<()> {
        self.set_dim(0)?;
        self.apply_color(AC_SLEEP, OFF)?;
        self.apply_color(AC_CHARGED, color)?;
        self.apply_color(AC_CHARGING, color)?;
        self.apply_color(DC_SLEEP, OFF)?;
        self.apply_color(DC_ON, battery.color(color))?;
        self.finish()
    }

    pub fn set_morph(&self, color: [u8; 3], duration: u16, battery: Battery) -> Result<()> {
        self.set_dim(0)?;
        self.apply_color(AC_SLEEP, OFF)?;
        self.apply_morph(AC_CHARGED, color, duration)?;
        self.apply_morph(AC_CHARGING, color, duration)?;
        self.apply_color(DC_SLEEP, OFF)?;
        self.apply_morph(DC_ON, battery.color(color), duration)?;
        self.finish()
    }

    pub fn set_four_zone_colors(&self, colors: [[u8; 3]; 4], battery: Battery) -> Result<()> {
        self.set_dim(0)?;
        self.apply_color(AC_SLEEP, OFF)?;
        self.apply_color(DC_SLEEP, OFF)?;
        self.apply_zones(AC_CHARGED, colors)?;
        self.apply_zones(AC_CHARGING, colors)?;
        self.apply_zones(DC_ON, colors.map(|color| battery.color(color)))?;
        self.finish()
    }

    pub fn set_spectrum(&self, duration: u16, battery: Battery) -> Result<()> {
        self.set_dim(0)?;
        let cycle = spectrum(duration);
        self.save_cycle(battery, &|| {
            self.elc.start_series(&ZONES_ALL, 1)?;
            self.elc.add_action(&cycle)
        })?;
        self.finish()
    }

    pub fn set_rainbow(&self, duration: u16, battery: Battery) -> Result<()> {
        self.set_dim(0)?;
        let zones = rainbow(duration);
        self.save_cycle(battery, &|| {
            for (zone, cycle) in ZONES_ALL.into_iter().zip(zones) {
                self.elc.start_series(&[zone], 1)?;
                self.elc.add_action(&cycle)?;
            }
            Ok(())
        })?;
        self.finish()
    }

    pub fn remove_all_animations(&self) -> Result<()> {
        self.set_static(OFF, Battery::Same)?;
        self.set_dim(100)?;
        self.elc.reset();
        Ok(())
    }

    pub fn set_dim(&self, level: u8) -> Result<()> {
        self.elc.dim(&ZONES_ALL, level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respirar_vai_da_cor_ao_preto_e_volta() {
        let colors = breathing([10, 20, 30], 500).map(|action| action.color);
        assert_eq!(colors, [[10, 20, 30], OFF, [10, 20, 30]]);
    }

    #[test]
    fn zonas_do_arco_iris_sao_diferentes() {
        let zones = rainbow(128);
        for (index, zone) in zones.iter().enumerate() {
            assert!(
                zones
                    .iter()
                    .skip(index.saturating_add(1))
                    .all(|other| other != zone),
                "zona {index}"
            );
        }
    }
}
