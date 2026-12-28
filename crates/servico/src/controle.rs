use crate::comando::Modo;
use crate::curva::Curva;
use crate::limites::Limites;

pub(crate) const PERFIL_MANUAL: &str = "custom";
pub(crate) const PERFIL_SILENCIO: &str = "quiet";
pub(crate) const PERFIL_NORMAL: &str = "balanced";

const DESCIDA_POR_VOLTA: u8 = 6;
pub(crate) const WATTS_INICIAIS: u32 = 45;
const WATTS_MINIMOS: u32 = 30;
/// Limite curto que o firmware usa neste notebook.
pub(crate) const PICO_DE_FABRICA: u32 = 191;
const CPU_SEM_FOLGA: u32 = 90;
const VOLTAS_SEM_TEMPERATURA: u8 = 3;
const CORTE_LIGA: u32 = 95;
const CORTE_TOTAL: u32 = 98;
const CORTE_FRIO: u32 = 85;
const PLACA_QUENTE: u32 = 87;
const VOLTAS_FRIAS: u8 = 10;
const VOLTAS_POR_DEGRAU: u8 = 5;
const DEGRAU_GPU: u32 = 150;
const TETO_GPU_MINIMO: u32 = 900;
// Acima disto a placa cai do barramento (Xid 79).
pub(crate) const TETO_GPU_MAXIMO: u32 = 2100;

fn passo_boost(anterior: u8, alvo: u8) -> u8 {
    alvo.max(anterior.saturating_sub(DESCIDA_POR_VOLTA))
}

/// O pico dura segundos e esquenta antes de o limite contínuo reagir: só há folga com o processador frio.
const fn folga_do_pico(cpu: u32) -> u32 {
    CPU_SEM_FOLGA.saturating_sub(cpu)
}

fn passo_watts(watts: u32, cpu: u32, teto: u32) -> u32 {
    let novo = match cpu {
        91.. => watts.saturating_sub(2),
        0..=84 => watts.saturating_add(1),
        _ => watts,
    };
    novo.clamp(WATTS_MINIMOS, teto)
}

/// Temperaturas em °C.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Temperaturas {
    pub(crate) cpu: u32,
    pub(crate) placa: u32,
}

