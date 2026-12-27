mod ajustes;
mod arco;
mod ciclo;
mod cores;
mod disposicao;
mod grafico;
mod luz;
mod perfis;
mod teclado;
mod termometria;
mod topo;
mod zonas;

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, BoxShadow, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Rgba, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, linear_color_stop, linear_gradient,
    point, px,
};

use self::disposicao::{Disposicao, Estilo};
use crate::animacao;
use crate::app::{Conexao, Painel};
use crate::theme::Paleta;

const LARGURA_COLUNA_ESQUERDA: f32 = 480.;
const LARGURA_COLUNA_DIREITA: f32 = 440.;

impl Render for Painel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disposicao = disposicao::de_largura(f32::from(window.viewport_size().width));
        let estilo = Estilo {
            paleta: self.paleta(),
            medidas: disposicao::medidas(disposicao),
            disposicao,
            mono: cx.theme().mono_font_family.clone(),
            pulso: animacao::pulso(self.decorrido(), animacao::CICLO_DO_PULSO_MS),
            carregando: matches!(self.conexao, Conexao::Carregando),
        };
        v_flex()
            .size_full()
            .bg(estilo.paleta.fundo)
            .text_color(estilo.paleta.texto)
            .text_size(px(13.))
            .child(topo::borda(&estilo))
            .child(topo::cabecalho(self, &estilo, cx))
            .children(topo::desligado(self, &estilo, cx))
            .child(corpo(self, &estilo, cx))
            .child(topo::rodape(self, &estilo))
    }
}

fn ocupa(cartao: Div) -> Div {
    cartao.flex_grow(1.).flex_shrink_0()
}

fn par(esquerda: Div, direita: Div, e: &Estilo) -> Div {
    h_flex()
        .items_stretch()
        .gap(px(e.medidas.vao))
        .flex_grow(1.)
        .flex_shrink_0()
        .child(esquerda.flex_1().min_w_0())
        .child(direita.flex_1().min_w_0())
}

fn fila(cartoes: Vec<Div>, e: &Estilo) -> Div {
    let mut cartoes = cartoes.into_iter();
    match (cartoes.next(), cartoes.next()) {
        (Some(esquerda), Some(direita)) => par(esquerda, direita, e),
        (Some(unico), None) => unico,
        _ => div(),
    }
}

fn coluna(id: &'static str) -> Stateful<Div> {
    div().id(id).h_full().min_w_0().overflow_y_scroll()
}

fn conteudo(coluna: Stateful<Div>, filhos: Vec<Div>, e: &Estilo) -> Stateful<Div> {
    coluna.child(
        v_flex()
            .h_full()
            .gap(px(e.medidas.vao))
            .children(filhos.into_iter().map(ocupa)),
    )
}

fn corpo(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> AnyElement {
    let m = e.medidas;
    let (processador, placa) = termometria::cartoes(painel, e);
    let ajustes: Vec<Div> = [
        Some(ajustes::ventoinhas(painel, e, cx)),
        perfis::perfis(painel, e, cx),
    ]
    .into_iter()
    .flatten()
    .collect();
    let luz = luz::painel(painel, e, cx);
    let moldura = h_flex()
        .flex_1()
        .min_h_0()
        .gap(px(m.vao))
        .px(px(m.margem_x))
        .py(px(m.margem_y));
    match e.disposicao {
        Disposicao::Uma => div()
            .id("corpo")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(m.margem_x))
            .py(px(m.margem_y))
            .child(
                v_flex()
                    .gap(px(m.vao))
                    .child(par(processador, placa, e))
                    .child(fila(ajustes, e))
                    .child(luz.flex_shrink_0()),
            )
            .into_any_element(),
        Disposicao::Duas => {
            let esquerda = conteudo(
                coluna("coluna-esquerda").flex_grow(1.12).flex_basis(px(0.)),
                vec![par(processador, placa, e), fila(ajustes, e)],
                e,
            );
            let direita = conteudo(
                coluna("coluna-direita").flex_grow(1.).flex_basis(px(0.)),
                vec![luz],
                e,
            );
            moldura.child(esquerda).child(direita).into_any_element()
        }
        Disposicao::Tres => {
            let esquerda = conteudo(
                coluna("coluna-esquerda")
                    .w(px(LARGURA_COLUNA_ESQUERDA))
                    .flex_shrink_0(),
                vec![processador, placa],
                e,
            );
            let centro = conteudo(coluna("coluna-centro").flex_1(), vec![luz], e);
            let direita = conteudo(
                coluna("coluna-direita")
                    .w(px(LARGURA_COLUNA_DIREITA))
                    .flex_shrink_0(),
                ajustes,
                e,
            );
            moldura
                .child(esquerda)
                .child(centro)
                .child(direita)
                .into_any_element()
        }
    }
}

