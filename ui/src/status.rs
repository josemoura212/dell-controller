use std::fmt;

use crate::{perfil, velocidade};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Curva {
    Padrao,
    Silenciosa,
    Livre,
}

impl Curva {
    pub(crate) const PRONTAS: [Self; 2] = [Self::Padrao, Self::Silenciosa];

    pub(crate) fn ler(texto: &str) -> Option<Self> {
        match texto {
            "padrao" => Some(Self::Padrao),
            "silenciosa" => Some(Self::Silenciosa),
            pontos => ler_pontos(pontos).map(|_| Self::Livre),
        }
    }

    pub(crate) const fn comando(self) -> Option<&'static str> {
        match self {
            Self::Padrao => Some("curva padrao"),
            Self::Silenciosa => Some("curva silenciosa"),
            Self::Livre => None,
        }
    }

    pub(crate) const fn rotulo(self) -> &'static str {
        match self {
            Self::Padrao => "Padrão",
            Self::Silenciosa => "Silenciosa",
            Self::Livre => "Livre",
        }
    }
}

pub(crate) fn ler_pontos(texto: &str) -> Option<Vec<(u8, u8)>> {
    texto.split(',').map(ler_ponto).collect()
}

fn ler_ponto(ponto: &str) -> Option<(u8, u8)> {
    let (graus, reforco) = ponto.split_once(':')?;
    Some((graus.parse().ok()?, reforco.parse().ok()?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modo {
    Silencio,
    Auto,
    Max,
}

impl Modo {
    pub(crate) const TODOS: [Self; 3] = [Self::Silencio, Self::Auto, Self::Max];

    pub(crate) const fn palavra(self) -> &'static str {
        match self {
            Self::Silencio => "silencio",
            Self::Auto => "auto",
            Self::Max => "max",
        }
    }

    pub(crate) const fn rotulo(self) -> &'static str {
        match self {
            Self::Silencio => "Silêncio",
            Self::Auto => "Auto",
            Self::Max => "G-Mode",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cor(pub(crate) u32);

impl Cor {
    pub(crate) fn ler(texto: &str) -> Option<Self> {
        let digitos = texto.strip_prefix('#').unwrap_or(texto);
        if digitos.len() != 6 || !digitos.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digitos, 16).ok().map(Self)
    }

    /// Canais de 0.0 a 1.0.
    pub(crate) fn de_canais(vermelho: f32, verde: f32, azul: f32) -> Self {
        let canal = |v: f32| arredondar(v * 255.0, u8::MAX);
        Self(u32::from_be_bytes([
            0,
            canal(vermelho),
            canal(verde),
            canal(azul),
        ]))
    }
}

impl fmt::Display for Cor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:06X}", self.0)
    }
}

