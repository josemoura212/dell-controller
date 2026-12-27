use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px};

use super::arco::arco;
use super::disposicao::Estilo;
use super::heroi;
use crate::app::Painel;
use crate::status::Faixa;
use crate::theme;

const PLACA_LIMITADA_W: u16 = 30;

struct Leitura {
    id: &'static str,
    nome: &'static str,
    sigla: &'static str,
    graus: Option<u16>,
    rpm: Option<u32>,
    mhz: Option<u32>,
    rotulo_watts: &'static str,
    watts: Option<u32>,
    limitada: Option<String>,
    em_corte: bool,
}

pub(super) fn marcado_em_corte(corte: Option<bool>, graus: Option<u16>) -> bool {
    corte == Some(true) && graus.is_some_and(|g| Faixa::de(g) == Faixa::Critica)
}

fn selo(texto: String, cor: gpui_kit::Rgba, tamanho: f32) -> Div {
    div()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(5.))
        .border_1()
        .border_color(cor)
        .text_size(px(tamanho))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cor)
        .child(texto)
}

fn cabecalho(leitura: &Leitura, e: &Estilo) -> Div {
    let p = &e.paleta;
    h_flex()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(e.medidas.titulo_cartao))
                .font_weight(FontWeight::BOLD)
                .child(leitura.nome),
        )
        .child(
            div()
                .text_size(px(e.medidas.meta))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.texto_modo)
                .child(leitura.sigla),
        )
        .children(
            leitura
                .limitada
                .clone()
                .map(|texto| selo(texto, theme::alerta_texto(), e.medidas.meta)),
        )
}

fn medida(
    rotulo: &'static str,
    valor: Option<u32>,
    unidade: &'static str,
    primeira: bool,
    e: &Estilo,
) -> Div {
    let (p, m) = (&e.paleta, &e.medidas);
    let bloco = div()
        .w(px(m.valor * 2.2))
        .h(px(m.valor * 0.9))
        .rounded(px(6.))
        .bg(p.trilha)
        .opacity(e.pulso);
    let sem_dado = div()
        .text_size(px(m.meta))
        .text_color(p.apagado)
        .child("Sem dado");
    let com_dado = |numero: u32| {
        h_flex()
            .items_end()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(m.valor))
                    .line_height(px(m.valor * 1.2))
                    .font_weight(FontWeight::BOLD)
                    .child(numero.to_string()),
            )
            .child(
                div()
                    .pb(px(m.valor * 0.12))
                    .text_size(px(m.meta))
                    .line_height(px(m.meta * 1.2))
                    .text_color(p.secundario)
                    .child(unidade),
            )
    };
    let conteudo = if e.carregando {
        bloco
    } else {
        valor.map_or(sem_dado, com_dado)
    };
    v_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(2.))
        .when(!primeira, |el| el.border_l_1().border_color(p.borda_forte))
        .child(
            div()
                .text_size(px(m.meta))
                .text_color(p.secundario)
                .child(rotulo),
        )
        .child(conteudo)
}

fn cartao(leitura: &Leitura, conectado: bool, e: &Estilo) -> Div {
    let p = &e.paleta;
    heroi(e)
        .when(leitura.em_corte, |el| el.border_color(theme::critico()))
        .gap(px(e.medidas.vao))
        .justify_between()
        .child(cabecalho(leitura, e))
        .child(h_flex().justify_center().child(arco(
            leitura.id,
            leitura.nome,
            leitura.graus,
            conectado,
            e,
        )))
        .child(
            h_flex()
                .pt(px(e.medidas.vao))
                .border_t_1()
                .border_color(p.borda)
                .child(medida("Ventoinha", leitura.rpm, "rpm", true, e))
                .child(medida("Frequência", leitura.mhz, "MHz", false, e))
                .child(medida(leitura.rotulo_watts, leitura.watts, "W", false, e)),
        )
}

pub(super) fn cartoes(painel: &Painel, e: &Estilo) -> (Div, Div) {
    let status = &painel.status;
    let conectado = painel.conectado();
    let processador = Leitura {
        id: "arco-cpu",
        nome: "Processador",
        sigla: "CPU",
        graus: status.cpu_c,
        rpm: status.cpu_rpm,
        mhz: status.cpu_mhz,
        rotulo_watts: "Limite",
        watts: status.limite_w.map(u32::from),
        limitada: None,
        em_corte: marcado_em_corte(status.corte, status.cpu_c),
    };
    let placa = Leitura {
        id: "arco-gpu",
        nome: "Placa de vídeo",
        sigla: "GPU",
        graus: status.gpu_c,
        rpm: status.gpu_rpm,
        mhz: status.gpu_mhz,
        rotulo_watts: "Potência",
        watts: status.gpu_w,
        limitada: status
            .gpu_limite_w
            .filter(|&w| w <= PLACA_LIMITADA_W)
            .map(|w| format!("Limitada a {w} W")),
        em_corte: marcado_em_corte(status.corte, status.gpu_c),
    };
    (
        cartao(&processador, conectado, e),
        cartao(&placa, conectado, e),
    )
}

#[cfg(test)]
mod tests {
    use super::marcado_em_corte;

    #[test]
    fn so_o_cartao_em_93_ou_mais_fica_critico_no_corte() {
        assert!(marcado_em_corte(Some(true), Some(93)));
        assert!(marcado_em_corte(Some(true), Some(95)));
        assert!(!marcado_em_corte(Some(true), Some(92)));
        assert!(!marcado_em_corte(Some(true), None));
    }

    #[test]
    fn sem_corte_o_cartao_nao_fica_critico() {
        assert!(!marcado_em_corte(Some(false), Some(99)));
        assert!(!marcado_em_corte(None, Some(99)));
    }
}
