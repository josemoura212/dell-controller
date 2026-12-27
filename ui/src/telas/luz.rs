use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::disposicao::Estilo;
use super::{ciclo, cores, divisor, painel_liso, pilula, teclado, titulo};
use crate::app::Painel;
use crate::status::Efeito;

const PASSO_DO_BRILHO: i8 = 5;
const PASSO_FINO_DO_BRILHO: i8 = 1;

fn efeitos(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    h_flex()
        .gap(px(8.))
        .children(Efeito::TODOS.into_iter().map(|efeito| {
            let ativo = painel.efeito() == Some(efeito);
            pilula(
                efeito.rotulo(),
                efeito.rotulo(),
                ativo,
                painel.conectado(),
                e,
            )
            .flex_1()
            .min_w_0()
            .on_click(cx.listener(move |painel, _, window, cx| {
                painel.escolher_efeito(efeito, window, cx);
            }))
        }))
}

fn brilho(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let (p, m) = (&e.paleta, &e.medidas);
    let porcento = if painel.conectado() {
        format!("{}%", painel.brilho_atual())
    } else {
        "--".to_owned()
    };
    // Na captura, para as setas com o passo de 5 (1 com Shift) não chegarem à barra.
    let setas = cx.listener(|painel, evento: &KeyDownEvent, window, cx| {
        let grau = if evento.keystroke.modifiers.shift {
            PASSO_FINO_DO_BRILHO
        } else {
            PASSO_DO_BRILHO
        };
        let passo = match evento.keystroke.key.as_str() {
            "right" => grau,
            "left" => grau.saturating_neg(),
            _ => return,
        };
        cx.stop_propagation();
        painel.passo_do_brilho(passo, window, cx);
    });
    let escala = |texto: &'static str| div().text_size(px(11.)).text_color(p.apagado).child(texto);
    v_flex()
        .gap(px(8.))
        .child(
            h_flex().justify_between().child(titulo("Brilho", e)).child(
                div()
                    .font_family(e.mono.clone())
                    .text_size(px(m.secao))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.texto_modo)
                    .child(porcento),
            ),
        )
        .child(
            div().capture_key_down(setas).child(
                Slider::new(&painel.brilho)
                    .disabled(!painel.conectado())
                    .bg(p.cor)
                    .text_color(p.texto)
                    .accessibility_label("Brilho"),
            ),
        )
        .child(
            h_flex()
                .justify_between()
                .child(escala("0%"))
                .child(escala("50%"))
                .child(escala("100%")),
        )
}

pub(super) fn painel(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let usa_cor = painel.efeito().is_some_and(Efeito::usa_cor);
    painel_liso(e)
        .gap(px(e.medidas.vao))
        .child(titulo("Luz do teclado", e))
        .child(efeitos(painel, e, cx))
        .child(teclado::painel(painel, e, cx))
        .when(usa_cor, |el| el.child(cores::cores(painel, e, cx)))
        .child(divisor(e))
        .child(ciclo::velocidade(painel, e, cx))
        .child(divisor(e))
        .child(brilho(painel, e, cx))
}
