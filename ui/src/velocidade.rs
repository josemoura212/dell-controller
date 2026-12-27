use crate::status::arredondar;

pub(crate) const MINIMO_MS: u16 = 300;
pub(crate) const MAXIMO_MS: u16 = 6000;
pub(crate) const PASSO_MS: u16 = 100;
pub(crate) const PASSOS: u8 = 57;
pub(crate) const MAXIMO_SALVAS: usize = 5;
pub(crate) const MEDIA_MS: u16 = 1200;

const LENTA_MS: u16 = 3000;
const RAPIDA_MS: u16 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Velocidade {
    Lenta,
    Media,
    Rapida,
}

impl Velocidade {
    pub(crate) const TODAS: [Self; 3] = [Self::Lenta, Self::Media, Self::Rapida];

    pub(crate) const fn palavra(self) -> &'static str {
        match self {
            Self::Lenta => "lenta",
            Self::Media => "media",
            Self::Rapida => "rapida",
        }
    }

    pub(crate) const fn rotulo(self) -> &'static str {
        match self {
            Self::Lenta => "Lenta",
            Self::Media => "Média",
            Self::Rapida => "Rápida",
        }
    }

    pub(crate) const fn ms(self) -> u16 {
        match self {
            Self::Lenta => LENTA_MS,
            Self::Media => MEDIA_MS,
            Self::Rapida => RAPIDA_MS,
        }
    }
}

pub(crate) fn e_pronta(ms: u16) -> bool {
    Velocidade::TODAS.into_iter().any(|v| v.ms() == ms)
}

fn razao() -> f32 {
    f32::from(MAXIMO_MS) / f32::from(MINIMO_MS)
}

/// A barra anda em passos de 100 ms, do mais lento (0) ao mais rápido (`PASSOS`).
pub(crate) fn indice_do_ms(ms: u16) -> f32 {
    let recuo = MAXIMO_MS.saturating_sub(ms.clamp(MINIMO_MS, MAXIMO_MS));
    f32::from(recuo) / f32::from(PASSO_MS)
}

pub(crate) fn ms_do_indice(indice: f32) -> u16 {
    let passos = arredondar(indice, PASSOS);
    MAXIMO_MS.saturating_sub(u16::from(passos).saturating_mul(PASSO_MS))
}

/// Posição na trilha (0 a 1) de um índice. Cada pedaço da trilha vale a mesma proporção de tempo,
/// o que dá espaço às velocidades curtas, onde 100 ms mudam muito.
pub(crate) fn fracao_do_indice(indice: f32) -> f32 {
    let recuo = indice * f32::from(PASSO_MS);
    let ms = (f32::from(MAXIMO_MS) - recuo).max(f32::from(MINIMO_MS));
    (f32::from(MAXIMO_MS) / ms).log(razao())
}

pub(crate) fn indice_da_fracao(fracao: f32) -> f32 {
    let ms = f32::from(MAXIMO_MS) * razao().powf(-fracao);
    (f32::from(MAXIMO_MS) - ms) / f32::from(PASSO_MS)
}

pub(crate) fn em_segundos(ms: u16) -> String {
    let decimos = ms.saturating_add(50) / 100;
    format!("{},{} s", decimos / 10, decimos % 10)
}

fn ler_ms(texto: &str) -> Option<u16> {
    texto
        .parse()
        .ok()
        .filter(|ms| (MINIMO_MS..=MAXIMO_MS).contains(ms))
}

pub(crate) fn ler(texto: &str) -> Option<u16> {
    Velocidade::TODAS
        .into_iter()
        .find(|v| v.palavra() == texto)
        .map(Velocidade::ms)
        .or_else(|| ler_ms(texto))
}

pub(crate) fn ler_lista(texto: &str) -> Option<Vec<u16>> {
    if texto == "-" {
        return Some(Vec::new());
    }
    texto.split(',').map(ler_ms).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        MAXIMO_MS, MINIMO_MS, PASSO_MS, PASSOS, Velocidade, e_pronta, em_segundos,
        fracao_do_indice, indice_da_fracao, indice_do_ms, ler, ler_lista, ms_do_indice,
    };

    fn perto(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn pontas_do_slider() {
        assert_eq!(ms_do_indice(0.), MAXIMO_MS);
        assert_eq!(ms_do_indice(f32::from(PASSOS)), MINIMO_MS);
        assert!(perto(indice_do_ms(MAXIMO_MS), 0.));
        assert!(perto(indice_do_ms(MINIMO_MS), f32::from(PASSOS)));
    }

    #[test]
    fn pontas_da_trilha() {
        assert!(perto(fracao_do_indice(0.), 0.));
        assert!(perto(fracao_do_indice(f32::from(PASSOS)), 1.));
        assert!(perto(indice_da_fracao(0.), 0.));
        assert!(perto(indice_da_fracao(1.), f32::from(PASSOS)));
    }

    #[test]
    fn passos_batem_com_a_faixa() {
        let faixa = MAXIMO_MS.saturating_sub(MINIMO_MS);
        assert_eq!(u16::from(PASSOS).saturating_mul(PASSO_MS), faixa);
    }

    #[test]
    fn ida_e_volta_em_cada_passo() {
        for ms in (MINIMO_MS..=MAXIMO_MS).step_by(100) {
            let indice = indice_do_ms(ms);
            let posicao = fracao_do_indice(indice);
            assert_eq!(ms_do_indice(indice_da_fracao(posicao)), ms, "ms {ms}");
        }
    }

    #[test]
    fn trilha_cresce_para_a_direita() {
        let mut anterior = -1.;
        for ms in (MINIMO_MS..=MAXIMO_MS).rev().step_by(100) {
            let posicao = fracao_do_indice(indice_do_ms(ms));
            assert!(posicao > anterior, "ms {ms}");
            anterior = posicao;
        }
    }

    #[test]
    fn meio_da_trilha_e_util() {
        assert_eq!(ms_do_indice(indice_da_fracao(0.5)), 1300);
    }

    #[test]
    fn fora_da_faixa_vai_para_a_ponta() {
        assert_eq!(ms_do_indice(-3.), MAXIMO_MS);
        assert_eq!(ms_do_indice(99.), MINIMO_MS);
        assert!(perto(indice_do_ms(100), f32::from(PASSOS)));
        assert!(perto(indice_do_ms(9000), 0.));
    }

    #[test]
    fn texto_em_segundos() {
        assert_eq!(em_segundos(1800), "1,8 s");
        assert_eq!(em_segundos(300), "0,3 s");
        assert_eq!(em_segundos(6000), "6,0 s");
        assert_eq!(em_segundos(1250), "1,3 s");
    }

    #[test]
    fn leitura_de_velocidade() {
        assert_eq!(ler("lenta"), Some(3000));
        assert_eq!(ler("media"), Some(1200));
        assert_eq!(ler("rapida"), Some(400));
        assert_eq!(ler("1800"), Some(1800));
        assert_eq!(ler("299"), None);
        assert_eq!(ler("6001"), None);
        assert_eq!(ler("veloz"), None);
    }

    #[test]
    fn leitura_da_lista() {
        assert_eq!(ler_lista("-"), Some(Vec::new()));
        assert_eq!(ler_lista("1800,2500"), Some(vec![1800, 2500]));
        assert_eq!(ler_lista("1800,abc"), None);
        assert_eq!(ler_lista("1800,lenta"), None);
        assert_eq!(ler_lista(""), None);
    }

    #[test]
    fn atalhos_prontos() {
        assert!(e_pronta(Velocidade::Media.ms()));
        assert!(!e_pronta(1800));
    }
}
