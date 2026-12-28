use anyhow::{Context, Result, bail};

use crate::comando::Modo;

const WATTS: (u32, u32) = (30, 130);
const FREQUENCIA: (u32, u32) = (50, 100);

/// Até onde o processador pode ir em um modo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Limite {
    watts: u32,
    /// Em % da frequência máxima de cada núcleo.
    frequencia: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ajuste {
    Watts(u32),
    Frequencia(u32),
}

/// Tetos escolhidos para o Auto e o G-Mode. O corte por temperatura continua acima deles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limites {
    auto: Limite,
    max: Limite,
}

impl Default for Limites {
    fn default() -> Self {
        Self {
            auto: Limite {
                watts: 55,
                frequencia: 100,
            },
            max: Limite {
                watts: 70,
                frequencia: 100,
            },
        }
    }
}

fn na_faixa(texto: &str, (menor, maior): (u32, u32), unidade: &str) -> Result<u32> {
    Some(texto)
        .filter(|valor| valor.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|valor| valor.parse().ok())
        .filter(|valor| (menor..=maior).contains(valor))
        .with_context(|| format!("limite inválido: {texto} (use {menor} a {maior} {unidade})"))
}

impl Ajuste {
    pub(crate) fn watts(texto: &str) -> Result<Self> {
        na_faixa(texto, WATTS, "W").map(Self::Watts)
    }

    pub(crate) fn frequencia(texto: &str) -> Result<Self> {
        na_faixa(texto, FREQUENCIA, "%").map(Self::Frequencia)
    }
}

impl Limite {
    const fn com(self, ajuste: Ajuste) -> Self {
        match ajuste {
            Ajuste::Watts(watts) => Self { watts, ..self },
            Ajuste::Frequencia(frequencia) => Self { frequencia, ..self },
        }
    }
}

impl Limites {
    pub(crate) fn com(self, modo: Modo, ajuste: Ajuste) -> Result<Self> {
        Ok(match modo {
            Modo::Auto => Self {
                auto: self.auto.com(ajuste),
                ..self
            },
            Modo::Max => Self {
                max: self.max.com(ajuste),
                ..self
            },
            Modo::Silencio => bail!("o modo silencio não tem limite ajustável (use auto ou max)"),
        })
    }

    pub(crate) const fn watts_auto(self) -> u32 {
        self.auto.watts
    }

    pub(crate) const fn watts_max(self) -> u32 {
        self.max.watts
    }

    /// `None` no Silêncio, em que o serviço não mexe na frequência.
    pub(crate) const fn frequencia(self, modo: Modo) -> Option<u32> {
        match modo {
            Modo::Auto => Some(self.auto.frequencia),
            Modo::Max => Some(self.max.frequencia),
            Modo::Silencio => None,
        }
    }

    pub(crate) fn campos(self, separador: &str) -> String {
        [
            ("limite_auto", self.auto.watts),
            ("limite_max", self.max.watts),
            ("frequencia_auto", self.auto.frequencia),
            ("frequencia_max", self.max.frequencia),
        ]
        .map(|(nome, valor)| format!("{nome}={valor}"))
        .join(separador)
    }

    /// Campo ausente ou estragado fica com o valor padrão.
    pub(crate) fn ler<'a>(campo: impl Fn(&str) -> Result<&'a str>) -> Self {
        let padrao = Self::default();
        let ler = |nome, faixa, reserva| {
            campo(nome)
                .and_then(|texto| na_faixa(texto, faixa, ""))
                .unwrap_or(reserva)
        };
        Self {
            auto: Limite {
                watts: ler("limite_auto", WATTS, padrao.auto.watts),
                frequencia: ler("frequencia_auto", FREQUENCIA, padrao.auto.frequencia),
            },
            max: Limite {
                watts: ler("limite_max", WATTS, padrao.max.watts),
                frequencia: ler("frequencia_max", FREQUENCIA, padrao.max.frequencia),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comando::{Comando, Estado};

    fn aplicar(estado: Estado, linha: &str) -> Result<Estado> {
        estado.com(Comando::ler(linha)?)
    }

    #[test]
    fn muda_so_o_modo_pedido_e_sobrevive_ao_reinicio() {
        let estado = aplicar(Estado::default(), "limite max 85").unwrap();
        let estado = aplicar(estado, "frequencia auto 87").unwrap();
        assert_eq!(
            estado.limites.campos(" "),
            "limite_auto=55 limite_max=85 frequencia_auto=87 frequencia_max=100"
        );
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
    }

    #[test]
    fn recusa_fora_da_faixa_e_silencio() {
        for linha in [
            "limite max 29",
            "limite max 131",
            "limite max +85",
            "limite 85",
            "limite silencio 40",
            "limite alternar 40",
            "frequencia auto 49",
            "frequencia auto 101",
            "frequencia silencio 80",
        ] {
            assert!(aplicar(Estado::default(), linha).is_err(), "{linha}");
        }
    }

    #[test]
    fn estado_antigo_ou_estragado_usa_o_padrao() {
        let gravado = Estado::default().gravar();
        let antigo = gravado
            .lines()
            .filter(|linha| !linha.starts_with("limite_") && !linha.starts_with("frequencia_"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(Estado::ler(&antigo).unwrap(), Estado::default());
        let estragado = gravado.replace("limite_max=70", "limite_max=900");
        assert_eq!(Estado::ler(&estragado).unwrap(), Estado::default());
    }
}
