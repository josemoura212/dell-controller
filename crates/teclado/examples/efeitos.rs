//! Aplica cada efeito por 8 s no teclado: `cargo run -p teclado --example efeitos`.

use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use teclado::KeyboardController;

const ESPERA: Duration = Duration::from_secs(8);
const LARANJA: [u8; 3] = [255, 96, 0];

fn mostrar(nome: &str, aplicar: fn(&KeyboardController) -> Result<()>) -> Result<()> {
    writeln!(io::stdout(), "{nome}")?;
    aplicar(&KeyboardController::new()?)?;
    thread::sleep(ESPERA);
    Ok(())
}

fn main() -> Result<()> {
    mostrar("apagada", KeyboardController::remove_all_animations)?;
    mostrar("fixa laranja", |teclado| teclado.set_static(LARANJA))?;
    mostrar("fixa laranja com brilho 30%", |teclado| teclado.set_dim(70))?;
    mostrar("zonas: vermelho, verde, azul e branco", |teclado| {
        teclado.set_four_zone_colors([[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]])
    })?;
    mostrar("respirar laranja", |teclado| {
        teclado.set_morph(LARANJA, 500)
    })?;
    mostrar("espectro", |teclado| teclado.set_spectrum(128))?;
    mostrar("arco-íris", |teclado| teclado.set_rainbow(128))
}
