use gpui_kit::{Rgba, rgb};

use crate::status::{Cor, Modo};

pub(crate) const COR_INICIAL: Cor = Cor(0x00A0_00FF);

pub(crate) const AMOSTRAS: [Cor; 8] = [
    Cor(0x00FF_6000),
    Cor(0x00A0_00FF),
    Cor(0x0039_FF14),
    Cor(0x005C_C8FF),
    Cor(0x00FF_3B30),
    Cor(0x00F6_B73C),
    Cor(0x00FF_2D95),
    Cor(0x00F1_F3F5),
];

pub(crate) const PREVIA_ARCOIRIS: [Cor; 4] = [
    Cor(0x00FF_0000),
    Cor(0x00FF_D000),
    Cor(0x0000_FF00),
    Cor(0x0000_00FF),
];

pub(crate) const PREVIA_ESPECTRO: [Cor; 4] = [
    Cor(0x00A0_00FF),
    Cor(0x0000_00FF),
    Cor(0x005C_C8FF),
    Cor(0x0000_FF00),
];

pub(crate) fn fundo() -> Rgba {
    rgb(0x000F_1114)
}

pub(crate) fn superficie() -> Rgba {
    rgb(0x0016_191E)
}

pub(crate) fn elevado() -> Rgba {
    rgb(0x001E_2229)
}

pub(crate) fn borda() -> Rgba {
    rgb(0x002B_313B)
}

pub(crate) fn borda_forte() -> Rgba {
    rgb(0x0046_4F5E)
}

pub(crate) fn texto() -> Rgba {
    rgb(0x00F1_F3F5)
}

pub(crate) fn texto_secundario() -> Rgba {
    rgb(0x00A7_B0BE)
}

pub(crate) fn texto_apagado() -> Rgba {
    rgb(0x0084_8E9D)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Destaque {
    pub(crate) cor: Rgba,
    pub(crate) texto: Rgba,
    pub(crate) fundo: Rgba,
    pub(crate) sobre: Rgba,
}

pub(crate) fn destaque(modo: Option<Modo>, conectado: bool) -> Destaque {
    let (cor, texto, fundo) = match modo.filter(|_| conectado) {
        Some(Modo::Silencio) => (0x005C_C8FF, 0x005C_C8FF, 0x001A_2B35),
        Some(Modo::Auto) => (0x00A0_00FF, 0x00CE_80FF, 0x0022_1330),
        Some(Modo::Max) => (0x0039_FF14, 0x0039_FF14, 0x0012_2611),
        None => (0x0084_8E9D, 0x00A7_B0BE, 0x001E_2229),
    };
    Destaque {
        cor: rgb(cor),
        texto: rgb(texto),
        fundo: rgb(fundo),
        sobre: texto_sobre(rgb(cor)),
    }
}

fn texto_sobre(base: Rgba) -> Rgba {
    let (escuro, claro) = (fundo(), texto());
    if contraste(escuro, base) >= contraste(claro, base) {
        escuro
    } else {
        claro
    }
}

fn luminancia(cor: Rgba) -> f32 {
    let linear = |canal: f32| {
        if canal <= 0.039_28 {
            canal / 12.92
        } else {
            ((canal + 0.055) / 1.055).powf(2.4)
        }
    };
    [(0.2126, cor.r), (0.7152, cor.g), (0.0722, cor.b)]
        .into_iter()
        .map(|(peso, canal)| peso * linear(canal))
        .sum()
}

fn contraste(a: Rgba, b: Rgba) -> f32 {
    let maior = luminancia(a).max(luminancia(b));
    let menor = luminancia(a).min(luminancia(b));
    (maior + 0.05) / (menor + 0.05)
}

pub(crate) fn ok() -> Rgba {
    rgb(0x004A_DE80)
}

pub(crate) fn aviso() -> Rgba {
    rgb(0x00F6_B73C)
}

pub(crate) fn aviso_fundo() -> Rgba {
    rgb(0x002B_2314)
}

pub(crate) fn critico() -> Rgba {
    rgb(0x00FF_6B6B)
}

pub(crate) fn critico_fundo() -> Rgba {
    rgb(0x002E_1719)
}

#[cfg(test)]
mod tests {
    use gpui_kit::rgb;

    use super::{contraste, destaque, fundo};
    use crate::status::Modo;

    const MODOS: [Modo; 3] = [Modo::Silencio, Modo::Auto, Modo::Max];

    #[test]
    fn cor_de_cada_modo() {
        let silencio = destaque(Some(Modo::Silencio), true);
        assert_eq!(silencio.cor, rgb(0x005C_C8FF));
        assert_eq!(silencio.texto, rgb(0x005C_C8FF));
        let auto = destaque(Some(Modo::Auto), true);
        assert_eq!(auto.cor, rgb(0x00A0_00FF));
        assert_eq!(auto.texto, rgb(0x00CE_80FF));
        let max = destaque(Some(Modo::Max), true);
        assert_eq!(max.cor, rgb(0x0039_FF14));
        assert_eq!(max.texto, rgb(0x0039_FF14));
    }

    #[test]
    fn sem_modo_ou_sem_servico_fica_cinza() {
        let cinza = destaque(None, true);
        assert_eq!(destaque(None, false), cinza);
        for modo in MODOS {
            assert_eq!(destaque(Some(modo), false), cinza);
            assert_ne!(destaque(Some(modo), true), cinza);
        }
    }

    #[test]
    fn texto_sobre_fundo_cheio_tem_contraste() {
        let todos = MODOS.map(|modo| destaque(Some(modo), true));
        for d in todos.into_iter().chain([destaque(None, true)]) {
            assert!(contraste(d.sobre, d.cor) >= 4.5, "{:?}", d.cor);
        }
    }

    #[test]
    fn texto_do_destaque_le_sobre_o_fundo_dele() {
        let todos = MODOS.map(|modo| destaque(Some(modo), true));
        for d in todos.into_iter().chain([destaque(None, true)]) {
            assert!(contraste(d.texto, d.fundo) >= 4.5, "{:?}", d.cor);
            assert!(contraste(d.cor, fundo()) >= 3.0, "{:?}", d.cor);
        }
    }
}
