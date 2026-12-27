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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paleta {
    pub(crate) cor: Rgba,
    pub(crate) escuro: Rgba,
    pub(crate) sobre: Rgba,
    pub(crate) texto_modo: Rgba,
    pub(crate) fundo: Rgba,
    pub(crate) topo: Rgba,
    pub(crate) heroi_topo: Rgba,
    pub(crate) heroi_base: Rgba,
    pub(crate) painel: Rgba,
    pub(crate) poco: Rgba,
    pub(crate) controle: Rgba,
    pub(crate) borda: Rgba,
    pub(crate) borda_forte: Rgba,
    pub(crate) trilha: Rgba,
    pub(crate) texto: Rgba,
    pub(crate) secundario: Rgba,
    pub(crate) apagado: Rgba,
}

const SILENCIO: [u32; 17] = [
    0x005C_C8FF,
    0x0032_ACEB,
    0x0004_1018,
    0x006F_D0FF,
    0x0006_0B11,
    0x000D_1F31,
    0x0011_2133,
    0x000B_1520,
    0x0009_111A,
    0x0004_080D,
    0x0011_1F2E,
    0x001B_3047,
    0x002C_5075,
    0x0016_273A,
    0x00EC_F6FF,
    0x00A6_C2DC,
    0x0082_A3C2,
];

const AUTO: [u32; 17] = [
    0x00A0_00FF,
    0x007B_00C4,
    0x00FF_FFFF,
    0x00DC_96FF,
    0x0009_0610,
    0x001B_0C30,
    0x001D_1133,
    0x0012_0B1F,
    0x000F_0A19,
    0x0006_040B,
    0x0019_122B,
    0x0028_1C40,
    0x0049_2E78,
    0x0022_1738,
    0x00F5_EFFF,
    0x00C0_AEDD,
    0x009A_87BA,
];

const G_MODE: [u32; 17] = [
    0x0039_FF14,
    0x0021_D60B,
    0x0004_1204,
    0x004D_FF2E,
    0x0005_0C06,
    0x000D_2410,
    0x0010_2513,
    0x000A_170C,
    0x0008_1209,
    0x0003_0804,
    0x0010_2213,
    0x001B_3920,
    0x002D_6135,
    0x0015_2D19,
    0x00ED_FFEB,
    0x00A6_CCA9,
    0x0081_AD85,
];

const NEUTRA: [u32; 17] = [
    0x0084_8E9D,
    0x0064_6D7A,
    0x000F_1114,
    0x00A7_B0BE,
    0x000F_1114,
    0x0016_191E,
    0x001E_2229,
    0x0016_191E,
    0x0016_191E,
    0x000B_0D10,
    0x001E_2229,
    0x002B_313B,
    0x0046_4F5E,
    0x002B_313B,
    0x00F1_F3F5,
    0x00A7_B0BE,
    0x0084_8E9D,
];

fn cor(valor: u32) -> Rgba {
    rgb(valor)
}

pub(crate) fn paleta(modo: Option<Modo>, conectado: bool) -> Paleta {
    let valores = match modo.filter(|_| conectado) {
        Some(Modo::Silencio) => SILENCIO,
        Some(Modo::Auto) => AUTO,
        Some(Modo::Max) => G_MODE,
        None => NEUTRA,
    };
    let [
        destaque,
        escuro,
        sobre,
        texto_modo,
        fundo,
        topo,
        heroi_topo,
        heroi_base,
        painel,
        poco,
        controle,
        borda,
        borda_forte,
        trilha,
        texto,
        secundario,
        apagado,
    ] = valores.map(cor);
    Paleta {
        cor: destaque,
        escuro,
        sobre,
        texto_modo,
        fundo,
        topo,
        heroi_topo,
        heroi_base,
        painel,
        poco,
        controle,
        borda,
        borda_forte,
        trilha,
        texto,
        secundario,
        apagado,
    }
}

pub(crate) fn alerta() -> Rgba {
    rgb(0x00FF_B020)
}

pub(crate) fn alerta_texto() -> Rgba {
    rgb(0x00FF_C44D)
}

pub(crate) fn critico() -> Rgba {
    rgb(0x00FF_4747)
}

pub(crate) fn critico_texto() -> Rgba {
    rgb(0x00FF_7575)
}

pub(crate) fn ok() -> Rgba {
    rgb(0x003E_E075)
}

pub(crate) fn ok_fundo() -> Rgba {
    rgb(0x000B_2415)
}

pub(crate) fn ok_borda() -> Rgba {
    rgb(0x001E_5733)
}

pub(crate) fn erro_fundo() -> Rgba {
    rgb(0x0028_0D11)
}

pub(crate) fn erro_borda() -> Rgba {
    rgb(0x007A_2029)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Rgba, rgb};

    use super::{Paleta, paleta};
    use crate::status::Modo;

    const MODOS: [Modo; 3] = [Modo::Silencio, Modo::Auto, Modo::Max];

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

    fn todas() -> Vec<Paleta> {
        MODOS
            .into_iter()
            .map(|modo| paleta(Some(modo), true))
            .chain([paleta(None, true)])
            .collect()
    }

    #[test]
    fn cor_de_cada_modo() {
        assert_eq!(paleta(Some(Modo::Silencio), true).cor, rgb(0x005C_C8FF));
        assert_eq!(paleta(Some(Modo::Auto), true).cor, rgb(0x00A0_00FF));
        assert_eq!(paleta(Some(Modo::Max), true).cor, rgb(0x0039_FF14));
        assert_eq!(paleta(Some(Modo::Auto), true).fundo, rgb(0x0009_0610));
    }

    #[test]
    fn sem_modo_ou_sem_servico_fica_neutro() {
        let neutra = paleta(None, true);
        assert_eq!(paleta(None, false), neutra);
        for modo in MODOS {
            assert_eq!(paleta(Some(modo), false), neutra);
            assert_ne!(paleta(Some(modo), true), neutra);
        }
    }

    #[test]
    fn texto_sobre_a_cor_do_modo_tem_contraste() {
        for p in todas() {
            assert!(contraste(p.sobre, p.cor) >= 4.5, "{:?}", p.cor);
            assert!(contraste(p.sobre, p.escuro) >= 3.0, "{:?}", p.cor);
        }
    }

    #[test]
    fn textos_leem_sobre_os_fundos() {
        for p in todas() {
            assert!(contraste(p.texto, p.painel) >= 7.0, "{:?}", p.cor);
            assert!(contraste(p.secundario, p.painel) >= 7.0, "{:?}", p.cor);
            assert!(contraste(p.apagado, p.painel) >= 4.5, "{:?}", p.cor);
            assert!(contraste(p.texto_modo, p.heroi_base) >= 4.5, "{:?}", p.cor);
            assert!(contraste(p.cor, p.fundo) >= 3.0, "{:?}", p.cor);
        }
    }
}
