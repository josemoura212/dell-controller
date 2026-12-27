use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, Div, FontWeight, InteractiveElement as _, LineCap, ParentElement as _,
    PathBuilder, PathStyle, Pixels, Point, Rgba, Stateful, StatefulInteractiveElement as _,
    StrokeOptions, Styled as _, Window, canvas, div, point, px,
};

use super::disposicao::Estilo;
use crate::status::Faixa;
use crate::theme;

pub(super) const QUENTE_C: u16 = 85;
pub(super) const CRITICO_C: u16 = 93;

const INICIO: f32 = -125.;
const VARREDURA: f32 = 250.;
const ESCALA_C: f32 = 105.;
const LARGURA_BASE: f32 = 320.;
const ALTURA_BASE: f32 = 230.;
const CENTRO_X: f32 = 160.;
const CENTRO_Y: f32 = 140.;
const RAIO: f32 = 116.;
const TRACO: f32 = 15.;
const MARCA_COMPRIMENTO: f32 = 26.;
const MARCA_LARGURA: f32 = 4.;
const AFASTAMENTO_DO_NUMERO: f32 = 28.;

pub(super) fn angulo(graus: u16) -> f32 {
    let fracao = f32::from(graus).min(ESCALA_C) / ESCALA_C;
    VARREDURA.mul_add(fracao, INICIO)
}

fn no_circulo(raio: f32, graus: f32) -> (f32, f32) {
    let radianos = graus.to_radians();
    (raio * radianos.sin(), -raio * radianos.cos())
}

fn escalar(escala: f32, centro: f32, deslocamento: f32) -> f32 {
    escala * (centro + deslocamento)
}

fn ponto_na_tela(origem: Point<Pixels>, escala: f32, (dx, dy): (f32, f32)) -> Point<Pixels> {
    point(
        px(f32::from(origem.x) + escalar(escala, CENTRO_X, dx)),
        px(f32::from(origem.y) + escalar(escala, CENTRO_Y, dy)),
    )
}

fn traco(largura: f32, redondo: bool) -> PathBuilder {
    let ponta = if redondo {
        LineCap::Round
    } else {
        LineCap::Butt
    };
    PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: largura,
        line_cap: ponta,
        ..Default::default()
    }))
}

#[derive(Clone, Copy)]
struct Desenho {
    escala: f32,
    graus: Option<u16>,
    cor: Rgba,
    trilha: Rgba,
}

fn pintar_arco(
    origem: Point<Pixels>,
    escala: f32,
    (de, ate): (f32, f32),
    cor: Rgba,
    window: &mut Window,
) {
    if ate <= de {
        return;
    }
    let mut caminho = traco(TRACO * escala, true);
    caminho.move_to(ponto_na_tela(origem, escala, no_circulo(RAIO, de)));
    let raio = px(RAIO * escala);
    caminho.arc_to(
        point(raio, raio),
        px(0.),
        ate - de > 180.,
        true,
        ponto_na_tela(origem, escala, no_circulo(RAIO, ate)),
    );
    if let Ok(caminho) = caminho.build() {
        window.paint_path(caminho, cor);
    }
}

fn pintar_marca(origem: Point<Pixels>, escala: f32, graus_c: u16, cor: Rgba, window: &mut Window) {
    let a = angulo(graus_c);
    let meio = MARCA_COMPRIMENTO / 2.;
    let mut caminho = traco(MARCA_LARGURA * escala, false);
    caminho.move_to(ponto_na_tela(origem, escala, no_circulo(RAIO - meio, a)));
    caminho.line_to(ponto_na_tela(origem, escala, no_circulo(RAIO + meio, a)));
    if let Ok(caminho) = caminho.build() {
        window.paint_path(caminho, cor);
    }
}

fn pintar(bounds: Bounds<Pixels>, desenho: Desenho, window: &mut Window) {
    let (origem, escala) = (bounds.origin, desenho.escala);
    pintar_arco(
        origem,
        escala,
        (INICIO, INICIO + VARREDURA),
        desenho.trilha,
        window,
    );
    if let Some(graus) = desenho.graus {
        pintar_arco(origem, escala, (INICIO, angulo(graus)), desenho.cor, window);
    }
    pintar_marca(origem, escala, QUENTE_C, theme::alerta(), window);
    pintar_marca(origem, escala, CRITICO_C, theme::critico(), window);
}

fn numero_da_marca(graus_c: u16, texto: &'static str, cor: Rgba, e: &Estilo) -> Div {
    let escala = e.medidas.arco / LARGURA_BASE;
    let (dx, dy) = no_circulo(RAIO + AFASTAMENTO_DO_NUMERO, angulo(graus_c));
    let altura = e.medidas.marca * 1.4;
    let esquerda = escalar(escala, CENTRO_X, dx) - 14.;
    let topo = escalar(escala, CENTRO_Y, dy) - altura / 2.;
    div()
        .absolute()
        .left(px(esquerda))
        .top(px(topo))
        .w(px(28.))
        .h(px(altura))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(e.medidas.marca))
        .font_weight(FontWeight::MEDIUM)
        .text_color(cor)
        .child(texto)
}

