use std::time::Duration;

use crate::status::{Cor, Efeito};
use crate::velocidade::MEDIA_MS;

pub(crate) const QUADRO_MINIMO: Duration = Duration::from_millis(220);
pub(crate) const OCIOSO: Duration = Duration::from_secs(1);
pub(crate) const CICLO_DO_PULSO_MS: u16 = 1000;
pub(crate) const CICLO_DO_CORTE_MS: u16 = 800;

const PASSOS: u16 = 7;

pub(crate) const CICLO: [Cor; 7] = [
    Cor(0x00FF_3B30),
    Cor(0x00FF_9500),
    Cor(0x00FF_D000),
    Cor(0x0039_FF14),
    Cor(0x005C_C8FF),
    Cor(0x003B_5BFF),
    Cor(0x00A0_00FF),
];

fn duracao_do_passo_ms(velocidade_ms: u16) -> u64 {
    let passo = velocidade_ms.checked_div(PASSOS).unwrap_or_default();
    u64::from(passo).max(u64::try_from(QUADRO_MINIMO.as_millis()).unwrap_or(220))
}

pub(crate) fn periodo(
    pulso: bool,
    efeito: Option<Efeito>,
    velocidade_ms: Option<u16>,
) -> Option<Duration> {
    let ms = velocidade_ms.unwrap_or(MEDIA_MS);
    let da_luz = match efeito {
        Some(Efeito::Espectro | Efeito::Arcoiris) => {
            Some(Duration::from_millis(duracao_do_passo_ms(ms)))
        }
        Some(Efeito::Respirar) => Some(QUADRO_MINIMO),
        _ => None,
    };
    let do_pulso = pulso.then_some(QUADRO_MINIMO);
    [da_luz, do_pulso].into_iter().flatten().min()
}

pub(crate) fn passo_do_ciclo(decorrido: Duration, velocidade_ms: u16) -> usize {
    let passo = u128::from(duracao_do_passo_ms(velocidade_ms));
    let dados = decorrido.as_millis().checked_div(passo).unwrap_or_default();
    usize::try_from(dados % 7).unwrap_or_default()
}

pub(crate) fn cor_do_ciclo(passo: usize, zona: usize, arcoiris: bool) -> Cor {
    let deslocamento = if arcoiris { zona.saturating_mul(2) } else { 0 };
    let indice = passo.saturating_add(deslocamento) % 7;
    CICLO.get(indice).copied().unwrap_or(CICLO[0])
}

fn onda(decorrido: Duration, ciclo_ms: u16, minimo: f32, maximo: f32) -> f32 {
    let ciclo = f32::from(ciclo_ms.max(1));
    let fase = (decorrido.as_secs_f32() * 1000.0) % ciclo / ciclo;
    let triangulo = 1.0 - 2.0_f32.mul_add(fase, -1.0).abs();
    (maximo - minimo).mul_add(triangulo, minimo)
}

pub(crate) fn respirar(decorrido: Duration, velocidade_ms: u16) -> f32 {
    onda(decorrido, velocidade_ms, 0.24, 1.0)
}

pub(crate) fn pulso(decorrido: Duration, ciclo_ms: u16) -> f32 {
    onda(decorrido, ciclo_ms, 0.32, 0.96)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{CICLO, QUADRO_MINIMO, cor_do_ciclo, passo_do_ciclo, periodo, pulso, respirar};
    use crate::status::Efeito;

    fn perto(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn nunca_repinta_mais_que_cinco_vezes_por_segundo() {
        for ms in [300, 800, 1200, 3000, 6000] {
            for efeito in Efeito::TODOS {
                let quadro = periodo(true, Some(efeito), Some(ms));
                assert!(
                    quadro.is_some_and(|q| q >= QUADRO_MINIMO),
                    "{ms} {efeito:?}"
                );
            }
        }
    }

    #[test]
    fn so_anima_quando_ha_o_que_animar() {
        assert_eq!(periodo(false, None, None), None);
        assert_eq!(periodo(false, Some(Efeito::Fixa), Some(1200)), None);
        assert_eq!(periodo(false, Some(Efeito::Zonas), None), None);
        assert_eq!(periodo(false, Some(Efeito::Apagada), None), None);
        assert_eq!(periodo(true, Some(Efeito::Fixa), None), Some(QUADRO_MINIMO));
    }

    #[test]
    fn o_ciclo_de_cor_segue_a_velocidade() {
        let lento = periodo(false, Some(Efeito::Espectro), Some(6000));
        let rapido = periodo(false, Some(Efeito::Espectro), Some(300));
        assert_eq!(lento, Some(Duration::from_millis(857)));
        assert_eq!(rapido, Some(QUADRO_MINIMO));
    }

    #[test]
    fn passo_do_ciclo_avanca_e_volta() {
        let passo = Duration::from_millis(857);
        assert_eq!(passo_do_ciclo(Duration::ZERO, 6000), 0);
        assert_eq!(passo_do_ciclo(passo, 6000), 1);
        assert_eq!(passo_do_ciclo(passo.saturating_mul(7), 6000), 0);
        assert_eq!(passo_do_ciclo(passo.saturating_mul(9), 6000), 2);
    }

    #[test]
    fn arco_iris_defasa_as_zonas_e_espectro_nao() {
        assert_eq!(cor_do_ciclo(0, 3, false), CICLO[0]);
        assert_eq!(cor_do_ciclo(0, 0, true), CICLO[0]);
        assert_eq!(cor_do_ciclo(0, 3, true), CICLO[6]);
        assert_eq!(cor_do_ciclo(3, 3, true), CICLO[2]);
    }

    #[test]
    fn respirar_e_pulso_ficam_nas_faixas() {
        assert!(perto(respirar(Duration::ZERO, 1200), 0.24));
        assert!(perto(respirar(Duration::from_millis(600), 1200), 1.0));
        assert!(perto(pulso(Duration::ZERO, 1000), 0.32));
        assert!(perto(pulso(Duration::from_millis(500), 1000), 0.96));
    }
}
