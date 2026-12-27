use std::fmt;

use anyhow::{Context, Result, bail};

pub(crate) type Cor = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modo {
    Auto,
    Max,
    Silencio,
}

impl Modo {
    pub(crate) const fn nome(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Max => "max",
            Self::Silencio => "silencio",
        }
    }

    fn ler(texto: &str) -> Result<Self> {
        match texto {
            "auto" => Ok(Self::Auto),
            "max" => Ok(Self::Max),
            "silencio" => Ok(Self::Silencio),
            _ => bail!("modo inválido: {texto}"),
        }
    }
}

fn ler_cor(texto: &str) -> Result<Cor> {
    if texto.len() != 6 || !texto.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("cor inválida: {texto} (use RRGGBB)");
    }
    let [_, vermelho, verde, azul] = u32::from_str_radix(texto, 16)?.to_be_bytes();
    Ok([vermelho, verde, azul])
}

fn hex([vermelho, verde, azul]: Cor) -> String {
    format!("{vermelho:02X}{verde:02X}{azul:02X}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Luz {
    Fixa(Cor),
    Zonas([Cor; 4]),
    Respirar(Cor),
    Espectro,
    Arcoiris,
    Apagada,
}

impl Luz {
    fn de_partes(tipo: &str, cores: &[&str]) -> Result<Self> {
        Ok(match (tipo, cores) {
            ("fixa", [cor]) => Self::Fixa(ler_cor(cor)?),
            ("respirar", [cor]) => Self::Respirar(ler_cor(cor)?),
            ("zonas", [um, dois, tres, quatro]) => Self::Zonas([
                ler_cor(um)?,
                ler_cor(dois)?,
                ler_cor(tres)?,
                ler_cor(quatro)?,
            ]),
            ("espectro", []) => Self::Espectro,
            ("arcoiris", []) => Self::Arcoiris,
            ("apagada", []) => Self::Apagada,
            _ => bail!("luz inválida: {tipo}"),
        })
    }

    fn ler(texto: &str) -> Result<Self> {
        let (tipo, cores) = texto.split_once(':').map_or_else(
            || (texto, Vec::new()),
            |(tipo, cores)| (tipo, cores.split(',').collect()),
        );
        Self::de_partes(tipo, &cores)
    }
}

impl fmt::Display for Luz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fixa(cor) => write!(f, "fixa:{}", hex(*cor)),
            Self::Zonas(cores) => write!(f, "zonas:{}", cores.map(hex).join(",")),
            Self::Respirar(cor) => write!(f, "respirar:{}", hex(*cor)),
            Self::Espectro => f.write_str("espectro"),
            Self::Arcoiris => f.write_str("arcoiris"),
            Self::Apagada => f.write_str("apagada"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Velocidade {
    Lenta,
    Media,
    Rapida,
}

impl Velocidade {
    const fn nome(self) -> &'static str {
        match self {
            Self::Lenta => "lenta",
            Self::Media => "media",
            Self::Rapida => "rapida",
        }
    }

    fn ler(texto: &str) -> Result<Self> {
        match texto {
            "lenta" => Ok(Self::Lenta),
            "media" => Ok(Self::Media),
            "rapida" => Ok(Self::Rapida),
            _ => bail!("velocidade inválida: {texto} (use lenta, media ou rapida)"),
        }
    }

    /// Duração maior deixa o efeito mais lento.
    pub(crate) const fn duracao(self, media: u16) -> u16 {
        match self {
            Self::Lenta => media.saturating_mul(2),
            Self::Media => media,
            Self::Rapida => media / 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comando {
    Status,
    Modo(Modo),
    AlternarModo,
    Luz(Luz),
    AlternarLuz,
    Brilho(u8),
    Velocidade(Velocidade),
}

fn ler_brilho(texto: &str) -> Result<u8> {
    let brilho = texto.parse::<u8>().ok().filter(|valor| *valor <= 100);
    brilho.with_context(|| format!("brilho inválido: {texto} (use 0 a 100)"))
}

impl Comando {
    pub(crate) fn ler(linha: &str) -> Result<Self> {
        let partes: Vec<&str> = linha.split_whitespace().collect();
        Ok(match partes.as_slice() {
            ["status"] => Self::Status,
            ["modo", "alternar"] => Self::AlternarModo,
            ["modo", modo] => Self::Modo(Modo::ler(modo)?),
            ["luz", tipo, cores @ ..] => Self::Luz(Luz::de_partes(tipo, cores)?),
            ["brilho", valor] => Self::Brilho(ler_brilho(valor)?),
            ["velocidade", valor] => Self::Velocidade(Velocidade::ler(valor)?),
            _ => bail!("comando inválido: {}", linha.trim()),
        })
    }
}

/// O que o usuário escolheu e o serviço grava em disco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Estado {
    pub(crate) modo: Modo,
    /// `None` enquanto ninguém escolheu: o serviço não mexe na luz atual.
    pub(crate) luz: Option<Luz>,
    pub(crate) ultima_luz: Luz,
    pub(crate) brilho: Option<u8>,
    pub(crate) velocidade: Velocidade,
}

impl Default for Estado {
    fn default() -> Self {
        let branca = Luz::Fixa([255, 255, 255]);
        Self {
            modo: Modo::Auto,
            luz: None,
            ultima_luz: branca,
            brilho: None,
            velocidade: Velocidade::Media,
        }
    }
}

fn ou_traco<T: fmt::Display>(valor: Option<T>) -> String {
    valor.map_or_else(|| "-".to_owned(), |v| format!("{v}"))
}

impl Estado {
    pub(crate) fn com(self, comando: Comando) -> Self {
        match comando {
            Comando::Status => self,
            Comando::Modo(modo) => Self { modo, ..self },
            Comando::AlternarModo => {
                let modo = if self.modo == Modo::Auto {
                    Modo::Max
                } else {
                    Modo::Auto
                };
                Self { modo, ..self }
            }
            Comando::Luz(luz) => self.com_luz(luz),
            Comando::AlternarLuz if self.luz == Some(Luz::Apagada) => self.com_luz(self.ultima_luz),
            Comando::AlternarLuz => self.com_luz(Luz::Apagada),
            Comando::Brilho(brilho) => Self {
                brilho: Some(brilho),
                ..self
            },
            Comando::Velocidade(velocidade) => Self { velocidade, ..self },
        }
    }

    fn com_luz(self, luz: Luz) -> Self {
        let ultima_luz = if luz == Luz::Apagada {
            self.ultima_luz
        } else {
            luz
        };
        // Os efeitos deixam o teclado em 100%, então é esse o brilho se nenhum foi escolhido.
        let brilho = Some(self.brilho.unwrap_or(100));
        Self {
            luz: Some(luz),
            ultima_luz,
            brilho,
            ..self
        }
    }

    pub(crate) fn gravar(self) -> String {
        format!(
            "modo={}\nluz={}\nultima_luz={}\nbrilho={}\nvelocidade={}\n",
            self.modo.nome(),
            ou_traco(self.luz),
            self.ultima_luz,
            ou_traco(self.brilho),
            self.velocidade.nome()
        )
    }

    pub(crate) fn ler(texto: &str) -> Result<Self> {
        let campo = |nome: &str| {
            let valor = texto.lines().find_map(|linha| {
                linha
                    .split_once('=')
                    .filter(|(chave, _)| *chave == nome)
                    .map(|(_, valor)| valor)
            });
            valor.with_context(|| format!("campo {nome} ausente"))
        };
        let ultima_luz = Luz::ler(campo("ultima_luz")?)?;
        if ultima_luz == Luz::Apagada {
            bail!("ultima_luz não pode ser apagada");
        }
        let luz = Some(campo("luz")?).filter(|valor| *valor != "-");
        let brilho = Some(campo("brilho")?).filter(|valor| *valor != "-");
        Ok(Self {
            modo: Modo::ler(campo("modo")?)?,
            luz: luz.map(Luz::ler).transpose()?,
            ultima_luz,
            brilho: brilho.map(ler_brilho).transpose()?,
            // Ausente no estado gravado antes de existir velocidade.
            velocidade: campo("velocidade").map_or(Ok(Velocidade::Media), Velocidade::ler)?,
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Leitura {
    pub(crate) cpu_c: Option<u32>,
    pub(crate) gpu_c: Option<u32>,
    pub(crate) cpu_rpm: Option<u32>,
    pub(crate) gpu_rpm: Option<u32>,
    pub(crate) boost: Option<u32>,
    pub(crate) limite_w: Option<u32>,
    pub(crate) cpu_mhz: Option<u32>,
    pub(crate) gpu_mhz: Option<u32>,
    pub(crate) gpu_w: Option<u32>,
    pub(crate) gpu_limite_w: Option<u32>,
    pub(crate) corte: bool,
}

pub(crate) fn linha_status(estado: Estado, leitura: Leitura) -> String {
    format!(
        "modo={} cpu_c={} gpu_c={} cpu_rpm={} gpu_rpm={} boost={} limite_w={} cpu_mhz={} \
         luz={} brilho={} gpu_mhz={} gpu_w={} gpu_limite_w={} corte={} velocidade={}",
        estado.modo.nome(),
        ou_traco(leitura.cpu_c),
        ou_traco(leitura.gpu_c),
        ou_traco(leitura.cpu_rpm),
        ou_traco(leitura.gpu_rpm),
        ou_traco(leitura.boost),
        ou_traco(leitura.limite_w),
        ou_traco(leitura.cpu_mhz),
        ou_traco(estado.luz),
        ou_traco(estado.brilho),
        ou_traco(leitura.gpu_mhz),
        ou_traco(leitura.gpu_w),
        ou_traco(leitura.gpu_limite_w),
        if leitura.corte { "sim" } else { "nao" },
        estado.velocidade.nome()
    )
}

fn rotulo(chave: &str) -> (&str, &str) {
    match chave {
        "modo" => ("Modo", ""),
        "cpu_c" => ("Temperatura do processador", " °C"),
        "gpu_c" => ("Temperatura da placa", " °C"),
        "cpu_rpm" => ("Ventoinha do processador", " rpm"),
        "gpu_rpm" => ("Ventoinha da placa", " rpm"),
        "boost" => ("Reforço das ventoinhas (0 a 255)", ""),
        "limite_w" => ("Limite do processador", " W"),
        "cpu_mhz" => ("Frequência do processador", " MHz"),
        "luz" => ("Luz", ""),
        "brilho" => ("Brilho", "%"),
        "gpu_mhz" => ("Frequência da placa", " MHz"),
        "gpu_w" => ("Consumo da placa", " W"),
        "gpu_limite_w" => ("Limite da placa", " W"),
        "corte" => ("Corte de proteção", ""),
        "velocidade" => ("Velocidade dos efeitos", ""),
        outra => (outra, ""),
    }
}

pub(crate) fn legivel(linha: &str) -> String {
    let linhas = linha
        .split_whitespace()
        .filter_map(|par| par.split_once('='));
    let linhas = linhas.map(|(chave, valor)| {
        let (nome, unidade) = rotulo(chave);
        format!("{nome}: {valor}{unidade}")
    });
    linhas.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_cor() {
        assert_eq!(ler_cor("FF8000").unwrap(), [255, 128, 0]);
        assert_eq!(ler_cor("0a0b0c").unwrap(), [10, 11, 12]);
        for invalida in ["FF800", "FF80000", "GG0000", "+F0000", "#FF800"] {
            assert!(ler_cor(invalida).is_err(), "{invalida}");
        }
    }

    #[test]
    fn recusa_comando_invalido() {
        let invalidos = [
            "",
            "ligar",
            "modo turbo",
            "luz",
            "luz zonas FF0000",
            "luz fixa vermelho",
            "brilho 101",
            "brilho -1",
            "velocidade 3",
        ];
        for linha in invalidos {
            assert!(Comando::ler(linha).is_err(), "{linha}");
        }
    }

    #[test]
    fn estado_gravado_vai_e_volta() {
        let zonas = Comando::ler("luz zonas FF0000 00FF00 0000FF FFFFFF").unwrap();
        let estado = Estado::default()
            .com(zonas)
            .com(Comando::Modo(Modo::Silencio))
            .com(Comando::Brilho(80))
            .com(Comando::Velocidade(Velocidade::Rapida))
            .com(Comando::AlternarLuz);
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
        assert!(Estado::ler("modo=auto\n").is_err());
    }

    #[test]
    fn tecla_da_luz_volta_para_a_ultima_acesa() {
        let estado = Estado::default().com(Comando::Luz(Luz::Espectro));
        let apagado = estado.com(Comando::AlternarLuz);
        assert_eq!(apagado.luz, Some(Luz::Apagada));
        assert_eq!(apagado.com(Comando::AlternarLuz).luz, Some(Luz::Espectro));
    }

    #[test]
    fn formata_linha_de_status() {
        let branca = Comando::Luz(Luz::Fixa([255, 255, 255]));
        let estado = Estado::default().com(branca).com(Comando::Brilho(80));
        let leitura = Leitura {
            cpu_c: Some(72),
            boost: Some(122),
            ..Leitura::default()
        };
        assert_eq!(
            linha_status(estado, leitura),
            "modo=auto cpu_c=72 gpu_c=- cpu_rpm=- gpu_rpm=- boost=122 limite_w=- cpu_mhz=- \
             luz=fixa:FFFFFF brilho=80 gpu_mhz=- gpu_w=- gpu_limite_w=- corte=nao velocidade=media"
        );
    }

    #[test]
    fn estado_antigo_sem_velocidade_continua_valendo() {
        let antigo = "modo=max\nluz=espectro\nultima_luz=espectro\nbrilho=80\n";
        assert_eq!(Estado::ler(antigo).unwrap().velocidade, Velocidade::Media);
    }

    #[test]
    fn sem_estado_gravado_a_luz_fica_indefinida() {
        let estado = Estado::default();
        let linha = linha_status(estado, Leitura::default());
        assert!(linha.contains(" luz=- brilho=- "), "{linha}");
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
    }
}
