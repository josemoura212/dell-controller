use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, Rgba, StatefulInteractiveElement as _,
    Styled as _, div, linear_color_stop, linear_gradient, px, svg,
};

use super::disposicao::{Disposicao, Estilo};
use super::{bolinha, botao, halo};
use crate::animacao;
use crate::app::{Conexao, Painel};
use crate::recursos::{ALIEN_CABECA, ALIEN_OLHOS};
use crate::servico::Falha;
use crate::status::{Curva, Modo, Tom};
use crate::theme;

const COMANDO_DO_SERVICO: &str = "systemctl start dell-controller";
const LADO_DO_ALIEN: f32 = 24.;

pub(super) fn texto_do_topo(
    modo: Option<Modo>,
    curva: Option<Curva>,
    limite_w: Option<u16>,
) -> Option<String> {
    let teto = limite_w.map(|watts| format!("{watts} W"));
    match (modo?, curva, teto) {
        (Modo::Auto, Some(curva), teto) => {
            let base = format!("Curva {}", curva.rotulo().to_lowercase());
            Some(teto.map_or_else(|| base.clone(), |teto| format!("{base} · teto {teto}")))
        }
        (_, _, Some(teto)) => Some(format!("Teto {teto}")),
        _ => None,
    }
}

pub(super) fn texto_da_falha(falha: &Falha) -> (String, Option<&'static str>) {
    match falha {
        Falha::Desligado => (
            "Serviço dell-controller parado. Para iniciar, rode:".to_owned(),
            Some(COMANDO_DO_SERVICO),
        ),
        outra => (outra.mensagem(), None),
    }
}

pub(super) fn borda(e: &Estilo) -> Div {
    div().h(px(3.)).w_full().flex_shrink_0().bg(linear_gradient(
        90.,
        linear_color_stop(e.paleta.cor, 0.),
        linear_color_stop(e.paleta.escuro, 1.),
    ))
}

fn alien(e: &Estilo) -> Div {
    let p = &e.paleta;
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .size(px(38.))
        .rounded(px(10.))
        .border_1()
        .border_color(p.cor)
        .bg(p.poco)
        .shadow(vec![halo(p.cor, 0.34, 12.)])
        .child(
            div()
                .relative()
                .size(px(LADO_DO_ALIEN))
                .child(
                    svg()
                        .path(ALIEN_CABECA)
                        .absolute()
                        .size_full()
                        .text_color(Rgba {
                            r: 1.,
                            g: 1.,
                            b: 1.,
                            a: 1.,
                        }),
                )
                .child(
                    svg()
                        .path(ALIEN_OLHOS)
                        .absolute()
                        .size_full()
                        .text_color(p.cor),
                ),
        )
}

fn selo(rotulo: &'static str, cores: [Rgba; 4], opacidade: Option<f32>, e: &Estilo) -> Div {
    let [ponto, texto, fundo, borda] = cores;
    h_flex()
        .h(px(26.))
        .px(px(10.))
        .gap(px(7.))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(borda)
        .bg(fundo)
        .text_size(px(e.medidas.meta))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(texto)
        .child(bolinha(ponto, 8.).when_some(opacidade, gpui_kit::Styled::opacity))
        .child(rotulo)
}

fn selo_do_servico(painel: &Painel, e: &Estilo) -> Div {
    let p = &e.paleta;
    match painel.conexao {
        Conexao::Carregando => selo(
            "Carregando",
            [p.apagado, p.secundario, p.controle, p.borda_forte],
            Some(e.pulso),
            e,
        ),
        Conexao::Ativa => selo(
            "Serviço ativo",
            [
                theme::ok(),
                theme::ok(),
                theme::ok_fundo(),
                theme::ok_borda(),
            ],
            None,
            e,
        ),
        Conexao::Fora(_) => selo(
            "Serviço parado",
            [
                theme::critico(),
                theme::critico_texto(),
                theme::erro_fundo(),
                theme::erro_borda(),
            ],
            None,
            e,
        ),
    }
}

