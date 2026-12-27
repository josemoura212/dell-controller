use crate::comando::Modo;

pub(crate) const PERFIL_MANUAL: &str = "custom";
pub(crate) const PERFIL_SILENCIO: &str = "quiet";
pub(crate) const PERFIL_NORMAL: &str = "balanced";

const CURVA: [(u32, u32); 5] = [(50, 0), (60, 60), (70, 130), (80, 210), (86, 255)];
const DESCIDA_POR_VOLTA: u8 = 6;
pub(crate) const WATTS_INICIAIS: u32 = 45;
const WATTS_MINIMOS: u32 = 30;
const WATTS_MAXIMOS: u32 = 55;
const VOLTAS_SEM_TEMPERATURA: u8 = 3;
const CORTE_LIGA: u32 = 95;
const CORTE_FRIO: u32 = 85;
const VOLTAS_FRIAS: u8 = 10;
const VOLTAS_POR_DEGRAU: u8 = 5;
const DEGRAU_GPU: u32 = 150;
const TETO_GPU_MINIMO: u32 = 900;
// Acima disto a placa cai do barramento (Xid 79).
pub(crate) const TETO_GPU_MAXIMO: u32 = 2100;

pub(crate) fn boost_da_curva(temperatura: u32) -> u8 {
    for ((t0, b0), (t1, b1)) in CURVA.into_iter().zip(CURVA.into_iter().skip(1)) {
        if temperatura <= t1 {
            let avanco = temperatura
                .saturating_sub(t0)
                .saturating_mul(b1.saturating_sub(b0));
            let boost = b0.saturating_add(avanco.checked_div(t1.saturating_sub(t0)).unwrap_or(0));
            return u8::try_from(boost).unwrap_or(u8::MAX);
        }
    }
    u8::MAX
}

fn passo_boost(anterior: u8, alvo: u8) -> u8 {
    alvo.max(anterior.saturating_sub(DESCIDA_POR_VOLTA))
}

fn passo_watts(watts: u32, cpu: u32) -> u32 {
    let novo = match cpu {
        91.. => watts.saturating_sub(2),
        0..=84 => watts.saturating_add(1),
        _ => watts,
    };
    novo.clamp(WATTS_MINIMOS, WATTS_MAXIMOS)
}

/// Temperaturas em °C: `maior` é o máximo entre processador e placa.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Temperaturas {
    pub(crate) cpu: u32,
    pub(crate) maior: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Protecao {
    pub(crate) ligada: bool,
    pub(crate) teto_gpu: u32,
    frias: u8,
    voltas: u8,
}

impl Default for Protecao {
    fn default() -> Self {
        Self {
            ligada: false,
            teto_gpu: TETO_GPU_MAXIMO,
            frias: 0,
            voltas: 0,
        }
    }
}

fn recuperar_placa(protecao: Protecao, maior: Option<u32>) -> Protecao {
    if maior.is_none() || protecao.teto_gpu >= TETO_GPU_MAXIMO {
        return protecao;
    }
    let voltas = protecao.voltas.saturating_add(1);
    if voltas < VOLTAS_POR_DEGRAU {
        return Protecao { voltas, ..protecao };
    }
    let teto_gpu = protecao
        .teto_gpu
        .saturating_add(DEGRAU_GPU)
        .min(TETO_GPU_MAXIMO);
    Protecao {
        voltas: 0,
        teto_gpu,
        ..protecao
    }
}

