use gpui_kit::component::color_picker::ColorPicker;
use gpui_kit::component::input::Input;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use super::teclado::ZONAS;
use super::{botao, cartao, pilula, quadradinho, sombra, teclado, titulo};
use crate::app::Painel;
use crate::status::Efeito;
use crate::theme::{self, Destaque};
use crate::velocidade::{self, Velocidade};

const LARGURA_DE_QUATRO_AMOSTRAS: f32 = 117.;
const PASSO_DO_BRILHO: i8 = 5;
const PASSO_FINO_DO_BRILHO: i8 = 1;

fn efeitos(painel: &Painel, cx: &Context<Painel>) -> Div {
    let destaque = painel.destaque();
    h_flex()
        .flex_wrap()
        .gap(px(6.))
        .children(Efeito::TODOS.into_iter().map(|efeito| {
            let ativo = painel.efeito() == Some(efeito);
            pilula(
                efeito.rotulo(),
                efeito.rotulo(),
                ativo,
                painel.conectado(),
                destaque,
            )
            .on_click(cx.listener(move |painel, _, window, cx| {
                painel.escolher_efeito(efeito, window, cx);
            }))
        }))
}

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

fn pilula_salva(painel: &Painel, ms: u16, destaque: Destaque, cx: &Context<Painel>) -> Div {
    let liberada = painel.slider_de_velocidade_liberado();
    let rotulo = velocidade::em_segundos(ms);
    let esquecer = botao(("esquecer", u64::from(ms)), liberada, destaque)
        .size(px(28.))
        .rounded(px(6.))
        .text_size(px(14.))
        .aria_label(format!("Apagar velocidade {rotulo}"))
        .child("×")
        .when(liberada, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.esquecer_velocidade(ms, cx)))
        });
    let ativa = liberada && painel.velocidade_atual() == Some(ms);
    h_flex()
        .gap(px(3.))
        .child(
            pilula(("salva", u64::from(ms)), rotulo, ativa, liberada, destaque).when(
                liberada,
                |el| {
                    el.on_click(cx.listener(move |painel, _, window, cx| {
                        painel.escolher_velocidade_salva(ms, window, cx);
                    }))
                },
            ),
        )
        .child(esquecer)
}

fn botao_salvar(painel: &Painel, destaque: Destaque, cx: &Context<Painel>) -> impl IntoElement {
    let habilitado = painel.pode_salvar_velocidade();
    botao("salvar-velocidade", habilitado, destaque)
        .h(px(28.))
        .px(px(12.))
        .rounded(px(6.))
        .text_size(px(12.))
        .when(habilitado, |el| {
            el.border_color(destaque.cor)
                .bg(destaque.cor)
                .text_color(destaque.sobre)
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(|painel, _, _, cx| painel.salvar_velocidade(cx)))
        })
        .child("Salvar")
}

fn velocidades(painel: &Painel, mono: &SharedString, cx: &Context<Painel>) -> Div {
    let destaque = painel.destaque();
    let liberada = painel.velocidade_liberada();
    let atual = painel.velocidade_atual().filter(|_| liberada);
    let leitura = atual.map_or_else(|| "--".to_owned(), velocidade::em_segundos);
    let aviso = aviso_de_velocidade(painel).map(|texto| {
        div()
            .text_size(px(11.))
            .text_color(theme::texto_apagado())
            .child(texto)
    });
    let atalhos = h_flex()
        .flex_wrap()
        .gap(px(6.))
        .children(Velocidade::TODAS.into_iter().map(|velocidade| {
            let ativa = atual == Some(velocidade.ms());
            pilula(
                velocidade.palavra(),
                velocidade.rotulo(),
                ativa,
                liberada,
                destaque,
            )
            .when(liberada, |el| {
                el.on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_velocidade(velocidade, window, cx);
                }))
            })
        }))
        .children(
            painel
                .velocidades_salvas()
                .iter()
                .map(|&ms| pilula_salva(painel, ms, destaque, cx)),
        );
    cartao()
        .gap(px(8.))
        .px(px(12.))
        .py(px(10.))
        .child(
            h_flex()
                .justify_between()
                .gap(px(8.))
                .child(titulo("VELOCIDADE"))
                .child(
                    h_flex().gap(px(10.)).children(aviso).child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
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
                                .bg(destaque.cor)
                                .text_color(theme::texto())
                                .accessibility_label("Velocidade"),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .text_size(px(10.))
                                .text_color(theme::texto_apagado())
                                .child("Devagar")
                                .child("Rápido"),
                        ),
                )
                .child(botao_salvar(painel, destaque, cx)),
        )
        .child(atalhos)
}

