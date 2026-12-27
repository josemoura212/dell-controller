use std::fs;
use std::path::Path;
use std::sync::mpsc::Receiver;

use anyhow::{Context, Result};
use teclado::KeyboardController;

use crate::comando::{Luz, Velocidade};
use crate::registrar;

const DURACAO_RESPIRAR: u16 = 500;
const DURACAO_CORES: u16 = 128;
const LUZ_DE_FUNDO: &str = "/sys/class/leds/dell::kbd_backlight";

type Pedido = (Option<Luz>, Option<u8>, Velocidade);

fn aplicar_efeito(teclado: &KeyboardController, luz: Luz, velocidade: Velocidade) -> Result<()> {
    match luz {
        Luz::Fixa(cor) => teclado.set_static(cor),
        Luz::Zonas(cores) => teclado.set_four_zone_colors(cores),
        Luz::Respirar(cor) => teclado.set_morph(cor, velocidade.duracao(DURACAO_RESPIRAR)),
        Luz::Espectro => teclado.set_spectrum(velocidade.duracao(DURACAO_CORES)),
        Luz::Arcoiris => teclado.set_rainbow(velocidade.duracao(DURACAO_CORES)),
        Luz::Apagada => teclado.remove_all_animations(),
    }
}

// Há um segundo brilho, do firmware: em 0 o teclado fica apagado mesmo com o efeito aplicado.
fn acender_fundo() -> Result<()> {
    let pasta = Path::new(LUZ_DE_FUNDO);
    let atual = fs::read_to_string(pasta.join("brightness")).context("ler a luz de fundo")?;
    if atual.trim() != "0" {
        return Ok(());
    }
    let maximo = fs::read_to_string(pasta.join("max_brightness")).context("ler o brilho máximo")?;
    fs::write(pasta.join("brightness"), maximo.trim()).context("acender a luz de fundo")
}

fn aplicar(anterior: Option<Pedido>, (luz, brilho, velocidade): Pedido) -> Result<()> {
    let animada = matches!(luz, Some(Luz::Respirar(_) | Luz::Espectro | Luz::Arcoiris));
    let mesma_luz = anterior.is_some_and(|(aplicada, _, anterior)| {
        aplicada == luz && (anterior == velocidade || !animada)
    });
    // Sem escolha nenhuma não se abre o aparelho. Apagada não tem brilho: o dim o acenderia.
    let apagada = luz == Some(Luz::Apagada);
    if (luz.is_none() && brilho.is_none()) || (mesma_luz && apagada) {
        return Ok(());
    }
    // Abre e solta o dispositivo a cada mudança.
    let teclado = KeyboardController::new()?;
    if let Some(nova) = luz
        && !mesma_luz
    {
        aplicar_efeito(&teclado, nova, velocidade)?;
        if !apagada && let Err(erro) = acender_fundo() {
            registrar(&format!("luz: {erro:#}"));
        }
    }
    // Os efeitos deixam o brilho em 100%; só a mudança de brilho precisa voltar para 100.
    if let Some(brilho) = brilho
        && !apagada
        && (mesma_luz || luz.is_none() || brilho < 100)
    {
        teclado.set_dim(100_u8.saturating_sub(brilho))?;
    }
    Ok(())
}

pub(crate) fn cuidar(pedidos: &Receiver<Pedido>) {
    let mut aplicado = None;
    while let Ok(primeiro) = pedidos.recv() {
        // Só o pedido mais novo interessa: arrastar o brilho na tela manda vários seguidos.
        let pedido = pedidos.try_iter().last().unwrap_or(primeiro);
        if aplicado == Some(pedido) {
            continue;
        }
        let resultado = aplicar(aplicado, pedido);
        // Depois de uma falha não se sabe o que ficou no teclado: o próximo pedido aplica tudo.
        aplicado = resultado.is_ok().then_some(pedido);
        if let Err(erro) = resultado {
            registrar(&format!("luz: {erro:#}"));
        }
    }
}