pub(super) fn descricao(nome: &str, graus: Option<u16>) -> String {
    let Some(graus) = graus else {
        return format!("{nome}: sem leitura");
    };
    let faixa = match Faixa::de(graus) {
        Faixa::Normal => "",
        Faixa::Quente => ", quente",
        Faixa::Critica => ", crítica",
    };
    format!("{nome}: {graus} graus Celsius{faixa}")
}

fn cores_da_faixa(faixa: Faixa, e: &Estilo) -> (Rgba, Rgba, Rgba) {
    let p = &e.paleta;
    match faixa {
        Faixa::Normal => (p.cor, p.texto, p.texto_modo),
        Faixa::Quente => (theme::alerta(), p.texto, p.texto_modo),
        Faixa::Critica => (
            theme::critico(),
            theme::critico_texto(),
            theme::critico_texto(),
        ),
    }
}

fn leitura_no_centro(graus: Option<u16>, conectado: bool, e: &Estilo) -> Div {
    let m = &e.medidas;
    let p = &e.paleta;
    if e.carregando {
        return v_flex().items_center().child(
            div()
                .w(px(m.numero * 1.3))
                .h(px(m.numero * 0.7))
                .rounded(px(10.))
                .bg(p.trilha)
                .opacity(e.pulso),
        );
    }
    let Some(graus) = graus else {
        return v_flex()
            .items_center()
            .text_size(px(m.unidade))
            .text_color(p.apagado)
            .child("Sem leitura")
            .when(conectado, |el| {
                el.child(div().text_size(px(m.meta)).child("Indisponível"))
            });
    };
    let (_, numero, unidade) = cores_da_faixa(Faixa::de(graus), e);
    v_flex()
        .items_center()
        .child(
            div()
                .text_size(px(m.numero))
                .line_height(px(m.numero))
                .font_weight(FontWeight::BOLD)
                .text_color(numero)
                .child(graus.to_string()),
        )
        .child(
            div()
                .text_size(px(m.unidade))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(unidade)
                .child("°C"),
        )
}

pub(super) fn arco(
    id: &'static str,
    nome: &'static str,
    graus: Option<u16>,
    conectado: bool,
    e: &Estilo,
) -> Stateful<Div> {
    let escala = e.medidas.arco / LARGURA_BASE;
    let faixa = graus.map_or(Faixa::Normal, Faixa::de);
    let (cor, _, _) = cores_da_faixa(faixa, e);
    let desenho = Desenho {
        escala,
        graus: graus.filter(|_| !e.carregando),
        cor,
        trilha: e.paleta.trilha,
    };
    let traco_do_arco = canvas(
        |_: Bounds<Pixels>, _: &mut Window, _: &mut App| (),
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            pintar(bounds, desenho, window);
        },
    )
    .absolute()
    .size_full();
    let topo_do_numero = e
        .medidas
        .numero
        .mul_add(-0.62, escalar(escala, CENTRO_Y, 0.));
    div()
        .id(id)
        .aria_label(descricao(nome, graus))
        .relative()
        .flex_shrink_0()
        .w(px(e.medidas.arco))
        .h(px(ALTURA_BASE * escala))
        .child(traco_do_arco)
        .child(numero_da_marca(QUENTE_C, "85", theme::alerta_texto(), e))
        .child(numero_da_marca(CRITICO_C, "93", theme::critico_texto(), e))
        .child(
            div()
                .absolute()
                .left_0()
                .w_full()
                .top(px(topo_do_numero))
                .child(leitura_no_centro(graus, conectado, e).w_full()),
        )
}

#[cfg(test)]
mod tests {
    use super::{CRITICO_C, QUENTE_C, angulo, descricao, no_circulo};

    fn perto(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn angulo_nas_pontas() {
        assert!(perto(angulo(0), -125.));
        assert!(perto(angulo(105), 125.));
    }

    #[test]
    fn angulo_das_marcas() {
        assert!(perto(angulo(QUENTE_C), 77.38));
        assert!(perto(angulo(CRITICO_C), 96.43));
    }

    #[test]
    fn angulo_fora_da_faixa_para_na_ponta() {
        assert!(perto(angulo(106), 125.));
        assert!(perto(angulo(u16::MAX), 125.));
    }

    #[test]
    fn angulo_cresce_com_a_temperatura() {
        let mut anterior = f32::MIN;
        for graus in 0..=105 {
            let atual = angulo(graus);
            assert!(atual > anterior, "{graus}");
            anterior = atual;
        }
    }

    #[test]
    fn zero_grau_aponta_para_cima_e_90_para_a_direita() {
        let (x, y) = no_circulo(100., 0.);
        assert!(perto(x, 0.) && perto(y, -100.));
        let (x, y) = no_circulo(100., 90.);
        assert!(perto(x, 100.) && perto(y, 0.));
    }

    #[test]
    fn descricao_diz_o_valor_em_texto() {
        assert_eq!(
            descricao("Processador", Some(59)),
            "Processador: 59 graus Celsius"
        );
        assert_eq!(
            descricao("Placa de vídeo", Some(88)),
            "Placa de vídeo: 88 graus Celsius, quente"
        );
        assert_eq!(
            descricao("Processador", Some(95)),
            "Processador: 95 graus Celsius, crítica"
        );
        assert_eq!(
            descricao("Placa de vídeo", None),
            "Placa de vídeo: sem leitura"
        );
    }
}
