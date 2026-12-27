use std::fmt;

use anyhow::{Context, Result, bail};

type Ponto = (u8, u8);

const MIN_PONTOS: usize = 2;
const MAX_PONTOS: usize = 6;
const TEMPERATURA_MINIMA: u8 = 30;
const TEMPERATURA_MAXIMA: u8 = 86;
const PADRAO: [Ponto; 5] = [(50, 0), (60, 60), (70, 130), (80, 210), (86, 255)];
const SILENCIOSA: [Ponto; 5] = [(55, 0), (65, 30), (75, 90), (82, 190), (86, 255)];
const PISOS: [Ponto; 3] = [(75, 60), (80, 150), (86, 255)];

fn piso(graus: u32) -> u8 {
    PISOS
        .iter()
        .rev()
        .find(|(a_partir, _)| graus >= u32::from(*a_partir))
        .map_or(0, |(_, minimo)| *minimo)
}

fn ler_ponto(texto: &str, anterior: Option<Ponto>) -> Result<Ponto> {
    let (graus, boost) = texto
        .split_once(':')
        .context("use temperatura:reforço, por exemplo 60:60")?;
    let graus = graus
        .parse::<u8>()
        .ok()
        .filter(|valor| (TEMPERATURA_MINIMA..=TEMPERATURA_MAXIMA).contains(valor))
        .with_context(|| {
            format!(
                "temperatura inválida: {graus} (use {TEMPERATURA_MINIMA} a {TEMPERATURA_MAXIMA} °C)"
            )
        })?;
    let boost = boost
        .parse::<u8>()
        .ok()
        .with_context(|| format!("reforço inválido: {boost} (use 0 a 255)"))?;
    if let Some((graus_antes, boost_antes)) = anterior {
        if graus <= graus_antes {
            bail!("a temperatura precisa ser maior que a do ponto anterior ({graus_antes} °C)");
        }
        if boost < boost_antes {
            bail!("o reforço não pode ser menor que o do ponto anterior ({boost_antes})");
        }
    }
    Ok((graus, boost))
}

/// Os pontos além de `total` ficam sempre zerados, para a igualdade derivada comparar só os usados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Curva {
    pontos: [Ponto; MAX_PONTOS],
    total: usize,
}

impl Default for Curva {
    fn default() -> Self {
        Self::padrao()
    }
}

impl Curva {
    fn de_pontos(lista: &[Ponto]) -> Self {
        let mut pontos = [(0, 0); MAX_PONTOS];
        for (vaga, ponto) in pontos.iter_mut().zip(lista) {
            *vaga = *ponto;
        }
        Self {
            pontos,
            total: lista.len().min(MAX_PONTOS),
        }
    }

    pub(crate) fn padrao() -> Self {
        Self::de_pontos(&PADRAO)
    }

    pub(crate) fn silenciosa() -> Self {
        Self::de_pontos(&SILENCIOSA)
    }

    fn pontos(&self) -> &[Ponto] {
        self.pontos.get(..self.total).unwrap_or_default()
    }

    pub(crate) fn ler(partes: &[&str]) -> Result<Self> {
        match partes {
            ["padrao"] => Ok(Self::padrao()),
            ["silenciosa"] => Ok(Self::silenciosa()),
            _ => Self::livre(partes),
        }
    }

    /// A forma do arquivo e do status: os mesmos pontos, separados por vírgula.
    pub(crate) fn ler_gravada(texto: &str) -> Result<Self> {
        Self::ler(&texto.split(',').collect::<Vec<_>>())
    }

    fn livre(partes: &[&str]) -> Result<Self> {
        if !(MIN_PONTOS..=MAX_PONTOS).contains(&partes.len()) {
            bail!(
                "a curva precisa de {MIN_PONTOS} a {MAX_PONTOS} pontos, vieram {}",
                partes.len()
            );
        }
        let mut pontos: Vec<Ponto> = Vec::new();
        for (indice, texto) in partes.iter().enumerate() {
            let anterior = pontos.last().copied();
            let ponto = ler_ponto(texto, anterior)
                .with_context(|| format!("ponto {} ({texto})", indice.saturating_add(1)))?;
            pontos.push(ponto);
        }
        if let Some(&(graus, boost)) = pontos.last()
            && boost != u8::MAX
        {
            bail!(
                "ponto {} ({graus}:{boost}): o último ponto precisa ter reforço 255",
                pontos.len()
            );
        }
        let curva = Self::de_pontos(&pontos);
        curva.conferir_piso()?;
        Ok(curva)
    }

