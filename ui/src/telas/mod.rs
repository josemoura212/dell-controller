mod ajustes;
mod luz;
mod teclado;
mod termometria;
mod topo;

use std::fmt::Display;

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, BoxShadow, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Rgba, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, px,
};

use crate::app::Painel;
use crate::theme::{self, Destaque};

const LARGURA_DE_DUAS_COLUNAS: f32 = 760.;
const LARGURA_DA_TERMOMETRIA: f32 = 330.;
const LARGURA_MAXIMA: f32 = 1100.;

impl Render for Painel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let estreito = window.viewport_size().width < px(LARGURA_DE_DUAS_COLUNAS);
        let mono = cx.theme().mono_font_family.clone();
        let termometria = termometria::painel(self, &mono)
            .children(ajustes::curva(self, cx))
            .children(ajustes::perfis(self, &mono, cx));
        let luz = luz::painel(self, estreito, &mono, cx);
        h_flex()
            .size_full()
            .justify_center()
            .bg(theme::fundo())
            .text_color(theme::texto())
            .text_size(px(13.))
            .child(
                v_flex()
                    .h_full()
                    .w_full()
                    .max_w(px(LARGURA_MAXIMA))
                    .child(topo::cabecalho(self, estreito, &mono))
                    .children(topo::desligado(self, cx))
                    .child(topo::modos(self, estreito, &mono, cx))
                    .child(corpo(estreito, termometria, luz))
                    .child(topo::rodape(self, &mono)),
            )
    }
}

fn corpo(estreito: bool, termometria: Div, luz: Div) -> AnyElement {
    if estreito {
        return div()
            .id("corpo")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(v_flex().child(termometria).child(luz))
            .into_any_element();
    }
    div()
        .flex()
        .flex_row()
        .items_stretch()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .id("termometria")
                .w(px(LARGURA_DA_TERMOMETRIA))
                .flex_shrink_0()
                .overflow_y_scroll()
                .border_r_1()
                .border_color(theme::borda())
                .child(termometria),
        )
        .child(
            div()
                .id("luz")
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .child(luz),
        )
        .into_any_element()
}

pub(super) fn ou_traco<T: Display>(valor: Option<T>) -> String {
    valor.map_or_else(|| "--".to_owned(), |v| v.to_string())
}

pub(super) fn bolinha(cor: Rgba, lado: f32) -> Div {
    div().flex_shrink_0().size(px(lado)).rounded_full().bg(cor)
}

pub(super) fn quadradinho(cor: Rgba, lado: f32) -> Div {
    div().flex_shrink_0().size(px(lado)).rounded(px(2.)).bg(cor)
}

pub(super) fn cartao() -> Div {
    v_flex()
        .rounded(px(8.))
        .border_1()
        .border_color(theme::borda())
        .bg(theme::superficie())
}

pub(super) fn titulo(texto: &'static str) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::texto_apagado())
        .child(texto)
}

// Enter e Espaço viram clique no próprio GPUI; aqui entram o foco visível e as setas.
pub(super) fn botao(
    id: impl Into<ElementId>,
    habilitado: bool,
    destaque: Destaque,
) -> Stateful<Div> {
    h_flex()
        .justify_center()
        .gap(px(7.))
        .border_1()
        .border_color(theme::borda())
        .bg(theme::elevado())
        .text_color(theme::texto_secundario())
        .font_weight(FontWeight::MEDIUM)
        .id(id)
        .when(!habilitado, |el| el.opacity(0.45))
        .when(habilitado, |el| {
            el.tab_index(0)
                .cursor_pointer()
                .focus_visible(move |estilo| estilo.shadow(anel(destaque.cor)))
                .on_key_down(|evento: &KeyDownEvent, window, cx| {
                    match evento.keystroke.key.as_str() {
                        "left" | "up" => window.focus_prev(cx),
                        "right" | "down" => window.focus_next(cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                })
        })
}

pub(super) fn pilula(
    id: impl Into<ElementId>,
    rotulo: impl Into<SharedString>,
    ativa: bool,
    habilitada: bool,
    destaque: Destaque,
) -> Stateful<Div> {
    let rotulo: SharedString = rotulo.into();
    botao(id, habilitada, destaque)
        .h(px(28.))
        .px(px(11.))
        .rounded(px(6.))
        .text_size(px(12.))
        .when(ativa, |el| {
            el.border_color(destaque.cor)
                .bg(destaque.fundo)
                .text_color(destaque.texto)
                .font_weight(FontWeight::SEMIBOLD)
                .child(bolinha(destaque.cor, 7.))
        })
        .child(rotulo)
}

pub(super) fn anel(cor: Rgba) -> Vec<BoxShadow> {
    vec![sombra(cor, 2.)]
}

pub(super) fn sombra(cor: Rgba, espalhamento: f32) -> BoxShadow {
    BoxShadow {
        color: Hsla::from(cor),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(espalhamento),
        inset: false,
    }
}
