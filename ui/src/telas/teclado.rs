use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, Stateful, StatefulInteractiveElement as _,
    Styled as _, div, px, relative, rgb,
};

use super::disposicao::{Disposicao, Estilo};
use super::zonas::{Tecla, ZONAS, Zona};
use super::{botao, halo, quadradinho};
use crate::animacao;
use crate::app::Painel;
use crate::status::{Cor, Efeito, Luz};
use crate::velocidade::MEDIA_MS;

const ALTURA_DO_MAPA: f32 = 82.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Legenda {
    Nome,
    NomeEHex(Cor),
    Desligada,
    SemLeitura,
}

fn ciclo(passo: usize, arcoiris: bool) -> [Option<Cor>; 4] {
    [0, 1, 2, 3].map(|zona| Some(animacao::cor_do_ciclo(passo, zona, arcoiris)))
}

pub(super) fn previa(luz: Option<Luz>, passo: usize) -> [Option<Cor>; 4] {
    match luz {
        Some(Luz::Fixa(cor) | Luz::Respirar(cor)) => [Some(cor); 4],
        Some(Luz::Zonas(cores)) => cores.map(Some),
        Some(Luz::Espectro) => ciclo(passo, false),
        Some(Luz::Arcoiris) => ciclo(passo, true),
        Some(Luz::Apagada) | None => [None; 4],
    }
}

pub(super) fn legenda(luz: Option<Luz>, conectado: bool, zona: usize) -> Legenda {
    if !conectado {
        return Legenda::SemLeitura;
    }
    match luz {
        None => Legenda::SemLeitura,
        Some(Luz::Apagada) => Legenda::Desligada,
        Some(Luz::Espectro | Luz::Arcoiris) => Legenda::Nome,
        Some(atual) => atual
            .cores()
            .and_then(|cores| cores.get(zona).copied())
            .map_or(Legenda::Nome, Legenda::NomeEHex),
    }
}

fn caixa(tecla: Tecla, largura: f32) -> Div {
    let [esquerda, topo, comprimento, altura] = tecla;
    div()
        .absolute()
        .left(relative(f32::from(esquerda) / largura))
        .top(relative(f32::from(topo) / ALTURA_DO_MAPA))
        .w(relative(f32::from(comprimento) / largura))
        .h(relative(f32::from(altura) / ALTURA_DO_MAPA))
        .rounded(px(3.))
        .border_1()
}

struct Acesa {
    cor: Option<Cor>,
    brilho: f32,
    opacidade: f32,
}

fn tecla(base: Div, acesa: &Acesa, e: &Estilo) -> Div {
    base.border_color(e.paleta.borda)
        .when_some(acesa.cor, |el, cor| {
            el.border_color(rgb(cor.0))
                .shadow(vec![halo(rgb(cor.0), 0.24 * acesa.brilho, 8.)])
        })
}

fn mapa(zona: &Zona, acesa: &Acesa, e: &Estilo) -> Div {
    let p = &e.paleta;
    div()
        .relative()
        .w_full()
        .flex_1()
        .min_h(px(70.))
        .opacity(acesa.opacidade)
        .children(
            zona.teclas
                .iter()
                .map(|&t| tecla(caixa(t, zona.largura), acesa, e).bg(p.poco)),
        )
        .children(zona.marcadas.iter().map(|&(t, letra)| {
            tecla(caixa(t, zona.largura), acesa, e)
                .bg(p.poco)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(e.medidas.zona))
                .font_weight(FontWeight::BOLD)
                .text_color(p.texto)
                .child(letra)
        }))
}

fn rodape_da_zona(zona: &Zona, estado: Legenda, marcada: bool, e: &Estilo) -> Div {
    let (p, m) = (&e.paleta, &e.medidas);
    let nome = div()
        .truncate()
        .text_size(px(m.zona))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if marcada { p.texto_modo } else { p.texto })
        .child(zona.nome);
    let detalhe = match estado {
        Legenda::NomeEHex(cor) => Some(
            h_flex()
                .gap(px(6.))
                .text_size(px(m.hex))
                .font_family(e.mono.clone())
                .text_color(p.secundario)
                .child(quadradinho(rgb(cor.0), 10.))
                .child(format!("#{cor}")),
        ),
        Legenda::Desligada => Some(
            div()
                .text_size(px(m.hex))
                .text_color(p.apagado)
                .child("Desligada"),
        ),
        Legenda::SemLeitura => Some(
            div()
                .text_size(px(m.hex))
                .text_color(p.apagado)
                .child("Sem leitura"),
        ),
        Legenda::Nome => None,
    };
    v_flex()
        .gap(px(3.))
        .pt(px(6.))
        .border_t_1()
        .border_color(p.borda)
        .child(nome)
        .children(detalhe)
}

struct Estado {
    acesa: Acesa,
    legenda: Legenda,
    marcada: bool,
    clicavel: bool,
}