/// Corte de proteção: devolve o novo estado e o limite de watts do processador.
pub(crate) fn proteger(anterior: Protecao, watts: u32, maior: Option<u32>) -> (Protecao, u32) {
    if !anterior.ligada && maior.is_none_or(|graus| graus < CORTE_LIGA) {
        return (recuperar_placa(anterior, maior), watts);
    }
    let cortada = Protecao {
        ligada: true,
        frias: 0,
        voltas: 0,
        ..anterior
    };
    match maior {
        Some(98..) => (
            Protecao {
                teto_gpu: TETO_GPU_MINIMO,
                ..cortada
            },
            WATTS_MINIMOS,
        ),
        Some(CORTE_LIGA..) => {
            let teto_gpu = anterior
                .teto_gpu
                .saturating_sub(DEGRAU_GPU)
                .max(TETO_GPU_MINIMO);
            let watts = watts.saturating_sub(5).max(WATTS_MINIMOS);
            (
                Protecao {
                    teto_gpu,
                    ..cortada
                },
                watts,
            )
        }
        Some(..=CORTE_FRIO) => {
            let frias = anterior.frias.saturating_add(1);
            (
                Protecao {
                    ligada: frias < VOLTAS_FRIAS,
                    frias,
                    ..cortada
                },
                watts,
            )
        }
        _ => (cortada, watts),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alvo {
    pub(crate) perfil: &'static str,
    pub(crate) boost: Option<u8>,
    pub(crate) watts: u32,
    pub(crate) teto_gpu: u32,
    pub(crate) corte: bool,
}

#[derive(Debug)]
pub(crate) struct Termico {
    boost: u8,
    watts: u32,
    falhas: u8,
    modo_anterior: Option<Modo>,
    zerar_boost: bool,
    protecao: Protecao,
}

impl Default for Termico {
    fn default() -> Self {
        Self {
            boost: 0,
            watts: WATTS_INICIAIS,
            falhas: 0,
            modo_anterior: None,
            zerar_boost: false,
            protecao: Protecao::default(),
        }
    }
}

impl Termico {
    pub(crate) fn passo(&mut self, modo: Modo, temperaturas: Option<Temperaturas>) -> Alvo {
        if modo == Modo::Silencio && self.modo_anterior != Some(Modo::Silencio) {
            self.zerar_boost = true;
        }
        self.modo_anterior = Some(modo);
        self.falhas = if temperaturas.is_some() {
            0
        } else {
            self.falhas.saturating_add(1)
        };
        let maior = temperaturas.map(|t| t.maior);
        (self.protecao, self.watts) = proteger(self.protecao, self.watts, maior);
        if self.falhas >= VOLTAS_SEM_TEMPERATURA {
            return self.ventoinha_no_maximo(WATTS_MINIMOS);
        }
        if self.protecao.ligada {
            let watts = if modo == Modo::Silencio {
                WATTS_MINIMOS
            } else {
                self.watts
            };
            return self.ventoinha_no_maximo(watts);
        }
        match modo {
            Modo::Silencio => {
                self.boost = 0;
                let boost = self.zerar_boost.then_some(0);
                self.alvo(PERFIL_SILENCIO, boost, WATTS_MINIMOS)
            }
            Modo::Max => self.manual(u8::MAX, temperaturas),
            Modo::Auto => {
                let boost = temperaturas.map_or(self.boost, |t| {
                    passo_boost(self.boost, boost_da_curva(t.maior))
                });
                self.manual(boost, temperaturas)
            }
        }
    }

    const fn alvo(&self, perfil: &'static str, boost: Option<u8>, watts: u32) -> Alvo {
        let Protecao {
            teto_gpu, ligada, ..
        } = self.protecao;
        Alvo {
            perfil,
            boost,
            watts,
            teto_gpu,
            corte: ligada,
        }
    }

    fn manual(&mut self, boost: u8, temperaturas: Option<Temperaturas>) -> Alvo {
        self.boost = boost;
        if let Some(t) = temperaturas {
            self.watts = passo_watts(self.watts, t.cpu);
        }
        self.alvo(PERFIL_MANUAL, Some(boost), self.watts)
    }

    // Perfil manual mesmo em silêncio: no quiet o firmware pode ignorar o boost.
    const fn ventoinha_no_maximo(&mut self, watts: u32) -> Alvo {
        self.boost = u8::MAX;
        self.watts = watts;
        self.zerar_boost = true;
        self.alvo(PERFIL_MANUAL, Some(u8::MAX), watts)
    }

    /// Só o zero escrito encerra a pendência: o 255 da emergência não pode cancelá-la.
    pub(crate) const fn boost_escrito(&mut self, boost: Option<u8>) {
        if matches!(boost, Some(0)) {
            self.zerar_boost = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn temperaturas(graus: u32) -> Temperaturas {
        Temperaturas {
            cpu: graus,
            maior: graus,
        }
    }

    fn repetir(protecao: Protecao, graus: u32, voltas: u8) -> Protecao {
        (0..voltas).fold(protecao, |p, _| proteger(p, 40, Some(graus)).0)
    }

    #[test]
    fn interpola_a_curva() {
        assert_eq!(boost_da_curva(20), 0);
        assert_eq!(boost_da_curva(50), 0);
        assert_eq!(boost_da_curva(55), 30);
        assert_eq!(boost_da_curva(70), 130);
        assert_eq!(boost_da_curva(75), 170);
        assert_eq!(boost_da_curva(86), 255);
        assert_eq!(boost_da_curva(100), 255);
    }

    #[test]
    fn sobe_na_hora_e_desce_devagar() {
        assert_eq!(passo_boost(0, 210), 210);
        assert_eq!(passo_boost(210, 0), 204);
        assert_eq!(passo_boost(210, 208), 208);
        assert_eq!(passo_boost(3, 0), 0);
    }

    #[test]
    fn ajusta_watts_por_faixa_e_respeita_limites() {
        assert_eq!(passo_watts(45, 91), 43);
        assert_eq!(passo_watts(45, 94), 43);
        assert_eq!(passo_watts(45, 85), 45);
        assert_eq!(passo_watts(45, 90), 45);
        assert_eq!(passo_watts(45, 84), 46);
        assert_eq!(passo_watts(55, 40), 55);
        assert_eq!(passo_watts(31, 99), 30);
    }

    #[test]
    fn corte_entra_em_95() {
        let (quase, watts) = proteger(Protecao::default(), 45, Some(94));
        assert!(!quase.ligada);
        assert_eq!(watts, 45);
        let (cortada, watts) = proteger(quase, watts, Some(95));
        assert!(cortada.ligada);
        assert_eq!((cortada.teto_gpu, watts), (1950, 40));
        assert_eq!(repetir(cortada, 96, 20).teto_gpu, 900);
    }

    #[test]
    fn corte_vai_direto_ao_piso_em_98() {
        let (cortada, watts) = proteger(Protecao::default(), 55, Some(98));
        assert!(cortada.ligada);
        assert_eq!((cortada.teto_gpu, watts), (900, 30));
    }

    #[test]
    fn corte_mantem_entre_86_e_94_e_so_sai_apos_10_voltas_frias() {
        let cortada = proteger(Protecao::default(), 45, Some(95)).0;
        for graus in [86, 90, 94] {
            let (mantida, watts) = proteger(cortada, 40, Some(graus));
            assert_eq!((mantida.ligada, mantida.teto_gpu, watts), (true, 1950, 40));
        }
        let quase = repetir(cortada, 85, 9);
        assert!(quase.ligada);
        let interrompida = repetir(proteger(quase, 40, Some(86)).0, 85, 9);
        assert!(interrompida.ligada);
        assert!(!repetir(cortada, 85, 10).ligada);
    }

    #[test]
    fn placa_volta_em_degraus_sem_passar_de_2100() {
        let solta = repetir(proteger(Protecao::default(), 45, Some(98)).0, 60, 10);
        assert_eq!((solta.ligada, solta.teto_gpu), (false, 900));
        assert_eq!(repetir(solta, 60, 4).teto_gpu, 900);
        assert_eq!(repetir(solta, 60, 5).teto_gpu, 1050);
        assert_eq!(repetir(solta, 60, 200).teto_gpu, 2100);
    }

    #[test]
    fn silencio_zera_o_boost_uma_vez() {
        let mut termico = Termico::default();
        termico.passo(Modo::Max, Some(temperaturas(60)));
        assert_eq!(
            termico.passo(Modo::Silencio, Some(temperaturas(60))).boost,
            Some(0)
        );
        termico.boost_escrito(Some(0));
        assert_eq!(
            termico.passo(Modo::Silencio, Some(temperaturas(60))).boost,
            None
        );
    }

    #[test]
    fn tres_voltas_sem_temperatura_ligam_a_emergencia() {
        let mut termico = Termico::default();
        termico.passo(Modo::Silencio, None);
        termico.passo(Modo::Silencio, None);
        let alvo = termico.passo(Modo::Silencio, None);
        assert_eq!(
            (alvo.perfil, alvo.boost, alvo.watts),
            (PERFIL_MANUAL, Some(255), 30)
        );
        termico.boost_escrito(alvo.boost);
        assert_eq!(
            termico.passo(Modo::Silencio, Some(temperaturas(60))).boost,
            Some(0)
        );
    }
}
