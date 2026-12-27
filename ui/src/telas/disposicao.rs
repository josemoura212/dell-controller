use gpui_kit::SharedString;

use crate::theme::Paleta;

pub(super) const LARGURA_DUAS: f32 = 1100.;
pub(super) const LARGURA_TRES: f32 = 1600.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Disposicao {
    Uma,
    Duas,
    Tres,
}

pub(super) const fn de_largura(largura: f32) -> Disposicao {
    if largura >= LARGURA_TRES {
        Disposicao::Tres
    } else if largura >= LARGURA_DUAS {
        Disposicao::Duas
    } else {
        Disposicao::Uma
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Medidas {
    pub(super) margem_x: f32,
    pub(super) margem_y: f32,
    pub(super) vao: f32,
    pub(super) pad_cartao: f32,
    pub(super) pad_painel: f32,
    pub(super) arco: f32,
    pub(super) numero: f32,
    pub(super) unidade: f32,
    pub(super) valor: f32,
    pub(super) titulo_cartao: f32,
    pub(super) marca: f32,
    pub(super) modo_h: f32,
    pub(super) modo_fs: f32,
    pub(super) pilula_h: f32,
    pub(super) pilula_fs: f32,
    pub(super) secao: f32,
    pub(super) meta: f32,
    pub(super) zona: f32,
    pub(super) hex: f32,
    pub(super) amostra: f32,
    pub(super) barra: f32,
}

const GRANDE: Medidas = Medidas {
    margem_x: 28.,
    margem_y: 20.,
    vao: 20.,
    pad_cartao: 20.,
    pad_painel: 22.,
    arco: 312.,
    numero: 78.,
    unidade: 22.,
    valor: 28.,
    titulo_cartao: 20.,
    marca: 14.,
    modo_h: 46.,
    modo_fs: 16.,
    pilula_h: 40.,
    pilula_fs: 14.,
    secao: 16.,
    meta: 13.,
    zona: 14.,
    hex: 12.,
    amostra: 28.,
    barra: 14.,
};

const MEDIA: Medidas = Medidas {
    margem_x: 14.,
    margem_y: 12.,
    vao: 12.,
    pad_cartao: 16.,
    pad_painel: 16.,
    arco: 228.,
    numero: 54.,
    unidade: 16.,
    valor: 20.,
    titulo_cartao: 16.,
    marca: 12.,
    modo_h: 36.,
    modo_fs: 14.,
    pilula_h: 32.,
    pilula_fs: 13.,
    secao: 14.,
    meta: 12.,
    zona: 12.,
    hex: 11.,
    amostra: 24.,
    barra: 10.,
};

const PEQUENA: Medidas = Medidas {
    modo_h: 32.,
    modo_fs: 13.,
    pad_cartao: 14.,
    arco: 214.,
    numero: 48.,
    unidade: 15.,
    valor: 19.,
    ..MEDIA
};

pub(super) const fn medidas(disposicao: Disposicao) -> Medidas {
    match disposicao {
        Disposicao::Tres => GRANDE,
        Disposicao::Duas => MEDIA,
        Disposicao::Uma => PEQUENA,
    }
}

pub(super) struct Estilo {
    pub(super) paleta: Paleta,
    pub(super) medidas: Medidas,
    pub(super) disposicao: Disposicao,
    pub(super) mono: SharedString,
    pub(super) pulso: f32,
    pub(super) carregando: bool,
}

#[cfg(test)]
mod tests {
    use super::{Disposicao, de_largura, medidas};

    #[test]
    fn ate_1099_e_uma_coluna() {
        for largura in [0., 900., 1098.9, 1099.] {
            assert_eq!(de_largura(largura), Disposicao::Uma, "{largura}");
        }
    }

    #[test]
    fn de_1100_a_1599_sao_duas_colunas() {
        for largura in [1100., 1280., 1599.] {
            assert_eq!(de_largura(largura), Disposicao::Duas, "{largura}");
        }
    }

    #[test]
    fn de_1600_em_diante_sao_tres_colunas() {
        for largura in [1600., 1920., 3840.] {
            assert_eq!(de_largura(largura), Disposicao::Tres, "{largura}");
        }
    }

    #[test]
    fn medidas_crescem_com_a_largura() {
        let uma = medidas(Disposicao::Uma);
        let duas = medidas(Disposicao::Duas);
        let tres = medidas(Disposicao::Tres);
        assert!(uma.arco < duas.arco && duas.arco < tres.arco);
        assert!(uma.numero < duas.numero && duas.numero < tres.numero);
        assert!(uma.modo_h < duas.modo_h && duas.modo_h < tres.modo_h);
    }
}
