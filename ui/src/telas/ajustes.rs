use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, div, px,
};

use super::{botao, cartao, pilula, titulo};
use crate::app::Painel;
use crate::perfil::{self, Gravacao, MAX_NOME, MAX_PERFIS};
use crate::status::Curva;
use crate::theme::{self, Destaque};

pub(super) fn curva(painel: &Painel, cx: &Context<Painel>) -> Option<Div> {
    let atual = painel.status.curva?;
    let destaque = painel.destaque();
    let habilitada = painel.conectado();
    let prontas = Curva::PRONTAS.into_iter().map(|curva| {
        pilula(
            format!("curva-{}", curva.rotulo()),
            curva.rotulo(),
            atual == curva,
            habilitada,
            destaque,
        )
        .when(habilitada, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.escolher_curva(curva, cx)))
        })
    });
    let livre = (atual == Curva::Livre)
        .then(|| pilula("curva-livre", Curva::Livre.rotulo(), true, false, destaque));
    Some(
        cartao()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .child(titulo("CURVA DA VENTOINHA"))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(prontas)
                    .children(livre),
            ),
    )
}

fn perfil_com_apagar(painel: &Painel, nome: &str, destaque: Destaque, cx: &Context<Painel>) -> Div {
    let habilitado = painel.conectado();
    let atual = painel.status.perfil.as_deref() == Some(nome);
    let confirmando = painel.apagando_agora(nome);
    let usar = nome.to_owned();
    let apagar = nome.to_owned();
    let rotulo = if confirmando { "Apagar?" } else { "×" };
    h_flex()
        .gap(px(3.))
        .child(
            pilula(
                format!("perfil-{nome}"),
                nome.to_owned(),
                atual,
                habilitado,
                destaque,
            )
            .when(habilitado, |el| {
                el.on_click(cx.listener(move |painel, _, _, cx| painel.usar_perfil(&usar, cx)))
            }),
        )
        .child(
            botao(format!("apagar-perfil-{nome}"), habilitado, destaque)
                .h(px(28.))
                .rounded(px(6.))
                .aria_label(format!("Apagar perfil {nome}"))
                .when(confirmando, |el| {
                    el.px(px(8.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .border_color(theme::critico())
                        .bg(theme::critico_fundo())
                        .text_color(theme::critico())
                })
                .when(!confirmando, |el| el.w(px(28.)).text_size(px(14.)))
                .child(rotulo)
                .when(habilitado, |el| {
                    el.on_click(
                        cx.listener(move |painel, _, _, cx| painel.apagar_perfil(&apagar, cx)),
                    )
                }),
        )
}

fn dica(gravacao: Gravacao, nome_vazio: bool) -> Option<String> {
    match gravacao {
        Gravacao::NomeInvalido if !nome_vazio => {
            Some(format!("Use a-z, 0-9, - e _ (até {MAX_NOME})"))
        }
        Gravacao::Cheio => Some(format!("Limite de {MAX_PERFIS} perfis: apague um antes")),
        Gravacao::Nova | Gravacao::Substitui | Gravacao::NomeInvalido => None,
    }
}

fn salvar(
    painel: &Painel,
    existentes: &[String],
    mono: &SharedString,
    cx: &Context<Painel>,
) -> Div {
    let destaque = painel.destaque();
    let nome = painel.nome_do_perfil(cx);
    let gravacao = perfil::gravacao(&nome, existentes);
    let pode_gravar = matches!(gravacao, Gravacao::Nova | Gravacao::Substitui);
    let habilitado = painel.conectado() && pode_gravar;
    let rotulo = if gravacao == Gravacao::Substitui {
        "Substituir"
    } else {
        "Salvar perfil"
    };
    let botao_salvar = botao("salvar-perfil", habilitado, destaque)
        .h(px(28.))
        .px(px(12.))
        .flex_shrink_0()
        .rounded(px(6.))
        .text_size(px(12.))
        .when(habilitado, |el| {
            el.border_color(destaque.cor)
                .bg(destaque.cor)
                .text_color(destaque.sobre)
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(|painel, _, _, cx| painel.salvar_perfil(cx)))
        })
        .child(rotulo);
    let aviso = dica(gravacao, nome.is_empty()).map(|texto| {
        div()
            .text_size(px(11.))
            .text_color(theme::aviso())
            .child(texto)
    });
    v_flex()
        .gap(px(6.))
        .child(
            h_flex()
                .gap(px(6.))
                .child(
                    Input::new(&painel.nome)
                        .disabled(!painel.conectado())
                        .font_family(mono.clone())
                        .flex_1()
                        .min_w_0(),
                )
                .child(botao_salvar),
        )
        .children(aviso)
}

pub(super) fn perfis(painel: &Painel, mono: &SharedString, cx: &Context<Painel>) -> Option<Div> {
    let existentes = painel.status.perfis.as_deref()?;
    let destaque = painel.destaque();
    let lista = if existentes.is_empty() {
        div()
            .text_size(px(11.))
            .text_color(theme::texto_apagado())
            .child("Nenhum perfil salvo")
    } else {
        div().child(
            h_flex().flex_wrap().gap(px(6.)).children(
                existentes
                    .iter()
                    .map(|nome| perfil_com_apagar(painel, nome, destaque, cx)),
            ),
        )
    };
    Some(
        cartao()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .child(titulo("PERFIS"))
            .child(lista)
            .child(salvar(painel, existentes, mono, cx)),
    )
}
