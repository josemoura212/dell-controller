use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, ParentElement as _, Rgba, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, px, relative,
};

use super::disposicao::Estilo;
use super::grafico::{grafico, pontos_da_curva};
use super::{divisor, painel_liso, pilula, titulo};
use crate::app::Painel;
use crate::status::{Curva, Modo};

const REFORCO_MAXIMO: u8 = u8::MAX;
const REFORCO_DO_MEIO: u8 = 128;

pub(super) fn ventoinhas(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    painel_liso(e)
        .gap(px(e.medidas.vao))
        .child(reforco(painel.status.boost, e))
        .children(curva(painel, e, cx))
}

fn porcento(valor: u8) -> u16 {
    u16::from(valor)
        .saturating_mul(100)
        .saturating_add(127)
        .checked_div(u16::from(REFORCO_MAXIMO))
        .unwrap_or_default()
}

fn leitura_do_reforco(valor: Option<u8>) -> (String, String) {
    valor.map_or_else(
        || ("--".to_owned(), String::new()),
        |b| {
            (
                format!("{}%", porcento(b)),
                format!("· {b} de {REFORCO_MAXIMO}"),
            )
        },
    )
}

fn reforco(valor: Option<u8>, e: &Estilo) -> Stateful<Div> {
    let (p, m) = (&e.paleta, &e.medidas);
    let (texto, bruto) = leitura_do_reforco(valor);
    let fracao = valor.map_or(0., |b| f32::from(b) / f32::from(REFORCO_MAXIMO));
    let descricao = if bruto.is_empty() {
        "Reforço das ventoinhas: sem leitura".to_owned()
    } else {
        format!("Reforço das ventoinhas: {texto} {bruto}")
    };
    let escala = |rotulo: String| div().text_size(px(11.)).text_color(p.apagado).child(rotulo);
    div()
        .id("reforco-das-ventoinhas")
        .aria_label(descricao)
        .child(
            v_flex()
                .gap(px(8.))
                .child(
                    h_flex()
                        .justify_between()
                        .child(titulo("Reforço das ventoinhas", e))
                        .child(
                            h_flex()
                                .gap(px(6.))
                                .text_size(px(m.meta))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.texto_modo)
                                        .child(texto),
                                )
                                .child(div().text_color(p.secundario).child(bruto)),
                        ),
                )
                .child(
                    div()
                        .h(px(m.barra))
                        .w_full()
                        .rounded_full()
                        .bg(p.trilha)
                        .child(div().h_full().w(relative(fracao)).rounded_full().bg(p.cor)),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .child(escala("0".to_owned()))
                        .child(escala(REFORCO_DO_MEIO.to_string()))
                        .child(escala(REFORCO_MAXIMO.to_string())),
                ),
        )
}

fn cadeado(cor: Rgba) -> Div {
    v_flex()
        .items_center()
        .flex_shrink_0()
        .child(
            div()
                .w(px(6.))
                .h(px(4.))
                .rounded_t(px(3.))
                .border_t_1()
                .border_l_1()
                .border_r_1()
                .border_color(cor),
        )
        .child(div().w(px(10.)).h(px(7.)).rounded(px(2.)).bg(cor))
}

fn livre(e: &Estilo) -> Div {
    let p = &e.paleta;
    h_flex()
        .h(px(e.medidas.pilula_h))
        .px(px(12.))
        .gap(px(7.))
        .rounded(px(9.))
        .border_1()
        .border_dashed()
        .border_color(p.cor)
        .bg(p.controle)
        .text_size(px(e.medidas.pilula_fs))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.texto_modo)
        .child(cadeado(p.texto_modo))
        .child("Livre · só leitura")
}

fn dica_do_modo(modo: Option<Modo>) -> Option<&'static str> {
    modo.filter(|&m| m != Modo::Auto)
        .map(|_| "Vale no modo Auto")
}

fn curva(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Option<Div> {
    let atual = painel.status.curva?;
    let habilitada = painel.conectado();
    let status = &painel.status;
    let prontas = Curva::PRONTAS.into_iter().map(|curva| {
        pilula(
            format!("curva-{}", curva.rotulo()),
            curva.rotulo(),
            atual == curva,
            habilitada,
            e,
        )
        .when(habilitada, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.escolher_curva(curva, cx)))
        })
    });
    let livre = (atual == Curva::Livre).then(|| livre(e));
    let pontos = pontos_da_curva(atual, status.pontos_livres.as_deref());
    let graus = status
        .cpu_c
        .max(status.gpu_c)
        .filter(|_| status.modo == Some(Modo::Auto));
    Some(
        v_flex()
            .flex_1()
            .gap(px(10.))
            .child(divisor(e))
            .child(
                h_flex()
                    .justify_between()
                    .child(titulo("Curva da ventoinha", e))
                    .children(dica_do_modo(status.modo).map(|texto| {
                        div()
                            .text_size(px(e.medidas.meta))
                            .text_color(e.paleta.apagado)
                            .child(texto)
                    })),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(prontas)
                    .children(livre),
            )
            .child(grafico(pontos, graus, atual.rotulo(), e)),
    )
}

#[cfg(test)]
mod tests {
    use super::{dica_do_modo, leitura_do_reforco, porcento};
    use crate::status::Modo;

    #[test]
    fn reforco_em_porcento() {
        assert_eq!(porcento(0), 0);
        assert_eq!(porcento(66), 26);
        assert_eq!(porcento(255), 100);
        assert_eq!(
            leitura_do_reforco(Some(66)),
            ("26%".to_owned(), "· 66 de 255".to_owned())
        );
        assert_eq!(leitura_do_reforco(None), ("--".to_owned(), String::new()));
    }

    #[test]
    fn dica_so_fora_do_auto() {
        assert_eq!(
            dica_do_modo(Some(Modo::Silencio)),
            Some("Vale no modo Auto")
        );
        assert_eq!(dica_do_modo(Some(Modo::Max)), Some("Vale no modo Auto"));
        assert_eq!(dica_do_modo(Some(Modo::Auto)), None);
        assert_eq!(dica_do_modo(None), None);
    }
}
