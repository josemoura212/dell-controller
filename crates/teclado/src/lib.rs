//! Luz do teclado do Dell G15 pelo controlador AW-ELC (USB 187c).
//!
//! Protocolo de Cem Kaya, Dell-G-Series-Controller, GPL-3.0:
//! <https://github.com/cemkaya-mpi/Dell-G-Series-Controller>

mod elc;
mod elc_constants;
mod hid_report;
mod keyboard;

pub use keyboard::{Battery, KeyboardController};
