use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, px, relative, rgb,
};

use super::{bolinha, botao, cartao, quadradinho};
use crate::app::Painel;
use crate::status::{Cor, Luz};
use crate::theme::{self, Destaque};

const ALTURA_DO_MAPA: f32 = 82.;

type Tecla = [u8; 4];

pub(super) struct Zona {
    id: &'static str,
    pub(super) legenda: &'static str,
    pub(super) descricao: &'static str,
    largura: f32,
    teclas: &'static [Tecla],
    marcadas: &'static [(Tecla, &'static str)],
}

const TECLAS_1: &[Tecla] = &[
    [3, 3, 20, 12],
    [26, 3, 20, 12],
    [49, 3, 20, 12],
    [72, 3, 20, 12],
    [95, 3, 22, 12],
    [3, 18, 24, 13],
    [30, 18, 20, 13],
    [76, 18, 20, 13],
    [99, 18, 18, 13],
    [3, 34, 28, 13],
    [100, 34, 17, 13],
    [3, 50, 32, 13],
    [38, 50, 18, 13],
    [59, 50, 18, 13],
    [80, 50, 18, 13],
    [101, 50, 16, 13],
    [3, 66, 26, 13],
    [32, 66, 24, 13],
    [59, 66, 24, 13],
    [86, 66, 31, 13],
];

const WASD: &[(Tecla, &str)] = &[
    ([53, 18, 20, 13], "W"),
    ([34, 34, 19, 13], "A"),
    ([56, 34, 19, 13], "S"),
    ([78, 34, 19, 13], "D"),
];

const TECLAS_2: &[Tecla] = &[
    [3, 3, 20, 12],
    [26, 3, 20, 12],
    [49, 3, 20, 12],
    [72, 3, 20, 12],
    [95, 3, 18, 12],
    [3, 18, 20, 13],
    [26, 18, 20, 13],
    [49, 18, 20, 13],
    [72, 18, 20, 13],
    [95, 18, 18, 13],
    [3, 34, 20, 13],
    [26, 34, 20, 13],
    [49, 34, 20, 13],
    [72, 34, 20, 13],
    [95, 34, 18, 13],
    [3, 50, 20, 13],
    [26, 50, 20, 13],
    [49, 50, 20, 13],
    [72, 50, 20, 13],
    [95, 50, 18, 13],
    [3, 66, 110, 13],
];

const TECLAS_3: &[Tecla] = &[
    [3, 3, 20, 12],
    [26, 3, 20, 12],
    [49, 3, 20, 12],
    [72, 3, 45, 12],
    [3, 18, 20, 13],
    [26, 18, 20, 13],
    [49, 18, 20, 13],
    [72, 18, 45, 29],
    [3, 34, 20, 13],
    [26, 34, 20, 13],
    [49, 34, 20, 13],
    [3, 50, 20, 13],
    [26, 50, 20, 13],
    [49, 50, 38, 13],
    [90, 50, 27, 13],
    [3, 66, 32, 13],
    [38, 66, 24, 13],
    [65, 66, 24, 13],
    [92, 66, 25, 13],
];

const TECLAS_4: &[Tecla] = &[
    [3, 3, 18, 12],
    [24, 3, 18, 12],
    [45, 3, 18, 12],
    [66, 3, 19, 12],
    [3, 18, 18, 13],
    [24, 18, 18, 13],
    [45, 18, 18, 13],
    [66, 18, 19, 29],
    [3, 34, 18, 13],
    [24, 34, 18, 13],
    [45, 34, 18, 13],
    [3, 50, 18, 13],
    [24, 50, 18, 13],
    [45, 50, 18, 13],
    [66, 50, 19, 29],
    [3, 66, 39, 13],
    [45, 66, 18, 13],
];

pub(super) static ZONAS: [Zona; 4] = [
    Zona {
        id: "zona-1",
        legenda: "WASD",
        descricao: "Esquerda · WASD",
        largura: 120.,
        teclas: TECLAS_1,
        marcadas: WASD,
    },
    Zona {
        id: "zona-2",
        legenda: "T-I / B-M",
        descricao: "Centro · T-I / B-M",
        largura: 116.,
        teclas: TECLAS_2,
        marcadas: &[],
    },
    Zona {
        id: "zona-3",
        legenda: "Setas",
        descricao: "Direita · Setas",
        largura: 120.,
        teclas: TECLAS_3,
        marcadas: &[],
    },
    Zona {
        id: "zona-4",
        legenda: "Tecl. Num",
        descricao: "Teclado numérico",
        largura: 88.,
        teclas: TECLAS_4,
        marcadas: &[],
    },
];

