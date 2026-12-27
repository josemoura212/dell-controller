use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    div, px,
};

use super::disposicao::Estilo;
use super::{ativar, botao, divisor, painel_liso, titulo};
use crate::app::Painel;
use crate::perfil::{self, Gravacao, MAX_NOME, MAX_PERFIS};
use crate::theme;

const ALTURA_MINIMA_DA_LINHA: f32 = 42.;
const ALTURA_MAXIMA_DA_LINHA: f32 = 64.;

fn contagem(total: usize) -> String {
    if total == 1 {
        "1 salvo".to_owned()
    } else {
        format!("{total} salvos")
    }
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

fn linha(painel: &Painel, nome: &str, e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let habilitado = painel.conectado();
    let atual = painel.status.perfil.as_deref() == Some(nome);
    let confirmando = painel.apagando_agora(nome);
    let usar = nome.to_owned();
    let apagar = nome.to_owned();
    let tag = div()
        .px(px(8.))
        .py(px(1.))
        .rounded_full()
        .bg(p.cor)
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(p.sobre)
        .child("Atual");
    let escolher = botao(format!("perfil-{nome}"), habilitado, e)
        .flex_1()
        .min_w_0()
        .min_h(px(ALTURA_MINIMA_DA_LINHA))
        .px(px(14.))
        .rounded(px(9.))
        .justify_start()
        .items_center()
        .text_size(px(e.medidas.pilula_fs))
        .aria_label(format!("Usar o perfil {nome}"))
        .when(atual, |el| ativar(el, e))
        .child(div().min_w_0().truncate().child(nome.to_owned()))
        .when(atual, |el| el.child(tag))
        .when(habilitado, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.usar_perfil(&usar, cx)))
        });
    let rotulo = if confirmando { "Confirmar" } else { "Apagar" };
    let descricao = if confirmando {
        format!("Confirmar apagar o perfil {nome}")
    } else {
        format!("Apagar o perfil {nome}")
    };
    let remover = botao(format!("apagar-perfil-{nome}"), habilitado, e)
        .min_h(px(ALTURA_MINIMA_DA_LINHA))
        .px(px(14.))
        .rounded(px(9.))
        .items_center()
        .text_size(px(e.medidas.pilula_fs))
        .aria_label(descricao)
        .when(confirmando, |el| {
            el.border_color(theme::critico())
                .bg(theme::erro_fundo())
                .text_color(theme::critico_texto())
                .font_weight(FontWeight::SEMIBOLD)
        })
        .child(rotulo)
        .when(habilitado, |el| {
            el.on_click(cx.listener(move |painel, _, _, cx| painel.apagar_perfil(&apagar, cx)))
        });
    h_flex()
        .items_stretch()
        .gap(px(6.))
        .flex_grow(1.)
        .max_h(px(ALTURA_MAXIMA_DA_LINHA))
        .child(escolher)
        .child(remover)
}

fn lista(painel: &Painel, existentes: &[String], e: &Estilo, cx: &Context<Painel>) -> Div {
    if existentes.is_empty() {
        return div()
            .text_size(px(e.medidas.meta))
            .text_color(e.paleta.apagado)
            .child("Nenhum perfil salvo");
    }
    v_flex()
        .flex_1()
        .gap(px(8.))
        .children(existentes.iter().map(|nome| linha(painel, nome, e, cx)))
}

fn salvar(painel: &Painel, existentes: &[String], e: &Estilo, cx: &Context<Painel>) -> Div {
    let p = &e.paleta;
    let nome = painel.nome_do_perfil(cx);
    let gravacao = perfil::gravacao(&nome, existentes);
    let pode_gravar = matches!(gravacao, Gravacao::Nova | Gravacao::Substitui);
    let habilitado = painel.conectado() && pode_gravar;
    let rotulo = if gravacao == Gravacao::Substitui {
        "Substituir"
    } else {
        "Salvar perfil"
    };
    let botao_salvar = botao("salvar-perfil", habilitado, e)
        .h(px(e.medidas.pilula_h))
        .px(px(14.))
        .flex_shrink_0()
        .rounded(px(9.))
        .text_size(px(e.medidas.pilula_fs))
        .when(habilitado, |el| {
            el.border_color(p.cor)
                .bg(p.cor)
                .text_color(p.sobre)
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(|painel, _, _, cx| painel.salvar_perfil(cx)))
        })
        .child(rotulo);
    let (texto, cor) = dica(gravacao, nome.is_empty()).map_or_else(
        || ("Use a-z, 0-9, - e _".to_owned(), p.apagado),
        |texto| (texto, theme::alerta_texto()),
    );
    v_flex()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(e.medidas.meta))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.secundario)
                .child("Nome do novo perfil"),
        )
        .child(
            h_flex()
                .gap(px(8.))
                .child(
                    Input::new(&painel.nome)
                        .disabled(!painel.conectado())
                        .font_family(e.mono.clone())
                        .flex_1()
                        .min_w_0(),
                )
                .child(botao_salvar),
        )
        .child(
            div()
                .text_size(px(e.medidas.meta - 1.))
                .text_color(cor)
                .child(texto),
        )
}

pub(super) fn perfis(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Option<Div> {
    let existentes = painel.status.perfis.as_deref()?;
    Some(
        painel_liso(e)
            .gap(px(e.medidas.vao))
            .child(
                h_flex().justify_between().child(titulo("Perfis", e)).child(
                    div()
                        .text_size(px(e.medidas.meta))
                        .text_color(e.paleta.secundario)
                        .child(contagem(existentes.len())),
                ),
            )
            .child(lista(painel, existentes, e, cx))
            .child(divisor(e))
            .child(salvar(painel, existentes, e, cx)),
    )
}

#[cfg(test)]
mod tests {
    use super::{contagem, dica};
    use crate::perfil::Gravacao;

    #[test]
    fn conta_os_perfis_no_singular_e_no_plural() {
        assert_eq!(contagem(0), "0 salvos");
        assert_eq!(contagem(1), "1 salvo");
        assert_eq!(contagem(3), "3 salvos");
    }

    #[test]
    fn dica_so_aparece_quando_ha_o_que_avisar() {
        assert!(dica(Gravacao::NomeInvalido, false).is_some());
        assert_eq!(dica(Gravacao::NomeInvalido, true), None);
        assert!(dica(Gravacao::Cheio, true).is_some());
        assert_eq!(dica(Gravacao::Nova, false), None);
        assert_eq!(dica(Gravacao::Substitui, false), None);
    }
}