fn cartao_da_zona(zona: &Zona, estado: &Estado, e: &Estilo) -> Stateful<Div> {
    let p = &e.paleta;
    botao(zona.id, estado.clicavel, e)
        .opacity(1.)
        .flex_col()
        .items_stretch()
        .justify_start()
        .gap(px(6.))
        .p(px(8.))
        .rounded(px(10.))
        .bg(p.painel)
        .flex_grow(zona.peso)
        .flex_basis(px(0.))
        .min_w_0()
        .when(estado.marcada, |el| {
            el.border_2().border_color(p.cor).p(px(7.))
        })
        .child(mapa(zona, &estado.acesa, e))
        .child(rodape_da_zona(zona, estado.legenda, estado.marcada, e))
}

pub(super) fn painel(painel: &Painel, e: &Estilo, cx: &Context<Painel>) -> Div {
    let luz = painel.status.luz;
    let conectado = painel.conectado();
    let decorrido = painel.decorrido();
    let velocidade = painel.velocidade_atual().unwrap_or(MEDIA_MS);
    let cores = previa(
        luz.filter(|_| conectado),
        animacao::passo_do_ciclo(decorrido, velocidade),
    );
    let opacidade = if luz.map(Luz::efeito) == Some(Efeito::Respirar) && conectado {
        animacao::respirar(decorrido, velocidade)
    } else {
        1.
    };
    let brilho = f32::from(painel.brilho_atual()) / 100.;
    let clicavel = conectado && matches!(luz, Some(Luz::Zonas(_)));
    let altura_minima = if e.disposicao == Disposicao::Uma {
        190.
    } else {
        160.
    };
    h_flex()
        .flex_1()
        .min_h(px(altura_minima))
        .items_stretch()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(14.))
        .border_1()
        .border_color(e.paleta.borda)
        .bg(e.paleta.poco)
        .children(ZONAS.iter().enumerate().map(|(indice, zona)| {
            let estado = Estado {
                acesa: Acesa {
                    cor: cores.get(indice).copied().flatten(),
                    brilho,
                    opacidade,
                },
                legenda: legenda(luz, conectado, indice),
                marcada: clicavel && painel.zona == indice,
                clicavel,
            };
            cartao_da_zona(zona, &estado, e).when(clicavel, |el| {
                el.on_click(cx.listener(move |painel, _, window, cx| {
                    painel.escolher_zona(indice, window, cx);
                }))
            })
        }))
}

#[cfg(test)]
mod tests {
    use super::{Legenda, ZONAS, legenda, previa};
    use crate::status::{Cor, Luz};

    const VERMELHO: Cor = Cor(0x00FF_0000);
    const AZUL: Cor = Cor(0x0000_00FF);

    #[test]
    fn previa_de_cor_fixa_e_por_zona() {
        assert_eq!(previa(Some(Luz::Fixa(VERMELHO)), 0), [Some(VERMELHO); 4]);
        assert_eq!(previa(Some(Luz::Respirar(AZUL)), 3), [Some(AZUL); 4]);
        let zonas = [VERMELHO, AZUL, VERMELHO, AZUL];
        assert_eq!(
            previa(Some(Luz::Zonas(zonas)), 0),
            [Some(VERMELHO), Some(AZUL), Some(VERMELHO), Some(AZUL)]
        );
    }

    #[test]
    fn espectro_pinta_tudo_igual_e_arco_iris_defasa() {
        let espectro = previa(Some(Luz::Espectro), 2);
        assert!(espectro.iter().all(|cor| *cor == espectro[0]));
        let arcoiris = previa(Some(Luz::Arcoiris), 2);
        assert_ne!(arcoiris[0], arcoiris[1]);
        assert_ne!(
            previa(Some(Luz::Espectro), 0),
            previa(Some(Luz::Espectro), 1)
        );
    }

    #[test]
    fn apagada_e_sem_luz_nao_tem_cor() {
        assert_eq!(previa(Some(Luz::Apagada), 0), [None; 4]);
        assert_eq!(previa(None, 0), [None; 4]);
    }

    #[test]
    fn legenda_por_efeito() {
        let fixa = Some(Luz::Fixa(VERMELHO));
        assert_eq!(legenda(fixa, true, 2), Legenda::NomeEHex(VERMELHO));
        let zonas = Some(Luz::Zonas([VERMELHO, AZUL, VERMELHO, AZUL]));
        assert_eq!(legenda(zonas, true, 1), Legenda::NomeEHex(AZUL));
        assert_eq!(
            legenda(Some(Luz::Respirar(AZUL)), true, 0),
            Legenda::NomeEHex(AZUL)
        );
        assert_eq!(legenda(Some(Luz::Espectro), true, 0), Legenda::Nome);
        assert_eq!(legenda(Some(Luz::Arcoiris), true, 3), Legenda::Nome);
        assert_eq!(legenda(Some(Luz::Apagada), true, 0), Legenda::Desligada);
    }

    #[test]
    fn legenda_sem_servico_ou_sem_luz() {
        assert_eq!(
            legenda(Some(Luz::Fixa(AZUL)), false, 0),
            Legenda::SemLeitura
        );
        assert_eq!(legenda(None, true, 0), Legenda::SemLeitura);
    }

    #[test]
    fn zonas_tem_o_nome_do_desenho() {
        let nomes = ZONAS.each_ref().map(|zona| zona.nome);
        assert_eq!(nomes, ["WASD", "Centro", "Direita", "Numérico"]);
    }
}
