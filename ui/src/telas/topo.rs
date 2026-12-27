use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, Rgba, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, svg,
};

use super::{bolinha, botao, ou_traco, titulo};
use crate::app::{Conexao, Painel};
use crate::recursos::{ALIEN_CABECA, ALIEN_OLHOS};
use crate::status::{Modo, Tom};
use crate::theme;

const PADDING: f32 = 16.;

fn alien(cor_dos_olhos: Rgba) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .size(px(20.))
        .child(
            svg()
                .path(ALIEN_CABECA)
                .absolute()
                .size_full()
                .text_color(theme::texto()),
        )
        .child(
            svg()
                .path(ALIEN_OLHOS)
                .absolute()
                .size_full()
                .text_color(cor_dos_olhos),
        )
}

pub(super) fn cabecalho(painel: &Painel, estreito: bool, mono: &SharedString) -> Div {
    let (rotulo, cor) = match painel.conexao {
        Conexao::Carregando => ("Conectando", theme::texto_apagado()),
        Conexao::Ativa if estreito => ("Ativo", theme::ok()),
        Conexao::Ativa => ("Serviço ativo", theme::ok()),
        Conexao::Fora(_) => ("Serviço desligado", theme::critico()),
    };
    let modelo = div()
        .pl(px(10.))
        .border_l_1()
        .border_color(theme::borda())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .font_family(mono.clone())
        .text_color(theme::texto_apagado())
        .child("G15 5530");
    h_flex()
        .h(px(44.))
        .flex_shrink_0()
        .px(px(PADDING))
        .gap(px(10.))
        .border_b_1()
        .border_color(theme::borda())
        .bg(theme::superficie())
        .child(alien(painel.destaque().cor))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .child("DELL CONTROLLER"),
        )
        .when(!estreito, |el| el.child(modelo))
        .child(div().flex_1())
        .child(
            h_flex()
                .gap(px(7.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::texto_secundario())
                .child(bolinha(cor, 8.))
                .child(rotulo),
        )
}

pub(super) fn desligado(painel: &Painel, cx: &Context<Painel>) -> Option<Div> {
    let Conexao::Fora(falha) = &painel.conexao else {
        return None;
    };
    let reconectar = botao("reconectar", true, painel.destaque())
        .h(px(28.))
        .px(px(11.))
        .rounded(px(6.))
        .text_size(px(12.))
        .child("Reconectar")
        .on_click(cx.listener(|painel, _, _, _| painel.reconectar()));
    Some(
        h_flex()
            .flex_shrink_0()
            .px(px(PADDING))
            .py(px(8.))
            .gap_3()
            .justify_between()
            .bg(theme::critico_fundo())
            .text_color(theme::critico())
            .child(div().min_w_0().child(falha.mensagem()))
            .child(reconectar),
    )
}

fn linha_de_resumo(painel: &Painel, mono: &SharedString) -> Div {
    let linha = h_flex()
        .gap(px(4.))
        .flex_shrink_0()
        .text_size(px(12.))
        .text_color(theme::texto_secundario());
    match painel.status.modo {
        Some(Modo::Silencio) => linha.child("Baixo ruído"),
        Some(Modo::Auto) => linha.child("Curva ativa · teto").child(
            div()
                .font_family(mono.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::texto())
                .child(format!("{} W", ou_traco(painel.status.limite_w))),
        ),
        Some(Modo::Max) => linha.child("Ventoinhas no máximo"),
        None => linha.child("--"),
    }
}

fn grupo_de_modos(painel: &Painel, estreito: bool, cx: &Context<Painel>) -> Div {
    let destaque = painel.destaque();
    h_flex()
        .gap(px(6.))
        .children(Modo::TODOS.into_iter().map(|modo| {
            let ativo = painel.status.modo == Some(modo);
            botao(modo.palavra(), painel.conectado(), destaque)
                .h(px(32.))
                .px(px(14.))
                .rounded(px(8.))
                .text_size(px(13.))
                .when(ativo, |el| {
                    el.border_color(destaque.cor)
                        .bg(destaque.fundo)
                        .text_color(destaque.texto)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(bolinha(destaque.cor, 7.))
                })
                .child(modo.rotulo())
                .when(estreito, gpui_kit::Styled::flex_1)
                .on_click(cx.listener(move |painel, _, _, cx| painel.escolher_modo(modo, cx)))
        }))
}

pub(super) fn modos(
    painel: &Painel,
    estreito: bool,
    mono: &SharedString,
    cx: &Context<Painel>,
) -> Div {
    let resumo = linha_de_resumo(painel, mono);
    let botoes = grupo_de_modos(painel, estreito, cx);
    if estreito {
        return v_flex()
            .flex_shrink_0()
            .p(px(12.))
            .gap_2()
            .border_b_1()
            .border_color(theme::borda())
            .bg(theme::fundo())
            .child(botoes)
            .child(resumo);
    }
    h_flex()
        .h(px(56.))
        .flex_shrink_0()
        .px(px(PADDING))
        .gap(px(PADDING))
        .justify_between()
        .border_b_1()
        .border_color(theme::borda())
        .bg(theme::fundo())
        .child(h_flex().gap(px(12.)).child(titulo("MODO")).child(botoes))
        .child(resumo)
}

fn texto_do_rodape(painel: &Painel) -> (String, Rgba) {
    if let Some(aviso) = painel.aviso() {
        return (aviso.to_owned(), theme::aviso());
    }
    if matches!(painel.conexao, Conexao::Carregando) {
        return (
            "Lendo estado do serviço...".to_owned(),
            theme::texto_secundario(),
        );
    }
    match painel.status.alerta() {
        Some((alerta, Tom::Aviso)) => (alerta, theme::aviso()),
        Some((alerta, Tom::Critico)) => (alerta, theme::critico()),
        None => (
            "Tecla G alterna Auto e G-Mode".to_owned(),
            theme::texto_apagado(),
        ),
    }
}

pub(super) fn rodape(painel: &Painel, mono: &SharedString) -> Div {
    let (texto, cor) = texto_do_rodape(painel);
    h_flex()
        .h(px(28.))
        .flex_shrink_0()
        .px(px(PADDING))
        .gap_2()
        .justify_between()
        .border_t_1()
        .border_color(theme::borda())
        .bg(theme::superficie())
        .text_size(px(11.))
        .child(div().min_w_0().truncate().text_color(cor).child(texto))
        .child(
            div()
                .font_family(mono.clone())
                .text_color(theme::texto_apagado())
                .child("dell-controller"),
        )
}