fn selo_do_corte(painel: &Painel, e: &Estilo) -> Option<Div> {
    (painel.status.corte == Some(true)).then(|| {
        let pulso = animacao::pulso(painel.decorrido(), animacao::CICLO_DO_CORTE_MS);
        selo(
            "Corte de proteção",
            [
                theme::critico(),
                theme::critico_texto(),
                theme::erro_fundo(),
                theme::critico(),
            ],
            Some(pulso),
            e,
        )
    })
}

fn marca(painel: &Painel, e: &Estilo) -> Div {
    let p = &e.paleta;
    let modelo = div()
        .flex_shrink_0()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.borda_forte)
        .bg(p.poco)
        .text_size(px(e.medidas.meta))
        .font_family(e.mono.clone())
        .text_color(p.secundario)
        .child("G15 5530");
    let estreita = e.disposicao == Disposicao::Uma;
    h_flex()
        .when(!estreita, |el| el.flex_1().min_w_0())
        .when(estreita, gpui_kit::Styled::flex_shrink_0)
        .gap(px(12.))
        .child(alien(e))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(e.medidas.titulo_cartao))
                .font_weight(FontWeight::BOLD)
                .child("Dell Controller"),
        )
        .children((!estreita).then_some(modelo))
        .child(selo_do_servico(painel, e))
        .children(selo_do_corte(painel, e))
}

fn seletor_de_modos(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let (p, m) = (&e.paleta, &e.medidas);
    h_flex()
        .flex_shrink_0()
        .gap(px(4.))
        .p(px(5.))
        .rounded(px(14.))
        .border_1()
        .border_color(p.borda_forte)
        .bg(p.poco)
        .children(Modo::TODOS.into_iter().map(|modo| {
            let ativo = painel.status.modo == Some(modo);
            botao(modo.palavra(), painel.conectado(), e)
                .h(px(m.modo_h))
                .px(px(m.modo_h * 0.5))
                .rounded(px(9.))
                .text_size(px(m.modo_fs))
                .aria_label(format!("Modo {}", modo.rotulo()))
                .border_color(p.poco)
                .bg(p.poco)
                .when(ativo, |el| {
                    el.border_color(p.cor)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(p.cor, 0.),
                            linear_color_stop(p.escuro, 1.),
                        ))
                        .text_color(p.sobre)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(bolinha(if ativo { p.sobre } else { p.apagado }, 8.))
                .child(modo.rotulo())
                .on_click(cx.listener(move |painel, _, _, cx| painel.escolher_modo(modo, cx)))
        }))
}

pub(super) fn cabecalho(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let texto = texto_do_topo(
        painel.status.modo,
        painel.status.curva,
        painel.status.limite_w,
    );
    h_flex()
        .flex_shrink_0()
        .gap(px(14.))
        .px(px(e.medidas.margem_x))
        .py(px(8.))
        .border_b_1()
        .border_color(p.borda)
        .bg(linear_gradient(
            180.,
            linear_color_stop(p.topo, 0.),
            linear_color_stop(p.fundo, 1.),
        ))
        .child(marca(painel, e))
        .child(seletor_de_modos(painel, e, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_end()
                .truncate()
                .text_size(px(e.medidas.modo_fs))
                .font_weight(FontWeight::SEMIBOLD)
                .child(texto.unwrap_or_default()),
        )
}

pub(super) fn desligado(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Option<Div> {
    let Conexao::Fora(falha) = &painel.conexao else {
        return None;
    };
    let (texto, comando) = texto_da_falha(falha);
    let reconectar = botao("reconectar", true, e)
        .h(px(32.))
        .px(px(14.))
        .rounded(px(9.))
        .text_size(px(e.medidas.pilula_fs))
        .child("Reconectar")
        .on_click(cx.listener(|painel, _, _, _| painel.reconectar()));
    Some(
        h_flex()
            .flex_shrink_0()
            .px(px(e.medidas.margem_x))
            .py(px(8.))
            .gap(px(12.))
            .justify_between()
            .border_b_1()
            .border_color(theme::erro_borda())
            .bg(theme::erro_fundo())
            .text_color(theme::critico_texto())
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(10.))
                    .child(div().min_w_0().child(texto))
                    .children(comando.map(|comando| {
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(e.paleta.poco)
                            .font_family(e.mono.clone())
                            .text_color(e.paleta.texto)
                            .child(comando)
                    })),
            )
            .child(reconectar),
    )
}