fn luz_das_zonas(luz: Option<Luz>) -> Option<[Cor; 4]> {
    match luz? {
        Luz::Espectro => Some(theme::PREVIA_ESPECTRO),
        Luz::Arcoiris => Some(theme::PREVIA_ARCOIRIS),
        outra => outra.cores(),
    }
}

fn caixa(tecla: Tecla, largura: f32) -> Div {
    let [esquerda, topo, comprimento, altura] = tecla;
    div()
        .absolute()
        .left(relative(f32::from(esquerda) / largura))
        .top(relative(f32::from(topo) / ALTURA_DO_MAPA))
        .w(relative(f32::from(comprimento) / largura))
        .h(relative(f32::from(altura) / ALTURA_DO_MAPA))
        .rounded(px(2.))
        .bg(theme::fundo())
}

fn mapa(zona: &Zona, cor: Option<Cor>) -> Div {
    let preenchimento = cor.map_or_else(theme::elevado, |c| rgb(c.0));
    let letra = cor.map_or_else(theme::texto_apagado, |c| rgb(c.0));
    div()
        .relative()
        .w_full()
        .aspect_ratio(zona.largura / ALTURA_DO_MAPA)
        .rounded(px(3.))
        .bg(preenchimento)
        .children(zona.teclas.iter().map(|&tecla| caixa(tecla, zona.largura)))
        .children(zona.marcadas.iter().map(|&(tecla, marca)| {
            caixa(tecla, zona.largura)
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(theme::texto())
                .text_size(px(7.))
                .font_weight(FontWeight::BOLD)
                .text_color(letra)
                .child(marca)
        }))
}

fn legenda(zona: &Zona, indice: usize, marcada: bool, destaque: Destaque) -> Div {
    let numero = indice.saturating_add(1);
    let cor_do_nome = if marcada {
        destaque.texto
    } else {
        theme::texto()
    };
    h_flex()
        .justify_between()
        .gap(px(4.))
        .px(px(2.))
        .child(
            h_flex()
                .gap(px(5.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cor_do_nome)
                .when(marcada, |el| el.child(bolinha(destaque.cor, 7.)))
                .child(format!("Z{numero}")),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme::texto_apagado())
                .child(zona.legenda),
        )
}

fn codigo(cor: Option<Cor>, mono: &SharedString) -> Div {
    h_flex()
        .gap(px(5.))
        .px(px(2.))
        .font_family(mono.clone())
        .text_size(px(10.))
        .text_color(theme::texto_secundario())
        .children(cor.map(|c| quadradinho(rgb(c.0), 8.)))
        .child(cor.map_or_else(|| "--".to_owned(), |c| format!("#{c}")))
}

struct Estado {
    previa: Option<Cor>,
    real: Option<Cor>,
    marcada: bool,
    clicavel: bool,
    destaque: Destaque,
}

fn botao_da_zona(
    zona: &Zona,
    indice: usize,
    estado: &Estado,
    mono: &SharedString,
) -> Stateful<Div> {
    botao(zona.id, estado.clicavel, estado.destaque)
        .opacity(1.)
        .flex_col()
        .items_stretch()
        .justify_start()
        .gap(px(6.))
        .p(px(6.))
        .rounded(px(6.))
        .bg(theme::fundo())
        .flex_grow(zona.largura)
        .flex_basis(px(0.))
        .min_w_0()
        .when(estado.marcada, |el| {
            el.border_2()
                .border_color(estado.destaque.cor)
                .bg(estado.destaque.fundo)
                .p(px(5.))
        })
        .child(mapa(zona, estado.previa))
        .child(legenda(zona, indice, estado.marcada, estado.destaque))
        .child(codigo(estado.real, mono))
}

pub(super) fn painel(painel: &Painel, mono: &SharedString, cx: &Context<Painel>) -> Div {
    let previa = luz_das_zonas(painel.status.luz);
    let real = painel.status.luz.and_then(Luz::cores);
    let clicavel = painel.conectado() && matches!(painel.status.luz, Some(Luz::Zonas(_)));
    let destaque = painel.destaque();
    cartao()
        .p(px(10.))
        .child(
            h_flex()
                .items_start()
                .gap(px(6.))
                .children(ZONAS.iter().enumerate().map(|(indice, zona)| {
                    let estado = Estado {
                        previa: previa.and_then(|cores| cores.get(indice).copied()),
                        real: real.and_then(|cores| cores.get(indice).copied()),
                        marcada: clicavel && painel.zona == indice,
                        clicavel,
                        destaque,
                    };
                    botao_da_zona(zona, indice, &estado, mono).when(clicavel, |el| {
                        el.on_click(cx.listener(move |painel, _, window, cx| {
                            painel.escolher_zona(indice, window, cx);
                        }))
                    })
                })),
        )
}