impl Temperaturas {
    fn maior(self) -> u32 {
        self.cpu.max(self.placa)
    }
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

// Processador quente com a placa fria não freia a placa: no jogo, isso derrubava os quadros.
fn ajustar_placa(protecao: Protecao, temperaturas: Option<Temperaturas>) -> Protecao {
    let Some(Temperaturas { cpu, placa }) = temperaturas else {
        return protecao;
    };
    let parada = Protecao {
        voltas: 0,
        ..protecao
    };
    if placa >= CORTE_TOTAL {
        return Protecao {
            teto_gpu: TETO_GPU_MINIMO,
            ..parada
        };
    }
    if placa >= PLACA_QUENTE || cpu >= CORTE_TOTAL {
        let teto_gpu = protecao
            .teto_gpu
            .saturating_sub(DEGRAU_GPU)
            .max(TETO_GPU_MINIMO);
        return Protecao { teto_gpu, ..parada };
    }
    if placa > CORTE_FRIO || protecao.teto_gpu >= TETO_GPU_MAXIMO {
        return parada;
    }
    let voltas = protecao.voltas.saturating_add(1);
    if voltas < VOLTAS_POR_DEGRAU {
        return Protecao { voltas, ..protecao };
    }
    let teto_gpu = protecao
        .teto_gpu
        .saturating_add(DEGRAU_GPU)
        .min(TETO_GPU_MAXIMO);
    Protecao { teto_gpu, ..parada }
}

/// Corte de proteção: devolve o novo estado e o limite de watts do processador.
pub(crate) fn proteger(
    anterior: Protecao,
    watts: u32,
    temperaturas: Option<Temperaturas>,
) -> (Protecao, u32) {
    let ajustada = ajustar_placa(anterior, temperaturas);
    let maior = temperaturas.map(Temperaturas::maior);
    if !anterior.ligada && maior.is_none_or(|graus| graus < CORTE_LIGA) {
        return (ajustada, watts);
    }
    let cortada = Protecao {
        ligada: true,
        frias: 0,
        ..ajustada
    };
    match maior {
        Some(CORTE_TOTAL..) => (cortada, WATTS_MINIMOS),
        Some(CORTE_LIGA..) => (cortada, watts.saturating_sub(5).max(WATTS_MINIMOS)),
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
    pub(crate) pico: u32,
    pub(crate) teto_gpu: u32,
    pub(crate) corte: bool,
}

#[derive(Debug)]
pub(crate) struct Termico {
    pub(crate) limites: Limites,
    boost: u8,
    watts: u32,
    folga: u32,
    falhas: u8,
    modo_anterior: Option<Modo>,
    zerar_boost: bool,
    protecao: Protecao,
}

impl Default for Termico {
    fn default() -> Self {
        Self {
            limites: Limites::default(),
            boost: 0,
            watts: WATTS_INICIAIS,
            folga: 0,
            falhas: 0,
            modo_anterior: None,
            zerar_boost: false,
            protecao: Protecao::default(),
        }
    }
}

impl Termico {
    pub(crate) fn passo(
        &mut self,
        modo: Modo,
        curva: Curva,
        temperaturas: Option<Temperaturas>,
    ) -> Alvo {
        if modo == Modo::Silencio && self.modo_anterior != Some(Modo::Silencio) {
            self.zerar_boost = true;
        }
        self.modo_anterior = Some(modo);
        self.falhas = if temperaturas.is_some() {
            0
        } else {
            self.falhas.saturating_add(1)
        };
        (self.protecao, self.watts) = proteger(self.protecao, self.watts, temperaturas);
        self.folga = temperaturas
            .filter(|_| !self.protecao.ligada)
            .map_or(0, |t| folga_do_pico(t.cpu));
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
            Modo::Max => self.manual(u8::MAX, self.limites.watts_max(), temperaturas),
            Modo::Auto => {
                let boost = temperaturas.map_or(self.boost, |t| {
                    passo_boost(self.boost, curva.boost(t.maior()))
                });
                self.manual(boost, self.limites.watts_auto(), temperaturas)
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
            pico: watts.saturating_add(self.folga),
            teto_gpu,
            corte: ligada,
        }
    }

    fn manual(&mut self, boost: u8, teto: u32, temperaturas: Option<Temperaturas>) -> Alvo {
        self.boost = boost;
        if let Some(t) = temperaturas {
            self.watts = passo_watts(self.watts, t.cpu, teto);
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
            placa: graus,
        }
    }

    const fn so_processador(cpu: u32) -> Temperaturas {
        Temperaturas { cpu, placa: 75 }
    }

    fn repetir(protecao: Protecao, graus: u32, voltas: u8) -> Protecao {
        (0..voltas).fold(protecao, |p, _| {
            proteger(p, 40, Some(temperaturas(graus))).0
        })
    }

    #[test]
    fn auto_segue_a_curva_recebida() {
        let boost = |curva| {
            Termico::default()
                .passo(Modo::Auto, curva, Some(temperaturas(60)))
                .boost
        };
        assert_eq!(boost(Curva::padrao()), Some(60));
        assert_eq!(boost(Curva::silenciosa()), Some(15));
    }

    #[test]
    fn corte_de_95_vale_com_qualquer_curva() {
        let alvo =
            Termico::default().passo(Modo::Auto, Curva::silenciosa(), Some(temperaturas(95)));
        assert_eq!((alvo.boost, alvo.corte), (Some(255), true));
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
        assert_eq!(passo_watts(45, 91, 55), 43);
        assert_eq!(passo_watts(45, 94, 55), 43);
        assert_eq!(passo_watts(45, 85, 55), 45);
        assert_eq!(passo_watts(45, 90, 55), 45);
        assert_eq!(passo_watts(45, 84, 55), 46);
        assert_eq!(passo_watts(55, 40, 55), 55);
        assert_eq!(passo_watts(31, 99, 55), 30);
        assert_eq!(passo_watts(70, 60, 55), 55);
    }

    #[test]
    fn so_o_g_mode_passa_de_55_watts() {
        let depois = |modo| {
            let mut termico = Termico::default();
            for _ in 0..60 {
                termico.passo(modo, Curva::padrao(), Some(temperaturas(70)));
            }
            termico
                .passo(modo, Curva::padrao(), Some(temperaturas(70)))
                .watts
        };
        assert_eq!(depois(Modo::Max), 70);
        assert_eq!(depois(Modo::Auto), 55);
        assert_eq!(depois(Modo::Silencio), 30);
    }

    #[test]
    fn pico_encolhe_com_o_calor_e_some_no_corte() {
        let folga = |cpu| {
            let alvo =
                Termico::default().passo(Modo::Max, Curva::padrao(), Some(so_processador(cpu)));
            alvo.pico.checked_sub(alvo.watts)
        };
        assert_eq!(folga(60), Some(30));
        assert_eq!(folga(76), Some(14));
        assert_eq!(folga(90), Some(0));
        assert_eq!(folga(95), Some(0));
        let mut termico = Termico::default();
        termico.passo(Modo::Max, Curva::padrao(), Some(so_processador(95)));
        let esfriando = termico.passo(Modo::Max, Curva::padrao(), Some(so_processador(60)));
        assert_eq!((esfriando.corte, esfriando.pico), (true, esfriando.watts));
    }

    #[test]
    fn sem_temperatura_nao_ha_folga_de_pico() {
        let alvo = Termico::default().passo(Modo::Max, Curva::padrao(), None);
        assert_eq!(alvo.pico, alvo.watts);
    }

    #[test]
    fn corte_entra_em_95() {
        let (quase, watts) = proteger(Protecao::default(), 45, Some(so_processador(94)));
        assert!(!quase.ligada);
        assert_eq!(watts, 45);
        let (cortada, watts) = proteger(quase, watts, Some(temperaturas(95)));
        assert!(cortada.ligada);
        assert_eq!((cortada.teto_gpu, watts), (1950, 40));
        assert_eq!(repetir(cortada, 96, 20).teto_gpu, 900);
    }

    #[test]
    fn corte_vai_direto_ao_piso_em_98() {
        let (cortada, watts) = proteger(Protecao::default(), 55, Some(temperaturas(98)));
        assert!(cortada.ligada);
        assert_eq!((cortada.teto_gpu, watts), (900, 30));
    }

    #[test]
    fn corte_mantem_entre_86_e_94_e_so_sai_apos_10_voltas_frias() {
        let cortada = proteger(Protecao::default(), 45, Some(temperaturas(95))).0;
        for graus in [86, 90, 94] {
            let (mantida, watts) = proteger(cortada, 40, Some(so_processador(graus)));
            assert_eq!((mantida.ligada, mantida.teto_gpu, watts), (true, 1950, 40));
        }
        let quase = repetir(cortada, 85, 9);
        assert!(quase.ligada);
        let interrompida = repetir(proteger(quase, 40, Some(temperaturas(86))).0, 85, 9);
        assert!(interrompida.ligada);
        assert!(!repetir(cortada, 85, 10).ligada);
    }

    #[test]
    fn placa_volta_em_degraus_sem_passar_de_2100() {
        let solta = repetir(
            proteger(Protecao::default(), 45, Some(temperaturas(98))).0,
            60,
            10,
        );
        assert_eq!((solta.ligada, solta.teto_gpu), (false, 1200));
        assert_eq!(repetir(solta, 60, 4).teto_gpu, 1200);
        assert_eq!(repetir(solta, 60, 5).teto_gpu, 1350);
        assert_eq!(repetir(solta, 60, 200).teto_gpu, 2100);
    }

    #[test]
    fn processador_quente_nao_freia_a_placa_antes_de_98() {
        let (cortada, watts) = proteger(Protecao::default(), 55, Some(so_processador(97)));
        assert_eq!((cortada.ligada, cortada.teto_gpu, watts), (true, 2100, 50));
        let (cortada, watts) = proteger(cortada, watts, Some(so_processador(98)));
        assert_eq!((cortada.teto_gpu, watts), (1950, 30));
    }

    #[test]
    fn placa_quente_freia_sozinha_a_partir_de_87() {
        let placa = |placa| Some(Temperaturas { cpu: 70, placa });
        let morna = proteger(Protecao::default(), 55, placa(86)).0;
        assert_eq!((morna.ligada, morna.teto_gpu), (false, 2100));
        let (quente, watts) = proteger(morna, 55, placa(87));
        assert_eq!((quente.ligada, quente.teto_gpu, watts), (false, 1950, 55));
        let parada = (0..20).fold(quente, |p, _| proteger(p, 55, placa(86)).0);
        assert_eq!(parada.teto_gpu, 1950);
    }

    #[test]
    fn sem_temperatura_o_teto_da_placa_nao_muda() {
        let quente = proteger(Protecao::default(), 55, Some(temperaturas(95))).0;
        assert_eq!(proteger(quente, 50, None).0.teto_gpu, 1950);
    }

    #[test]
    fn silencio_zera_o_boost_uma_vez() {
        let curva = Curva::padrao();
        let mut termico = Termico::default();
        termico.passo(Modo::Max, curva, Some(temperaturas(60)));
        assert_eq!(
            termico
                .passo(Modo::Silencio, curva, Some(temperaturas(60)))
                .boost,
            Some(0)
        );
        termico.boost_escrito(Some(0));
        assert_eq!(
            termico
                .passo(Modo::Silencio, curva, Some(temperaturas(60)))
                .boost,
            None
        );
    }

    #[test]
    fn tres_voltas_sem_temperatura_ligam_a_emergencia() {
        let curva = Curva::padrao();
        let mut termico = Termico::default();
        termico.passo(Modo::Silencio, curva, None);
        termico.passo(Modo::Silencio, curva, None);
        let alvo = termico.passo(Modo::Silencio, curva, None);
        assert_eq!(
            (alvo.perfil, alvo.boost, alvo.watts),
            (PERFIL_MANUAL, Some(255), 30)
        );
        termico.boost_escrito(alvo.boost);
        assert_eq!(
            termico
                .passo(Modo::Silencio, curva, Some(temperaturas(60)))
                .boost,
            Some(0)
        );
    }
}
