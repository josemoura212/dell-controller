use gpui_kit::component::color_picker::ColorPicker;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::Input;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, ParentElement as _, StatefulInteractiveElement as _, Styled as _, px, rgb,
};

use super::disposicao::Estilo;
use super::zonas::ZONAS;
use super::{botao, pilula, sombra};
use crate::app::Painel;
use crate::status::Efeito;
use crate::theme;

fn abas_de_zona(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let conectado = painel.conectado();
    let todas = botao("aplicar-em-todas", conectado, e)
        .h(px(e.medidas.pilula_h))
        .px(px(12.))
        .flex_shrink_0()
        .rounded(px(9.))
        .text_size(px(e.medidas.pilula_fs))
        .text_color(p.texto)
        .child("Aplicar em todas")
        .when(conectado, |el| {
            el.on_click(cx.listener(|painel, _, window, cx| painel.aplicar_em_todas(window, cx)))
        });
    h_flex()
        .gap(px(8.))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(6.))
                .children(ZONAS.iter().enumerate().map(|(indice, zona)| {
                    pilula(
                        format!("aba-{}", zona.nome),
                        zona.nome,
                        painel.zona == indice,
                        conectado,
                        e,
                    )
                    .flex_1()
                    .when(conectado, |el| {
                        el.on_click(cx.listener(move |painel, _, window, cx| {
                            painel.escolher_zona(indice, window, cx);
                        }))
                    })
                })),
        )
        .child(todas)
}

fn amostras(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let ativa = painel.cor_ativa();
    h_flex()
        .flex_wrap()
        .gap(px(8.))
        .children(theme::AMOSTRAS.into_iter().map(|cor| {
            botao(("cor", u64::from(cor.0)), painel.conectado(), e)
                .size(px(e.medidas.amostra))
                .rounded(px(6.))
                .border_color(p.borda_forte)
                .bg(rgb(cor.0))
                .aria_label(format!("Cor {cor}"))
                .when(ativa == cor, |el| {
                    el.border_color(p.fundo)
                        .shadow(vec![sombra(p.texto, 4.), sombra(p.fundo, 2.)])
                })
                .on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_cor(cor, window, cx);
                }))
        }))
}

pub(super) fn cores(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let zonas = painel.efeito() == Some(Efeito::Zonas);
    v_flex()
        .gap(px(10.))
        .when(zonas, |el| el.child(abas_de_zona(painel, e, cx)))
        .child(
            h_flex()
                .flex_wrap()
                .justify_between()
                .gap(px(10.))
                .child(amostras(painel, e, cx))
                .child(
                    h_flex()
                        .gap(px(6.))
                        .flex_shrink_0()
                        .child(
                            Input::new(&painel.hex)
                                .disabled(!painel.conectado())
                                .font_family(e.mono.clone())
                                .w(px(104.)),
                        )
                        .when(painel.conectado(), |el| {
                            el.child(
                                ColorPicker::new(&painel.seletor).accessibility_label("Mais cores"),
                            )
                        }),
                ),
        )
}