    fn conferir_piso(&self) -> Result<()> {
        for graus in 0..=u32::from(TEMPERATURA_MAXIMA) {
            let dado = self.boost(graus);
            let minimo = piso(graus);
            if dado < minimo {
                bail!(
                    "piso de segurança: com {graus} °C a curva dá reforço {dado} e o mínimo é {minimo}"
                );
            }
        }
        Ok(())
    }

    pub(crate) fn boost(&self, temperatura: u32) -> u8 {
        let pontos = self.pontos();
        for (&(t0, b0), &(t1, b1)) in pontos.iter().zip(pontos.iter().skip(1)) {
            let (t0, b0, t1, b1) = (u32::from(t0), u32::from(b0), u32::from(t1), u32::from(b1));
            if temperatura <= t1 {
                let avanco = temperatura
                    .saturating_sub(t0)
                    .saturating_mul(b1.saturating_sub(b0));
                let boost =
                    b0.saturating_add(avanco.checked_div(t1.saturating_sub(t0)).unwrap_or(0));
                return u8::try_from(boost).unwrap_or(u8::MAX);
            }
        }
        u8::MAX
    }
}

impl fmt::Display for Curva {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::padrao() {
            return f.write_str("padrao");
        }
        if *self == Self::silenciosa() {
            return f.write_str("silenciosa");
        }
        for (indice, (graus, boost)) in self.pontos().iter().enumerate() {
            if indice > 0 {
                f.write_str(",")?;
            }
            write!(f, "{graus}:{boost}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lida(texto: &str) -> Result<Curva> {
        Curva::ler(&texto.split_whitespace().collect::<Vec<_>>())
    }

    fn erro_de(texto: &str) -> String {
        format!("{:#}", lida(texto).unwrap_err())
    }

    fn de_hoje(temperatura: u32) -> u8 {
        const CURVA: [(u32, u32); 5] = [(50, 0), (60, 60), (70, 130), (80, 210), (86, 255)];
        for ((t0, b0), (t1, b1)) in CURVA.into_iter().zip(CURVA.into_iter().skip(1)) {
            if temperatura <= t1 {
                let avanco = temperatura
                    .saturating_sub(t0)
                    .saturating_mul(b1.saturating_sub(b0));
                let boost =
                    b0.saturating_add(avanco.checked_div(t1.saturating_sub(t0)).unwrap_or(0));
                return u8::try_from(boost).unwrap_or(u8::MAX);
            }
        }
        u8::MAX
    }

    #[test]
    fn le_as_prontas_e_a_livre() {
        assert_eq!(lida("padrao").unwrap(), Curva::padrao());
        assert_eq!(lida("silenciosa").unwrap(), Curva::silenciosa());
        let livre = lida("50:0 65:40 75:110 82:200 86:255").unwrap();
        assert_eq!(
            livre.pontos(),
            [(50, 0), (65, 40), (75, 110), (82, 200), (86, 255)]
        );
        assert_eq!(Curva::default(), Curva::padrao());
    }

    #[test]
    fn aceita_de_2_a_6_pontos() {
        assert_eq!(lida("50:0 86:255").unwrap().pontos().len(), 2);
        let seis = lida("30:0 40:10 50:20 60:30 70:40 86:255").unwrap();
        assert_eq!(seis.pontos().len(), 6);
    }

    #[test]
    fn recusa_cada_regra_de_validacao_dizendo_o_ponto() {
        let casos = [
            ("", "2 a 6 pontos"),
            ("86:255", "2 a 6 pontos"),
            ("30:0 40:0 50:0 60:0 70:0 80:0 86:255", "2 a 6 pontos"),
            ("padrao silenciosa", "ponto 1 (padrao)"),
            ("50 86:255", "ponto 1 (50)"),
            ("a:0 86:255", "ponto 1 (a:0): temperatura inválida"),
            ("29:0 86:255", "ponto 1 (29:0): temperatura inválida"),
            ("50:0 87:255", "ponto 2 (87:255): temperatura inválida"),
            ("50:0 300:255", "ponto 2 (300:255): temperatura inválida"),
            ("50:x 86:255", "ponto 1 (50:x): reforço inválido"),
            ("50:0 86:256", "ponto 2 (86:256): reforço inválido"),
            ("50:-1 86:255", "ponto 1 (50:-1): reforço inválido"),
            (
                "50:0 50:10 86:255",
                "ponto 2 (50:10): a temperatura precisa ser maior",
            ),
            (
                "60:0 50:10 86:255",
                "ponto 2 (50:10): a temperatura precisa ser maior",
            ),
            (
                "50:100 60:99 86:255",
                "ponto 2 (60:99): o reforço não pode ser menor",
            ),
            (
                "50:0 86:254",
                "ponto 2 (86:254): o último ponto precisa ter reforço 255",
            ),
        ];
        for (entrada, trecho) in casos {
            let erro = erro_de(entrada);
            assert!(erro.contains(trecho), "{entrada:?}: {erro}");
        }
    }

    #[test]
    fn piso_vale_por_degrau() {
        assert_eq!(
            [74, 75, 79, 80, 85, 86, 100].map(piso),
            [0, 60, 60, 150, 150, 255, 255]
        );
    }

    #[test]
    fn piso_recusa_a_curva_que_fura_cada_degrau() {
        let casos = [
            (
                "30:0 74:0 86:255",
                "com 75 °C a curva dá reforço 21 e o mínimo é 60",
            ),
            (
                "30:0 75:59 80:150 86:255",
                "com 75 °C a curva dá reforço 59 e o mínimo é 60",
            ),
            (
                "30:0 75:60 80:149 86:255",
                "com 80 °C a curva dá reforço 149 e o mínimo é 150",
            ),
        ];
        for (entrada, trecho) in casos {
            let erro = erro_de(entrada);
            assert!(erro.contains(trecho), "{entrada:?}: {erro}");
        }
    }

    #[test]
    fn piso_aceita_a_curva_no_limite() {
        let limite = lida("30:0 75:60 80:150 86:255").unwrap();
        assert_eq!(
            (limite.boost(75), limite.boost(80), limite.boost(86)),
            (60, 150, 255)
        );
    }

    #[test]
    fn as_duas_prontas_passam_no_piso_e_na_leitura_livre() {
        for pronta in [Curva::padrao(), Curva::silenciosa()] {
            pronta.conferir_piso().unwrap();
            let pontos: Vec<String> = pronta
                .pontos()
                .iter()
                .map(|(graus, boost)| format!("{graus}:{boost}"))
                .collect();
            assert_eq!(Curva::ler_gravada(&pontos.join(",")).unwrap(), pronta);
        }
    }

    #[test]
    fn padrao_interpola_como_antes() {
        let padrao = Curva::padrao();
        for graus in 0..=120 {
            assert_eq!(padrao.boost(graus), de_hoje(graus), "{graus}");
        }
        assert_eq!(
            [20, 50, 55, 70, 75, 86, 100].map(|graus| padrao.boost(graus)),
            [0, 0, 30, 130, 170, 255, 255]
        );
    }

    #[test]
    fn interpola_a_silenciosa_e_a_livre() {
        let silenciosa = Curva::silenciosa();
        assert_eq!(
            [30, 55, 60, 75, 80, 86, 100].map(|graus| silenciosa.boost(graus)),
            [0, 0, 15, 90, 161, 255, 255]
        );
        let livre = lida("50:10 65:40 75:110 82:200 86:255").unwrap();
        assert_eq!(
            [30, 50, 65, 70, 100].map(|graus| livre.boost(graus)),
            [10, 10, 40, 75, 255]
        );
    }

    #[test]
    fn grava_o_nome_da_pronta_ou_os_pontos() {
        assert_eq!(Curva::padrao().to_string(), "padrao");
        assert_eq!(Curva::silenciosa().to_string(), "silenciosa");
        let livre = lida("50:0 65:40 75:110 82:200 86:255").unwrap();
        assert_eq!(livre.to_string(), "50:0,65:40,75:110,82:200,86:255");
        assert_eq!(
            Curva::ler_gravada("50:0,65:40,75:110,82:200,86:255").unwrap(),
            livre
        );
        let igual_a_pronta = lida("55:0 65:30 75:90 82:190 86:255").unwrap();
        assert_eq!(igual_a_pronta.to_string(), "silenciosa");
        for curva in [Curva::padrao(), Curva::silenciosa(), livre] {
            assert_eq!(Curva::ler_gravada(&curva.to_string()).unwrap(), curva);
        }
    }

    #[test]
    fn gravada_estragada_ou_vazia_nao_vale() {
        for texto in [
            "",
            "-",
            "padrao,silenciosa",
            "50:0,86:254",
            "30:0,74:0,86:255",
            "50:0;86:255",
        ] {
            assert!(Curva::ler_gravada(texto).is_err(), "{texto:?}");
        }
    }
}
