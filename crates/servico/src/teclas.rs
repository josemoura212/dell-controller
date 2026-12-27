use std::fs::File;
use std::io::Read;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::comando::Comando;
use crate::registrar;
use crate::servidor::Servico;

const TECLADO: &str = "/dev/input/by-path/platform-i8042-serio-0-event-kbd";
const TIPO_MSC: u16 = 4;
const CODIGO_SCAN: u16 = 4;
const TECLA_G: i32 = 104;
const TECLA_LUZ: i32 = 105;
const REPETICAO: Duration = Duration::from_millis(400);
const NOVA_TENTATIVA: Duration = Duration::from_secs(5);

/// Evento do kernel: 16 bytes de tempo, tipo (u16), código (u16) e valor (i32).
const fn interpretar(evento: [u8; 24]) -> Option<Comando> {
    let [.., t0, t1, c0, c1, v0, v1, v2, v3] = evento;
    if u16::from_ne_bytes([t0, t1]) != TIPO_MSC || u16::from_ne_bytes([c0, c1]) != CODIGO_SCAN {
        return None;
    }
    match i32::from_ne_bytes([v0, v1, v2, v3]) {
        TECLA_G => Some(Comando::AlternarModo),
        TECLA_LUZ => Some(Comando::AlternarLuz),
        _ => None,
    }
}

#[derive(Debug, Default)]
struct Repeticao {
    ultima: Option<(Comando, Instant)>,
}

impl Repeticao {
    // A janela conta do último evento visto, para a tecla segurada valer uma vez só.
    fn aceitar(&mut self, comando: Comando, agora: Instant) -> bool {
        let repetida = self.ultima.is_some_and(|(anterior, quando)| {
            anterior == comando && agora.duration_since(quando) < REPETICAO
        });
        self.ultima = Some((comando, agora));
        !repetida
    }
}

fn escutar(servico: &Servico, erro_anterior: &mut Option<String>) -> Result<()> {
    let mut teclado = File::open(TECLADO).with_context(|| format!("abrir {TECLADO}"))?;
    let mut repeticao = Repeticao::default();
    let mut evento = [0; 24];
    loop {
        teclado
            .read_exact(&mut evento)
            .with_context(|| format!("ler {TECLADO}"))?;
        *erro_anterior = None;
        if let Some(comando) = interpretar(evento)
            && repeticao.aceitar(comando, Instant::now())
        {
            // Falhas de gravação já saem no journal dentro de executar.
            servico.executar(comando);
        }
    }
}

pub(crate) fn vigiar(servico: &Servico) {
    let mut erro_anterior = None;
    loop {
        if let Err(erro) = escutar(servico, &mut erro_anterior) {
            let mensagem = format!("teclas: {erro:#}");
            if erro_anterior.as_ref() != Some(&mensagem) {
                registrar(&mensagem);
                erro_anterior = Some(mensagem);
            }
        }
        thread::sleep(NOVA_TENTATIVA);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evento(tipo: u16, codigo: u16, valor: i32) -> [u8; 24] {
        let mut bytes = [0; 24];
        bytes[16..18].copy_from_slice(&tipo.to_ne_bytes());
        bytes[18..20].copy_from_slice(&codigo.to_ne_bytes());
        bytes[20..].copy_from_slice(&valor.to_ne_bytes());
        bytes
    }

    #[test]
    fn le_o_evento_de_24_bytes() {
        assert_eq!(interpretar(evento(4, 4, 104)), Some(Comando::AlternarModo));
        assert_eq!(interpretar(evento(4, 4, 105)), Some(Comando::AlternarLuz));
        assert_eq!(interpretar(evento(4, 4, 30)), None);
        assert_eq!(interpretar(evento(1, 4, 104)), None);
    }

    #[test]
    fn ignora_repeticao_da_mesma_tecla() {
        let inicio = Instant::now();
        let depois = |ms| inicio.checked_add(Duration::from_millis(ms)).unwrap();
        let mut repeticao = Repeticao::default();
        assert!(repeticao.aceitar(Comando::AlternarModo, inicio));
        assert!(!repeticao.aceitar(Comando::AlternarModo, depois(100)));
        // Segurar a tecla renova o prazo a cada evento, mesmo ignorado.
        assert!(!repeticao.aceitar(Comando::AlternarModo, depois(450)));
        assert!(!repeticao.aceitar(Comando::AlternarModo, depois(800)));
        assert!(repeticao.aceitar(Comando::AlternarLuz, depois(850)));
        assert!(repeticao.aceitar(Comando::AlternarLuz, depois(1300)));
    }
}
