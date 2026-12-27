use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Div, FontWeight, ParentElement as _, Rgba, SharedString, Styled as _, div, px, relative,
};

use super::{cartao, ou_traco, titulo};
use crate::app::Painel;
use crate::status::Faixa;
use crate::theme::{self, Destaque};

const PISO_C: u16 = 30;
const TETO_C: u16 = 100;
const MARCA_QUENTE_C: u16 = 85;
const MARCA_CRITICA_C: u16 = 93;
const PLACA_LIMITADA_W: u16 = 30;

struct Leitura {
    nome: &'static str,
    graus: Option<u16>,
    detalhes: [String; 3],
    limitada: Option<String>,
}

fn posicao(graus: u16) -> f32 {
    let acima = graus.clamp(PISO_C, TETO_C).saturating_sub(PISO_C);
    f32::from(acima) / f32::from(TETO_C.saturating_sub(PISO_C))
}

fn barra(fracao: f32, cor: Rgba, marcas: &[(u16, Rgba)]) -> Div {
    div()
        .relative()
        .h(px(8.))
        .w_full()
        .rounded(px(4.))
        .bg(theme::elevado())
        .child(div().h_full().w(relative(fracao)).rounded(px(4.)).bg(cor))
        .children(marcas.iter().map(|&(graus, cor)| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(posicao(graus)))
                .w(px(2.))
                .bg(cor)
        }))
}

fn marca_da_escala(graus: u16, cor: Rgba, texto: &'static str) -> Div {
    div()
        .absolute()
        .top_0()
        .left(relative(posicao(graus)))
        .ml(px(-10.))
        .w(px(20.))
        .text_center()
        .text_color(cor)
        .child(texto)
}

fn escala(mono: &SharedString) -> Div {
    div()
        .relative()
        .h(px(14.))
        .w_full()
        .font_family(mono.clone())
        .text_size(px(10.))
        .text_color(theme::texto_apagado())
}

fn etiqueta(texto: String, cor: Rgba) -> Div {
    div()
        .px(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(cor)
        .text_color(cor)
        .text_size(px(11.))
        .child(texto)
}

fn separador() -> Div {
    div().text_color(theme::borda_forte()).child("·")
}

fn nome(texto: &'static str) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::texto_secundario())
        .child(texto)
}

fn peca(leitura: Leitura, mono: &SharedString, destaque: Destaque) -> Div {
    let faixa = leitura.graus.map_or(Faixa::Normal, Faixa::de);
    let (cor_texto, cor_barra, alarme) = match faixa {
        Faixa::Normal => (theme::texto(), destaque.cor, None),
        Faixa::Quente => (theme::aviso(), theme::aviso(), Some("QUENTE")),
        Faixa::Critica => (theme::critico(), theme::critico(), Some("CRÍTICO")),
    };
    let [frequencia, potencia, rotacao] = leitura.detalhes;
    cartao()
        .relative()
        .gap(px(9.))
        .px(px(14.))
        .py(px(13.))
        .when(faixa == Faixa::Quente, |el| el.bg(theme::aviso_fundo()))
        .when(faixa == Faixa::Critica, |el| {
            el.bg(theme::critico_fundo()).child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(3.))
                    .bg(theme::critico()),
            )
        })
        .child(
            h_flex()
                .gap_2()
                .child(nome(leitura.nome))
                .children(alarme.map(|t| etiqueta(t.to_owned(), cor_texto)))
                .children(leitura.limitada.map(|t| etiqueta(t, theme::aviso())))
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(cor_texto)
                        .child(format!("{} °C", ou_traco(leitura.graus))),
                ),
        )
        .child(
            v_flex()
                .gap(px(4.))
                .child(barra(
                    leitura.graus.map_or(0., posicao),
                    cor_barra,
                    &[
                        (MARCA_QUENTE_C, theme::aviso()),
                        (MARCA_CRITICA_C, theme::critico()),
                    ],
                ))
                .child(
                    escala(mono)
                        .child(marca_da_escala(MARCA_QUENTE_C, theme::aviso(), "85"))
                        .child(marca_da_escala(MARCA_CRITICA_C, theme::critico(), "93")),
                ),
        )
        .child(
            h_flex()
                .gap(px(6.))
                .font_family(mono.clone())
                .text_size(px(12.))
                .text_color(theme::texto_secundario())
                .child(frequencia)
                .child(separador())
                .child(potencia)
                .child(separador())
                .child(rotacao),
        )
}

fn boost(valor: Option<u8>, mono: &SharedString, destaque: Destaque) -> Div {
    let (porcento, bruto) = valor.map_or_else(
        || ("--".to_owned(), String::new()),
        |b| {
            let porcento = u16::from(b).saturating_mul(100).saturating_add(127) / 255;
            (format!("{porcento}%"), format!("({b} / 255)"))
        },
    );
    let fracao = valor.map_or(0., |b| f32::from(b) / 255.);
    cartao()
        .gap(px(9.))
        .px(px(14.))
        .py(px(13.))
        .child(
            h_flex().justify_between().child(nome("BOOST EC")).child(
                h_flex()
                    .gap(px(6.))
                    .font_family(mono.clone())
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(porcento),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::texto_apagado())
                            .child(bruto),
                    ),
            ),
        )
        .child(
            v_flex()
                .gap(px(4.))
                .child(barra(fracao, destaque.cor, &[]))
                .child(
                    escala(mono)
                        .child(div().absolute().top_0().left_0().child("0"))
                        .child(div().absolute().top_0().right_0().child("255")),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme::texto_secundario())
                .child("Reforço térmico do controlador"),
        )
}

pub(super) fn painel(painel: &Painel, mono: &SharedString) -> Div {
    let status = &painel.status;
    let destaque = painel.destaque();
    let processador = Leitura {
        nome: "CPU",
        graus: status.cpu_c,
        detalhes: [
            format!("{} MHz", ou_traco(status.cpu_mhz)),
            format!("{} W", ou_traco(status.limite_w)),
            format!("{} RPM", ou_traco(status.cpu_rpm)),
        ],
        limitada: None,
    };
    let placa = Leitura {
        nome: "GPU",
        graus: status.gpu_c,
        detalhes: [
            format!("{} MHz", ou_traco(status.gpu_mhz)),
            format!("{} W", ou_traco(status.gpu_w)),
            format!("{} RPM", ou_traco(status.gpu_rpm)),
        ],
        limitada: status
            .gpu_limite_w
            .filter(|&w| w <= PLACA_LIMITADA_W)
            .map(|w| format!("LIMITADA A {w} W")),
    };
    v_flex()
        .p(px(16.))
        .gap(px(12.))
        .child(titulo("TERMOMETRIA"))
        .child(peca(processador, mono, destaque))
        .child(peca(placa, mono, destaque))
        .child(boost(status.boost, mono, destaque))
}
