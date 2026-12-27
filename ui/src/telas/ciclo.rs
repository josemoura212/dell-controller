use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    div, px,
};

use super::disposicao::Estilo;
use super::{botao, pilula, titulo};
use crate::app::Painel;
use crate::velocidade::{self, MAXIMO_MS, MINIMO_MS, Velocidade};

fn aviso_de_velocidade(painel: &Painel) -> Option<&'static str> {
    if !painel.conectado() {
        None
    } else if !painel.velocidade_liberada() {
        Some("Disponível apenas nos efeitos")
    } else if !painel.slider_de_velocidade_liberado() {
        Some("Atualize o serviço")
    } else {
        None
    }
}

fn pilula_salva(painel: &Painel, ms: u16, e: &Estilo, cx: &Context<Painel>) -> Div {
    let liberada = painel.slider_de_velocidade_liberado();
    let rotulo = velocidade::em_segundos(ms);
    let esquecer = botao(("esquecer", u64::from(ms)), liberada, e)
        .size(px(e.medidas.pilula_h))
        .rounded(px(9.))
        .text_size(px(e.medidas.pilula_fs))
        .aria_label(format!("Apagar velocidade {rotulo}"))
        .child("×")
        .when(liberada, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.esquecer_velocidade(ms, cx)))
        });
    let ativa = liberada && painel.velocidade_atual() == Some(ms);
    h_flex()
        .gap(px(3.))
        .child(
            pilula(("salva", u64::from(ms)), rotulo, ativa, liberada, e).when(liberada, |el| {
                el.on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_velocidade_salva(ms, window, cx);
                }))
            }),
        )
        .child(esquecer)
}

fn botao_salvar(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let habilitado = painel.pode_salvar_velocidade();
    div().flex_shrink_0().child(
        botao("salvar-velocidade", habilitado, e)
            .h(px(e.medidas.pilula_h))
            .px(px(14.))
            .rounded(px(9.))
            .text_size(px(e.medidas.pilula_fs))
            .when(habilitado, |el| {
                el.border_color(p.cor)
                    .bg(p.cor)
                    .text_color(p.sobre)
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(|painel, _, _, cx| painel.salvar_velocidade(cx)))
            })
            .child("Salvar"),
    )
}

fn atalhos(painel: &Painel, atual: Option<u16>, e: &Estilo, cx: &Context<Painel>) -> Div {
    let liberada = painel.velocidade_liberada();
    h_flex()
        .gap(px(8.))
        .children(Velocidade::TODAS.into_iter().map(|velocidade| {
            let rotulo = format!(
                "{} · {}",
                velocidade.rotulo(),
                velocidade::em_segundos(velocidade.ms())
            );
            pilula(
                velocidade.palavra(),
                rotulo,
                atual == Some(velocidade.ms()),
                liberada,
                e,
            )
            .flex_1()
            .when(liberada, |el| {
                el.on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_velocidade(velocidade, window, cx);
                }))
            })
        }))
}

pub(super) fn velocidade(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let (p, m) = (&e.paleta, &e.medidas);
    let liberada = painel.velocidade_liberada();
    let atual = painel.velocidade_atual().filter(|_| liberada);
    let leitura = atual.map_or_else(|| "--".to_owned(), velocidade::em_segundos);
    let aviso = aviso_de_velocidade(painel).map(|texto| {
        div()
            .text_size(px(m.meta))
            .text_color(p.apagado)
            .child(texto)
    });
    let escala = |texto: String| div().text_size(px(11.)).text_color(p.apagado).child(texto);
    let salvas = painel.velocidades_salvas();
    v_flex()
        .gap(px(10.))
        .child(
            h_flex()
                .justify_between()
                .gap(px(8.))
                .child(titulo("Velocidade do ciclo", e))
                .child(
                    h_flex().gap(px(10.)).children(aviso).child(
                        div()
                            .font_family(e.mono.clone())
                            .text_size(px(m.secao))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.texto_modo)
                            .child(leitura),
                    ),
                ),
        )
        .child(
            h_flex()
                .items_start()
                .gap(px(12.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            Slider::new(&painel.velocidade)
                                .disabled(!painel.slider_de_velocidade_liberado())
                                .bg(p.cor)
                                .text_color(p.texto)
                                .accessibility_label("Velocidade do ciclo"),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .child(escala(format!(
                                    "Devagar {}",
                                    velocidade::em_segundos(MAXIMO_MS)
                                )))
                                .child(escala(format!(
                                    "Rápido {}",
                                    velocidade::em_segundos(MINIMO_MS)
                                ))),
                        ),
                )
                .child(botao_salvar(painel, e, cx)),
        )
        .child(atalhos(painel, atual, e, cx))
        .when(!salvas.is_empty(), |el| {
            el.child(
                h_flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(salvas.iter().map(|&ms| pilula_salva(painel, ms, e, cx))),
            )
        })
}
