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
            pontos => pontos.split(',').all(ponto_valido).then_some(Self::Livre),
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

fn ponto_valido(ponto: &str) -> bool {
    let Some((graus, reforco)) = ponto.split_once(':') else {
        return false;
    };
    graus.parse::<u8>().is_ok() && reforco.parse::<u8>().is_ok()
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
            "curva" => self.curva = Some(Curva::ler(valor)?),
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
mod tests {
    use super::{Cor, Curva, Faixa, Luz, Modo, Status, arredondar};

    #[test]
    fn status_completo() {
        let linha = "modo=auto cpu_c=67 gpu_c=53 cpu_rpm=4594 gpu_rpm=4716 boost=158 limite_w=51 \
                     cpu_mhz=4500 luz=espectro brilho=100 gpu_mhz=465 gpu_w=7 gpu_limite_w=45 \
                     corte=nao velocidade=lenta velocidades=1800,2500";
        let status = Status::ler(linha).unwrap();
        assert_eq!(status.modo, Some(Modo::Auto));
        assert_eq!(status.boost, Some(158));
        assert_eq!(status.luz, Some(Luz::Espectro));
        assert_eq!(status.corte, Some(false));
        assert_eq!(status.velocidade, Some(3000));
        assert_eq!(status.velocidades, Some(vec![1800, 2500]));
    }

    #[test]
    fn velocidade_em_ms_e_lista_vazia() {
        let status = Status::ler("modo=max velocidade=1800 velocidades=-").unwrap();
        assert_eq!(status.velocidade, Some(1800));
        assert_eq!(status.velocidades, Some(Vec::new()));
    }

    #[test]
    fn servico_antigo_sem_velocidades() {
        let status = Status::ler("modo=auto velocidade=media").unwrap();
        assert_eq!(status.velocidade, Some(1200));
        assert_eq!(status.velocidades, None);
    }

    #[test]
    fn velocidade_invalida() {
        assert!(Status::ler("modo=auto velocidade=100").is_err());
        assert!(Status::ler("modo=auto velocidades=1800,x").is_err());
    }

    #[test]
    fn le_a_curva() {
        assert_eq!(Curva::ler("padrao"), Some(Curva::Padrao));
        assert_eq!(Curva::ler("silenciosa"), Some(Curva::Silenciosa));
        assert_eq!(Curva::ler("50:0,65:40,86:255"), Some(Curva::Livre));
        for invalida in ["", "rapida", "50:0,", "50", "50:256", "x:0", "50:0;65:40"] {
            assert_eq!(Curva::ler(invalida), None, "{invalida}");
        }
        assert_eq!(Curva::Padrao.comando(), Some("curva padrao"));
        assert_eq!(Curva::Silenciosa.comando(), Some("curva silenciosa"));
        assert_eq!(Curva::Livre.comando(), None);
    }

    #[test]
    fn curva_do_status() {
        let livre = Status::ler("modo=auto curva=50:0,65:40,86:255").unwrap();
        assert_eq!(livre.curva, Some(Curva::Livre));
        let pronta = Status::ler("modo=auto curva=silenciosa").unwrap();
        assert_eq!(pronta.curva, Some(Curva::Silenciosa));
        assert_eq!(Status::ler("modo=auto").unwrap().curva, None);
        assert!(Status::ler("modo=auto curva=xyz").is_err());
    }

    #[test]
    fn perfil_e_perfis_do_status() {
        let status = Status::ler("modo=auto perfil=noite perfis=jogo,noite").unwrap();
        assert_eq!(status.perfil.as_deref(), Some("noite"));
        assert_eq!(
            status.perfis,
            Some(vec!["jogo".to_owned(), "noite".to_owned()])
        );
    }

    #[test]
    fn sem_perfil_atual_e_sem_perfis_gravados() {
        let status = Status::ler("modo=auto perfil=- perfis=-").unwrap();
        assert_eq!(status.perfil, None);
        assert_eq!(status.perfis, Some(Vec::new()));
    }

    #[test]
    fn servico_antigo_sem_perfis() {
        let status = Status::ler("modo=auto cpu_c=60").unwrap();
        assert_eq!(status.perfil, None);
        assert_eq!(status.perfis, None);
    }

    #[test]
    fn rotulo_do_modo_max() {
        assert_eq!(Modo::Max.rotulo(), "G-Mode");
        assert_eq!(Modo::Max.palavra(), "max");
    }

    #[test]
    fn status_com_traco() {
        let status = Status::ler("modo=max cpu_c=- luz=- corte=sim").unwrap();
        assert_eq!(status.modo, Some(Modo::Max));
        assert_eq!(status.cpu_c, None);
        assert_eq!(status.luz, None);
        assert_eq!(status.corte, Some(true));
    }

    #[test]
    fn status_invalido() {
        assert!(Status::ler("").is_err());
        assert!(Status::ler("erro: comando inválido").is_err());
        assert!(Status::ler("modo=auto cpu_c=quente").is_err());
        assert!(Status::ler("cpu_c=60").is_err());
    }

    #[test]
    fn hex() {
        assert_eq!(Cor::ler("#5cc8ff"), Some(Cor(0x005C_C8FF)));
        assert_eq!(Cor::ler("00FF00").unwrap().to_string(), "00FF00");
        assert_eq!(Cor::ler("5CC8F"), None);
        assert_eq!(Cor::ler("+5CC8F"), None);
        assert_eq!(Cor::de_canais(1.0, 0.0, 128.0 / 255.0), Cor(0x00FF_0080));
        assert_eq!(arredondar(99.6, 100), 100);
    }

    #[test]
    fn luz_ida_e_volta() {
        let zonas = Luz::ler("zonas:FF0000,00FF00,0000FF,FFFFFF").unwrap();
        assert_eq!(zonas.comando(), "luz zonas FF0000 00FF00 0000FF FFFFFF");
        assert_eq!(Luz::ler("zonas:FF0000"), None);
    }

    #[test]
    fn faixas() {
        assert_eq!(Faixa::de(84), Faixa::Normal);
        assert_eq!(Faixa::de(85), Faixa::Quente);
        assert_eq!(Faixa::de(92), Faixa::Quente);
        assert_eq!(Faixa::de(93), Faixa::Critica);
    }
}
