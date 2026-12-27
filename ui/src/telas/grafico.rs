use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Bounds, Div, InteractiveElement as _, ParentElement as _, PathBuilder, PathStyle, Pixels,
    Rgba, Stateful, StatefulInteractiveElement as _, StrokeOptions, Styled as _, Window, canvas,
    div, point, px, relative,
};

use super::disposicao::Estilo;
use crate::status::Curva;

const MINIMO_C: f32 = 30.;
const MAXIMO_C: f32 = 95.;
const MAXIMO_REFORCO: f32 = 255.;
const RAIO_DO_PONTO: f32 = 6.;

const PADRAO: [(u8, u8); 5] = [(50, 0), (60, 60), (70, 130), (80, 210), (86, 255)];
const SILENCIOSA: [(u8, u8); 5] = [(55, 0), (65, 30), (75, 90), (82, 190), (86, 255)];

pub(super) fn pontos_da_curva(curva: Curva, livre: Option<&[(u8, u8)]>) -> &[(u8, u8)] {
    match curva {
        Curva::Padrao => &PADRAO,
        Curva::Silenciosa => &SILENCIOSA,
        Curva::Livre => livre.unwrap_or_default(),
    }
}

fn fracao_x(graus: f32) -> f32 {
    ((graus - MINIMO_C) / (MAXIMO_C - MINIMO_C)).clamp(0., 1.)
}

fn fracao_y(reforco: f32) -> f32 {
    (reforco / MAXIMO_REFORCO).clamp(0., 1.)
}

pub(super) fn tracado(pontos: &[(u8, u8)]) -> Vec<(f32, f32)> {
    let (Some(&(_, primeiro)), Some(&(_, ultimo))) = (pontos.first(), pontos.last()) else {
        return Vec::new();
    };
    let meio = pontos
        .iter()
        .map(|&(graus, reforco)| (fracao_x(f32::from(graus)), fracao_y(f32::from(reforco))));
    std::iter::once((0., fracao_y(f32::from(primeiro))))
        .chain(meio)
        .chain([(1., fracao_y(f32::from(ultimo)))])
        .collect()
}

pub(super) fn reforco_em(pontos: &[(u8, u8)], graus: f32) -> Option<f32> {
    let &(x_inicial, y_inicial) = pontos.first()?;
    let &(x_final, y_final) = pontos.last()?;
    if graus <= f32::from(x_inicial) {
        return Some(f32::from(y_inicial));
    }
    if graus >= f32::from(x_final) {
        return Some(f32::from(y_final));
    }
    pontos.windows(2).find_map(|janela| {
        let [(x0, y0), (x1, y1)] = janela else {
            return None;
        };
        let (x0, y0, x1, y1) = (
            f32::from(*x0),
            f32::from(*y0),
            f32::from(*x1),
            f32::from(*y1),
        );
        if graus < x0 || graus > x1 {
            return None;
        }
        let largura = x1 - x0;
        if largura <= 0. {
            return Some(y1);
        }
        Some((y1 - y0).mul_add((graus - x0) / largura, y0))
    })
}

pub(super) fn ponto_atual(pontos: &[(u8, u8)], graus: u16) -> Option<(f32, f32)> {
    let graus = f32::from(graus);
    let reforco = reforco_em(pontos, graus)?;
    Some((fracao_x(graus), fracao_y(reforco)))
}

fn pintar(bounds: Bounds<Pixels>, tracado: &[(f32, f32)], cor: Rgba, window: &mut Window) {
    let mut pontos = tracado.iter().map(|&(x, y)| {
        point(
            px(f32::from(bounds.size.width).mul_add(x, f32::from(bounds.origin.x))),
            px(f32::from(bounds.size.height).mul_add(1. - y, f32::from(bounds.origin.y))),
        )
    });
    let mut caminho = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.5,
        ..Default::default()
    }));
    let Some(inicio) = pontos.next() else {
        return;
    };
    caminho.move_to(inicio);
    for ponto in pontos {
        caminho.line_to(ponto);
    }
    if let Ok(caminho) = caminho.build() {
        window.paint_path(caminho, cor);
    }
}

fn grade(e: &Estilo) -> Vec<Div> {
    [0.25, 0.5, 0.75]
        .into_iter()
        .map(|altura| {
            div()
                .absolute()
                .left_0()
                .w_full()
                .top(relative(altura))
                .h(px(1.))
                .bg(e.paleta.borda)
        })
        .collect()
}

fn marcador(posicao: (f32, f32), e: &Estilo) -> Div {
    div()
        .absolute()
        .left(relative(posicao.0))
        .top(relative(1. - posicao.1))
        .ml(px(-RAIO_DO_PONTO))
        .mt(px(-RAIO_DO_PONTO))
        .size(px(RAIO_DO_PONTO * 2.))
        .rounded_full()
        .border_2()
        .border_color(e.paleta.poco)
        .bg(e.paleta.texto)
}