fn amostras(painel: &Painel, estreito: bool, cx: &Context<Painel>) -> Div {
    let ativa = painel.cor_ativa();
    let destaque = painel.destaque();
    h_flex()
        .flex_wrap()
        .gap(px(7.))
        .when(estreito, |el| el.w(px(LARGURA_DE_QUATRO_AMOSTRAS)))
        .children(theme::AMOSTRAS.into_iter().map(|cor| {
            botao(("cor", u64::from(cor.0)), painel.conectado(), destaque)
                .size(px(24.))
                .rounded(px(4.))
                .border_color(theme::borda_forte())
                .bg(rgb(cor.0))
                .when(ativa == cor, |el| {
                    el.border_color(theme::fundo())
                        .shadow(vec![sombra(theme::texto(), 4.), sombra(theme::fundo(), 2.)])
                })
                .on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_cor(cor, window, cx);
                }))
        }))
}

fn cabecalho_da_cor(painel: &Painel, zonas: bool, cx: &Context<Painel>) -> Div {
    let zona = ZONAS.get(painel.zona).filter(|_| zonas);
    let nome = if zonas {
        format!("Zona {}", painel.zona.saturating_add(1))
    } else {
        "Todas as zonas".to_owned()
    };
    let todas = botao("aplicar-em-todas", painel.conectado(), painel.destaque())
        .h(px(26.))
        .px(px(10.))
        .rounded(px(6.))
        .border_color(theme::borda_forte())
        .text_color(theme::texto())
        .text_size(px(11.))
        .child("Aplicar em todas")
        .on_click(cx.listener(|painel, _, window, cx| painel.aplicar_em_todas(window, cx)));
    h_flex()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .gap(px(8.))
                .child(quadradinho(rgb(painel.cor_ativa().0), 10.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(nome),
                )
                .when_some(zona, |el, zona| {
                    el.child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::texto_apagado())
                            .child(zona.descricao),
                    )
                }),
        )
        .when(zonas, |el| el.child(todas))
}

fn cores(painel: &Painel, estreito: bool, mono: &SharedString, cx: &Context<Painel>) -> Div {
    let zonas = painel.efeito() == Some(Efeito::Zonas);
    cartao()
        .gap(px(9.))
        .px(px(12.))
        .py(px(10.))
        .child(cabecalho_da_cor(painel, zonas, cx))
        .child(
            h_flex()
                .flex_wrap()
                .justify_between()
                .gap(px(10.))
                .child(amostras(painel, estreito, cx))
                .child(
                    h_flex()
                        .gap(px(6.))
                        .flex_shrink_0()
                        .child(
                            Input::new(&painel.hex)
                                .disabled(!painel.conectado())
                                .font_family(mono.clone())
                                .w(px(96.)),
                        )
                        .when(painel.conectado(), |el| {
                            el.child(
                                ColorPicker::new(&painel.seletor).accessibility_label("Mais cores"),
                            )
                        }),
                ),
        )
}

fn brilho(painel: &Painel, mono: &SharedString, cx: &Context<Painel>) -> Div {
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
    cartao()
        .gap(px(8.))
        .px(px(12.))
        .py(px(10.))
        .child(
            h_flex().justify_between().child(titulo("BRILHO")).child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(porcento),
            ),
        )
        .child(
            div().capture_key_down(setas).child(
                Slider::new(&painel.brilho)
                    .disabled(!painel.conectado())
                    .bg(painel.destaque().cor)
                    .text_color(theme::texto())
                    .accessibility_label("Brilho"),
            ),
        )
}

pub(super) fn painel(
    painel: &Painel,
    estreito: bool,
    mono: &SharedString,
    cx: &Context<Painel>,
) -> Div {
    let efeito = painel.efeito();
    v_flex()
        .px(px(20.))
        .py(px(16.))
        .gap(px(10.))
        .child(titulo("LUZ DO TECLADO"))
        .child(efeitos(painel, cx))
        .child(velocidades(painel, mono, cx))
        .child(teclado::painel(painel, mono, cx))
        .when(efeito.is_some_and(Efeito::usa_cor), |el| {
            el.child(cores(painel, estreito, mono, cx))
        })
        .child(brilho(painel, mono, cx))
}