pub(super) const fn suave(cor: Rgba, alfa: f32) -> Rgba {
    Rgba { a: alfa, ..cor }
}

pub(super) fn bolinha(cor: Rgba, lado: f32) -> Div {
    div().flex_shrink_0().size(px(lado)).rounded_full().bg(cor)
}

pub(super) fn quadradinho(cor: Rgba, lado: f32) -> Div {
    div().flex_shrink_0().size(px(lado)).rounded(px(2.)).bg(cor)
}

fn heroi(e: &Estilo) -> Div {
    let p = &e.paleta;
    v_flex()
        .relative()
        .rounded(px(14.))
        .border_1()
        .border_color(p.borda_forte)
        .bg(linear_gradient(
            180.,
            linear_color_stop(p.heroi_topo, 0.),
            linear_color_stop(p.heroi_base, 1.),
        ))
        .p(px(e.medidas.pad_cartao))
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(e.medidas.pad_cartao))
                .w(px(44.))
                .h(px(3.))
                .rounded_b(px(3.))
                .bg(p.cor),
        )
}

fn painel_liso(e: &Estilo) -> Div {
    v_flex()
        .rounded(px(14.))
        .border_1()
        .border_color(e.paleta.borda)
        .bg(e.paleta.painel)
        .p(px(e.medidas.pad_painel))
}

fn titulo(texto: impl Into<SharedString>, e: &Estilo) -> Div {
    div()
        .text_size(px(e.medidas.secao))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(e.paleta.texto)
        .child(texto.into())
}

fn divisor(e: &Estilo) -> Div {
    div().h(px(1.)).w_full().flex_shrink_0().bg(e.paleta.borda)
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

pub(super) fn halo(cor: Rgba, alfa: f32, desfoque: f32) -> BoxShadow {
    BoxShadow {
        color: Hsla::from(suave(cor, alfa)),
        offset: point(px(0.), px(0.)),
        blur_radius: px(desfoque),
        spread_radius: px(0.),
        inset: false,
    }
}

fn anel(paleta: &Paleta) -> Vec<BoxShadow> {
    vec![sombra(paleta.cor, 4.), sombra(paleta.fundo, 2.)]
}

// Enter e Espaço viram clique no próprio GPUI; aqui entram o foco visível e as setas.
fn botao(id: impl Into<ElementId>, habilitado: bool, e: &Estilo) -> Stateful<Div> {
    let paleta = e.paleta;
    h_flex()
        .justify_center()
        .gap(px(7.))
        .border_1()
        .border_color(paleta.borda_forte)
        .bg(paleta.controle)
        .text_color(paleta.secundario)
        .font_weight(FontWeight::MEDIUM)
        .id(id)
        .when(!habilitado, |el| el.opacity(0.44))
        .when(habilitado, |el| {
            el.tab_index(0)
                .cursor_pointer()
                .focus_visible(move |estilo| estilo.shadow(anel(&paleta)))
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

fn ativar(botao: Stateful<Div>, e: &Estilo) -> Stateful<Div> {
    let p = &e.paleta;
    botao
        .border_color(p.cor)
        .bg(suave(p.cor, 0.16))
        .text_color(p.texto_modo)
        .font_weight(FontWeight::SEMIBOLD)
}

fn pilula(
    id: impl Into<ElementId>,
    rotulo: impl Into<SharedString>,
    ativa: bool,
    habilitada: bool,
    e: &Estilo,
) -> Stateful<Div> {
    let rotulo: SharedString = rotulo.into();
    let bolinha_do_modo = bolinha(e.paleta.cor, 7.);
    botao(id, habilitada, e)
        .h(px(e.medidas.pilula_h))
        .px(px(12.))
        .rounded(px(9.))
        .text_size(px(e.medidas.pilula_fs))
        .when(ativa, |el| ativar(el, e).child(bolinha_do_modo))
        .child(rotulo)
}