pub(super) fn grafico(
    pontos: &[(u8, u8)],
    atual: Option<u16>,
    nome: &str,
    e: &Estilo,
) -> Stateful<Div> {
    let p = &e.paleta;
    let linha = tracado(pontos);
    let cor = p.cor;
    let marca = atual.and_then(|graus| ponto_atual(pontos, graus));
    let desenho = canvas(
        |_: Bounds<Pixels>, _: &mut Window, _: &mut App| (),
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            pintar(bounds, &linha, cor, window);
        },
    )
    .absolute()
    .size_full();
    let descricao = format!(
        "Curva {nome}: reforço das ventoinhas de 0 a 255 conforme a temperatura de 30 a 95 graus"
    );
    let area = div().flex_1().p(px(12.)).child(
        div()
            .relative()
            .size_full()
            .children(grade(e))
            .child(desenho)
            .children(marca.map(|posicao| marcador(posicao, e))),
    );
    div()
        .id("grafico-da-curva")
        .aria_label(descricao)
        .flex_1()
        .min_h(px(120.))
        .rounded(px(10.))
        .border_1()
        .border_color(p.borda)
        .bg(p.poco)
        .child(
            v_flex()
                .size_full()
                .child(
                    div()
                        .px(px(10.))
                        .pt(px(6.))
                        .text_size(px(e.medidas.meta))
                        .text_color(p.apagado)
                        .child("Reforço"),
                )
                .child(area)
                .child(
                    div()
                        .px(px(10.))
                        .pb(px(6.))
                        .flex()
                        .justify_between()
                        .text_size(px(e.medidas.meta))
                        .text_color(p.apagado)
                        .child("30 °C")
                        .child("Temperatura")
                        .child("95 °C"),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::{PADRAO, SILENCIOSA, ponto_atual, pontos_da_curva, reforco_em, tracado};
    use crate::status::Curva;

    fn perto(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn pontos_reais_de_cada_curva() {
        assert_eq!(
            pontos_da_curva(Curva::Padrao, None),
            [(50, 0), (60, 60), (70, 130), (80, 210), (86, 255)]
        );
        assert_eq!(
            pontos_da_curva(Curva::Silenciosa, None),
            [(55, 0), (65, 30), (75, 90), (82, 190), (86, 255)]
        );
        let livre = [(40, 10), (90, 200)];
        assert_eq!(pontos_da_curva(Curva::Livre, Some(&livre)), livre);
        assert_eq!(pontos_da_curva(Curva::Livre, None), [(0, 0); 0]);
    }

    #[test]
    fn tracado_estende_as_pontas_pelo_eixo_de_30_a_95() {
        let linha = tracado(&PADRAO);
        assert_eq!(linha.len(), 7);
        let (x0, y0) = linha[0];
        let (xn, yn) = linha[6];
        assert!(perto(x0, 0.) && perto(y0, 0.));
        assert!(perto(xn, 1.) && perto(yn, 1.));
        let (x_50, y_50) = linha[1];
        assert!(perto(x_50, 20. / 65.) && perto(y_50, 0.));
        let (x_86, y_86) = linha[5];
        assert!(perto(x_86, 56. / 65.) && perto(y_86, 1.));
    }

    #[test]
    fn tracado_vazio_sem_pontos() {
        assert_eq!(tracado(&[]), Vec::<(f32, f32)>::new());
    }

    #[test]
    fn interpola_entre_dois_pontos() {
        assert!(perto(reforco_em(&PADRAO, 65.).unwrap(), 95.));
        assert!(perto(reforco_em(&PADRAO, 60.).unwrap(), 60.));
        assert!(perto(reforco_em(&SILENCIOSA, 70.).unwrap(), 60.));
    }

    #[test]
    fn fora_dos_pontos_fica_na_ponta() {
        assert!(perto(reforco_em(&PADRAO, 40.).unwrap(), 0.));
        assert!(perto(reforco_em(&PADRAO, 95.).unwrap(), 255.));
        assert_eq!(reforco_em(&[], 60.), None);
    }

    #[test]
    fn ponto_atual_cai_na_curva() {
        let (x, y) = ponto_atual(&PADRAO, 65).unwrap();
        assert!(perto(x, 35. / 65.));
        assert!(perto(y, 95. / 255.));
        let (x, y) = ponto_atual(&PADRAO, 20).unwrap();
        assert!(perto(x, 0.) && perto(y, 0.));
        let (x, y) = ponto_atual(&PADRAO, 100).unwrap();
        assert!(perto(x, 1.) && perto(y, 1.));
        assert_eq!(ponto_atual(&[], 60), None);
    }
}