fn texto_do_rodape(painel: &Painel, e: &Estilo) -> (String, Rgba) {
    if let Some(aviso) = painel.aviso() {
        return (aviso.to_owned(), theme::alerta_texto());
    }
    if matches!(painel.conexao, Conexao::Carregando) {
        return ("Lendo estado do serviço...".to_owned(), e.paleta.secundario);
    }
    match painel.status.alerta() {
        Some((alerta, Tom::Aviso)) => (alerta, theme::alerta_texto()),
        Some((alerta, Tom::Critico)) => (alerta, theme::critico_texto()),
        None => (
            "Tecla G alterna entre Auto e G-Mode".to_owned(),
            e.paleta.apagado,
        ),
    }
}

pub(super) fn rodape(painel: &Painel, e: &Estilo) -> Div {
    let (texto, cor) = texto_do_rodape(painel, e);
    h_flex()
        .h(px(28.))
        .flex_shrink_0()
        .px(px(e.medidas.margem_x))
        .gap_2()
        .justify_between()
        .border_t_1()
        .border_color(e.paleta.borda)
        .bg(e.paleta.poco)
        .text_size(px(e.medidas.meta))
        .child(div().min_w_0().truncate().text_color(cor).child(texto))
        .child(
            div()
                .font_family(e.mono.clone())
                .text_color(e.paleta.apagado)
                .child("dell-controller"),
        )
}

#[cfg(test)]
mod tests {
    use super::{COMANDO_DO_SERVICO, texto_da_falha, texto_do_topo};
    use crate::servico::Falha;
    use crate::status::{Curva, Modo};

    #[test]
    fn auto_mostra_a_curva_e_o_teto() {
        let texto = texto_do_topo(Some(Modo::Auto), Some(Curva::Padrao), Some(55));
        assert_eq!(texto.as_deref(), Some("Curva padrão · teto 55 W"));
        let livre = texto_do_topo(Some(Modo::Auto), Some(Curva::Livre), Some(55));
        assert_eq!(livre.as_deref(), Some("Curva livre · teto 55 W"));
        let silenciosa = texto_do_topo(Some(Modo::Auto), Some(Curva::Silenciosa), Some(40));
        assert_eq!(silenciosa.as_deref(), Some("Curva silenciosa · teto 40 W"));
    }

    #[test]
    fn auto_sem_teto_omite_o_valor() {
        let texto = texto_do_topo(Some(Modo::Auto), Some(Curva::Padrao), None);
        assert_eq!(texto.as_deref(), Some("Curva padrão"));
    }

    #[test]
    fn auto_sem_curva_mostra_so_o_teto() {
        let texto = texto_do_topo(Some(Modo::Auto), None, Some(55));
        assert_eq!(texto.as_deref(), Some("Teto 55 W"));
        assert_eq!(texto_do_topo(Some(Modo::Auto), None, None), None);
    }

    #[test]
    fn silencio_e_g_mode_nao_citam_a_curva() {
        for modo in [Modo::Silencio, Modo::Max] {
            let texto = texto_do_topo(Some(modo), Some(Curva::Livre), Some(55));
            assert_eq!(texto.as_deref(), Some("Teto 55 W"), "{modo:?}");
            assert_eq!(texto_do_topo(Some(modo), Some(Curva::Padrao), None), None);
        }
    }

    #[test]
    fn sem_modo_nao_mostra_nada() {
        assert_eq!(texto_do_topo(None, Some(Curva::Padrao), Some(55)), None);
    }

    #[test]
    fn servico_parado_manda_rodar_o_systemctl_certo() {
        let (texto, comando) = texto_da_falha(&Falha::Desligado);
        assert!(texto.contains("parado"));
        assert_eq!(comando, Some("systemctl start dell-controller"));
        assert_eq!(COMANDO_DO_SERVICO, "systemctl start dell-controller");
    }

    #[test]
    fn outras_falhas_mostram_a_mensagem_sem_comando() {
        let (texto, comando) = texto_da_falha(&Falha::SemResposta);
        assert_eq!(texto, Falha::SemResposta.mensagem());
        assert_eq!(comando, None);
    }
}