pub(crate) fn arredondar(valor: f32, teto: u8) -> u8 {
    (0..teto)
        .find(|&n| f32::from(n) + 0.5 >= valor)
        .unwrap_or(teto)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Efeito {
    Fixa,
    Zonas,
    Respirar,
    Espectro,
    Arcoiris,
    Apagada,
}

impl Efeito {
    pub(crate) const TODOS: [Self; 6] = [
        Self::Fixa,
        Self::Zonas,
        Self::Respirar,
        Self::Espectro,
        Self::Arcoiris,
        Self::Apagada,
    ];

    pub(crate) const fn rotulo(self) -> &'static str {
        match self {
            Self::Fixa => "Fixa",
            Self::Zonas => "Zonas",
            Self::Respirar => "Respirar",
            Self::Espectro => "Espectro",
            Self::Arcoiris => "Arco-íris",
            Self::Apagada => "Apagada",
        }
    }

    pub(crate) const fn usa_cor(self) -> bool {
        matches!(self, Self::Fixa | Self::Zonas | Self::Respirar)
    }

    pub(crate) const fn usa_velocidade(self) -> bool {
        matches!(self, Self::Respirar | Self::Espectro | Self::Arcoiris)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Luz {
    Fixa(Cor),
    Zonas([Cor; 4]),
    Respirar(Cor),
    Espectro,
    Arcoiris,
    Apagada,
}

impl Luz {
    pub(crate) fn ler(texto: &str) -> Option<Self> {
        match texto.split_once(':') {
            Some(("fixa", cor)) => Cor::ler(cor).map(Self::Fixa),
            Some(("respirar", cor)) => Cor::ler(cor).map(Self::Respirar),
            Some(("zonas", lista)) => {
                let cores: Option<Vec<Cor>> = lista.split(',').map(Cor::ler).collect();
                <[Cor; 4]>::try_from(cores?).ok().map(Self::Zonas)
            }
            Some(_) => None,
            None => match texto {
                "espectro" => Some(Self::Espectro),
                "arcoiris" => Some(Self::Arcoiris),
                "apagada" => Some(Self::Apagada),
                _ => None,
            },
        }
    }

    pub(crate) const fn montar(efeito: Efeito, cores: [Cor; 4], ativa: Cor) -> Self {
        match efeito {
            Efeito::Fixa => Self::Fixa(ativa),
            Efeito::Zonas => Self::Zonas(cores),
            Efeito::Respirar => Self::Respirar(ativa),
            Efeito::Espectro => Self::Espectro,
            Efeito::Arcoiris => Self::Arcoiris,
            Efeito::Apagada => Self::Apagada,
        }
    }

    pub(crate) const fn efeito(self) -> Efeito {
        match self {
            Self::Fixa(_) => Efeito::Fixa,
            Self::Zonas(_) => Efeito::Zonas,
            Self::Respirar(_) => Efeito::Respirar,
            Self::Espectro => Efeito::Espectro,
            Self::Arcoiris => Efeito::Arcoiris,
            Self::Apagada => Efeito::Apagada,
        }
    }

    pub(crate) const fn cores(self) -> Option<[Cor; 4]> {
        match self {
            Self::Fixa(cor) | Self::Respirar(cor) => Some([cor; 4]),
            Self::Zonas(cores) => Some(cores),
            Self::Espectro | Self::Arcoiris | Self::Apagada => None,
        }
    }

    pub(crate) fn comando(self) -> String {
        match self {
            Self::Fixa(cor) => format!("luz fixa {cor}"),
            Self::Zonas([a, b, c, d]) => format!("luz zonas {a} {b} {c} {d}"),
            Self::Respirar(cor) => format!("luz respirar {cor}"),
            Self::Espectro => "luz espectro".to_owned(),
            Self::Arcoiris => "luz arcoiris".to_owned(),
            Self::Apagada => "luz apagada".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Faixa {
    Normal,
    Quente,
    Critica,
}

impl Faixa {
    pub(crate) const fn de(graus: u16) -> Self {
        match graus {
            93.. => Self::Critica,
            85.. => Self::Quente,
            _ => Self::Normal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tom {
    Aviso,
    Critico,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) modo: Option<Modo>,
    pub(crate) cpu_c: Option<u16>,
    pub(crate) gpu_c: Option<u16>,
    pub(crate) cpu_rpm: Option<u32>,
    pub(crate) gpu_rpm: Option<u32>,
    pub(crate) boost: Option<u8>,
    pub(crate) limite_w: Option<u16>,
    pub(crate) cpu_mhz: Option<u32>,
    pub(crate) luz: Option<Luz>,
    pub(crate) brilho: Option<u8>,
    pub(crate) gpu_mhz: Option<u32>,
    pub(crate) gpu_w: Option<u32>,
    pub(crate) gpu_limite_w: Option<u16>,
    pub(crate) corte: Option<bool>,
    pub(crate) velocidade: Option<u16>,
    pub(crate) velocidades: Option<Vec<u16>>,
    pub(crate) curva: Option<Curva>,
    pub(crate) pontos_livres: Option<Vec<(u8, u8)>>,
    pub(crate) perfil: Option<String>,
    pub(crate) perfis: Option<Vec<String>>,
}

impl Status {
    pub(crate) fn ler(linha: &str) -> Result<Self, String> {
        let mut status = Self::default();
        let mut tem_modo = false;
        for par in linha.split_whitespace() {
            let (chave, valor) = par
                .split_once('=')
                .ok_or_else(|| format!("resposta inválida: {linha}"))?;
            tem_modo |= chave == "modo";
            if valor != "-" || matches!(chave, "velocidades" | "perfis") {
                status
                    .guardar(chave, valor)
                    .ok_or_else(|| format!("valor inválido em {par}"))?;
            }
        }
        if tem_modo {
            Ok(status)
        } else {
            Err(format!("resposta sem modo: {linha}"))
        }
    }

    fn guardar(&mut self, chave: &str, valor: &str) -> Option<()> {
        match chave {
            "modo" => {
                self.modo = Some(Modo::TODOS.into_iter().find(|m| m.palavra() == valor)?);
            }
            "cpu_c" => self.cpu_c = Some(valor.parse().ok()?),
            "gpu_c" => self.gpu_c = Some(valor.parse().ok()?),
            "cpu_rpm" => self.cpu_rpm = Some(valor.parse().ok()?),
            "gpu_rpm" => self.gpu_rpm = Some(valor.parse().ok()?),
            "boost" => self.boost = Some(valor.parse().ok()?),
            "limite_w" => self.limite_w = Some(valor.parse().ok()?),
            "cpu_mhz" => self.cpu_mhz = Some(valor.parse().ok()?),
            "luz" => self.luz = Some(Luz::ler(valor)?),
            "brilho" => self.brilho = Some(valor.parse().ok()?),
            "gpu_mhz" => self.gpu_mhz = Some(valor.parse().ok()?),
            "gpu_w" => self.gpu_w = Some(valor.parse().ok()?),
            "gpu_limite_w" => self.gpu_limite_w = Some(valor.parse().ok()?),
            "corte" => {
                self.corte = Some(match valor {
                    "sim" => true,
                    "nao" => false,
                    _ => return None,
                });
            }
            "velocidade" => self.velocidade = Some(velocidade::ler(valor)?),
            "velocidades" => self.velocidades = Some(velocidade::ler_lista(valor)?),
            "curva" => {
                self.curva = Some(Curva::ler(valor)?);
                self.pontos_livres = ler_pontos(valor);
            }
            "perfil" => self.perfil = Some(valor.to_owned()),
            "perfis" => self.perfis = Some(perfil::ler_lista(valor)),
            _ => {}
        }
        Some(())
    }

    pub(crate) fn alerta(&self) -> Option<(String, Tom)> {
        if self.corte == Some(true) {
            let texto = "Proteção de calor: processador e placa limitados";
            return Some((texto.to_owned(), Tom::Critico));
        }
        self.alerta_de_temperatura().or_else(|| {
            let texto = "LEDs apagados — escolha um modo ou suba o brilho";
            (self.luz == Some(Luz::Apagada)).then(|| (texto.to_owned(), Tom::Aviso))
        })
    }

    fn alerta_de_temperatura(&self) -> Option<(String, Tom)> {
        let (graus, peca) = [(self.cpu_c, "CPU"), (self.gpu_c, "GPU")]
            .into_iter()
            .filter_map(|(graus, peca)| Some((graus?, peca)))
            .max_by_key(|&(graus, _)| graus)?;
        match Faixa::de(graus) {
            Faixa::Normal => None,
            Faixa::Quente => Some((format!("{peca} quente ({graus} °C)"), Tom::Aviso)),
            Faixa::Critica => {
                let ventoinhas = if self.boost == Some(u8::MAX) {
                    " — ventoinhas no máximo"
                } else {
                    ""
                };
                let texto = format!("Temperatura crítica ({graus} °C){ventoinhas}");
                Some((texto, Tom::Critico))
            }
        }
    }
}

#[cfg(test)]
mod tests;
