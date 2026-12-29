use std::fmt;

use anyhow::{Context, Result, bail};

use crate::curva::Curva;
use crate::limites::{Ajuste, Limites};
use crate::perfis::{Nome, Perfil};

pub(crate) type Cor = [u8; 3];

pub(crate) const ENERGIA_EQUILIBRADA: &str = "balance_performance";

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

    /// Preferência entre desempenho e consumo que o processador usa para subir a frequência.
    pub(crate) const fn energia(self) -> &'static str {
        match self {
            Self::Auto => ENERGIA_EQUILIBRADA,
            Self::Max => "performance",
            Self::Silencio => "power",
        }
    }

    pub(crate) fn ler(texto: &str) -> Result<Self> {
        match texto {
            "auto" => Ok(Self::Auto),
            "max" => Ok(Self::Max),
            "silencio" => Ok(Self::Silencio),
            _ => bail!("modo inválido: {texto}"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Bateria {
    Igual,
    #[default]
    Meio,
    Apagada,
}

impl Bateria {
    pub(crate) const fn nome(self) -> &'static str {
        match self {
            Self::Igual => "igual",
            Self::Meio => "meio",
            Self::Apagada => "apagada",
        }
    }

    pub(crate) fn ler(texto: &str) -> Result<Self> {
        match texto {
            "igual" => Ok(Self::Igual),
            "meio" => Ok(Self::Meio),
            "apagada" => Ok(Self::Apagada),
            _ => bail!("bateria inválida: {texto} (use igual, meio ou apagada)"),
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

    pub(crate) fn ler(texto: &str) -> Result<Self> {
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

/// Duração de cada cor em ms: maior deixa o efeito mais lento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Velocidade(u16);

impl Velocidade {
    const LENTA: Self = Self(3000);
    const MEDIA: Self = Self(1200);
    const RAPIDA: Self = Self(400);
    const MINIMA: u16 = 300;
    const MAXIMA: u16 = 6000;

    const fn nome(self) -> Option<&'static str> {
        match self {
            Self::LENTA => Some("lenta"),
            Self::MEDIA => Some("media"),
            Self::RAPIDA => Some("rapida"),
            _ => None,
        }
    }

    pub(crate) fn ler(texto: &str) -> Result<Self> {
        match texto {
            "lenta" => Ok(Self::LENTA),
            "media" => Ok(Self::MEDIA),
            "rapida" => Ok(Self::RAPIDA),
            _ => Some(texto)
                .filter(|ms| ms.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|ms| ms.parse::<u16>().ok())
                .filter(|ms| (Self::MINIMA..=Self::MAXIMA).contains(ms))
                .map(Self)
                .with_context(|| {
                    format!(
                        "velocidade inválida: {texto} (use lenta, media, rapida ou {} a {} ms)",
                        Self::MINIMA,
                        Self::MAXIMA
                    )
                }),
        }
    }

    pub(crate) const fn duracao(self) -> u16 {
        self.0
    }
}

impl fmt::Display for Velocidade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.nome() {
            Some(nome) => f.write_str(nome),
            None => write!(f, "{}", self.0),
        }
    }
}

const MAX_SALVAS: usize = 5;

/// Velocidades livres guardadas, em ordem crescente; 0 marca a vaga vazia.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Salvas([u16; MAX_SALVAS]);

impl Salvas {
    fn valores(self) -> impl Iterator<Item = u16> {
        self.0.into_iter().filter(|ms| *ms != 0)
    }

    fn de_valores(valores: &[u16]) -> Self {
        let mut vagas = [0; MAX_SALVAS];
        for (vaga, ms) in vagas.iter_mut().zip(valores) {
            *vaga = *ms;
        }
        Self(vagas)
    }

    fn guardar(self, velocidade: Velocidade) -> Result<Self> {
        if velocidade.nome().is_some() {
            bail!("velocidade {velocidade} é uma das prontas; só velocidades livres são salvas");
        }
        let mut valores: Vec<u16> = self.valores().collect();
        if valores.contains(&velocidade.0) {
            bail!("velocidade {velocidade} já está salva");
        }
        if valores.len() >= MAX_SALVAS {
            bail!("já há {MAX_SALVAS} velocidades salvas; esqueça uma antes de salvar outra");
        }
        valores.push(velocidade.0);
        valores.sort_unstable();
        Ok(Self::de_valores(&valores))
    }

    fn tirar(self, velocidade: Velocidade) -> Result<Self> {
        let valores: Vec<u16> = self.valores().collect();
        if !valores.contains(&velocidade.0) {
            bail!("velocidade {velocidade} não está salva");
        }
        let restantes: Vec<u16> = valores
            .into_iter()
            .filter(|ms| *ms != velocidade.0)
            .collect();
        Ok(Self::de_valores(&restantes))
    }

    fn ler(texto: &str) -> Self {
        texto
            .split(',')
            .filter_map(|ms| Velocidade::ler(ms).ok())
            .fold(Self::default(), |salvas, velocidade| {
                salvas.guardar(velocidade).unwrap_or(salvas)
            })
    }
}

impl fmt::Display for Salvas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texto = self
            .valores()
            .map(|ms| format!("{ms}"))
            .collect::<Vec<_>>()
            .join(",");
        if texto.is_empty() {
            f.write_str("-")
        } else {
            f.write_str(&texto)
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
    SalvarVelocidade,
    EsquecerVelocidade(Velocidade),
    Suspender,
    Retomar,
    Bateria(Bateria),
    Curva(Curva),
    Limite(Modo, Ajuste),
    PerfilSalvar(Nome),
    PerfilUsar(Nome),
    PerfilApagar(Nome),
    PerfilLista,
    Aguardar(u64),
}

pub(crate) fn ler_brilho(texto: &str) -> Result<u8> {
    let brilho = texto.parse::<u8>().ok().filter(|valor| *valor <= 100);
    brilho.with_context(|| format!("brilho inválido: {texto} (use 0 a 100)"))
}

fn ler_contador(texto: &str) -> Result<u64> {
    texto
        .parse()
        .with_context(|| format!("contador inválido: {texto}"))
}

impl Comando {
    pub(crate) fn ler(linha: &str) -> Result<Self> {
        let partes: Vec<&str> = linha.split_whitespace().collect();
        Ok(match partes.as_slice() {
            ["status"] => Self::Status,
            ["aguardar", contador] => Self::Aguardar(ler_contador(contador)?),
            ["modo", "alternar"] => Self::AlternarModo,
            ["modo", modo] => Self::Modo(Modo::ler(modo)?),
            ["luz", "suspender"] => Self::Suspender,
            ["luz", "retomar"] => Self::Retomar,
            ["luz", tipo, cores @ ..] => Self::Luz(Luz::de_partes(tipo, cores)?),
            ["brilho", valor] => Self::Brilho(ler_brilho(valor)?),
            ["bateria", valor] => Self::Bateria(Bateria::ler(valor)?),
            ["curva", pontos @ ..] => Self::Curva(Curva::ler(pontos)?),
            ["limite", modo, watts] => Self::Limite(Modo::ler(modo)?, Ajuste::watts(watts)?),
            ["frequencia", modo, valor] => {
                Self::Limite(Modo::ler(modo)?, Ajuste::frequencia(valor)?)
            }
            ["velocidade", "salvar"] => Self::SalvarVelocidade,
            ["velocidade", "esquecer", valor] => Self::EsquecerVelocidade(Velocidade::ler(valor)?),
            ["velocidade", valor] => Self::Velocidade(Velocidade::ler(valor)?),
            ["perfil", "salvar", nome] => Self::PerfilSalvar(Nome::ler(nome)?),
            ["perfil", "usar", nome] => Self::PerfilUsar(Nome::ler(nome)?),
            ["perfil", "apagar", nome] => Self::PerfilApagar(Nome::ler(nome)?),
            ["perfil", "lista"] => Self::PerfilLista,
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
    salvas: Salvas,
    pub(crate) bateria: Bateria,
    pub(crate) curva: Curva,
    pub(crate) limites: Limites,
    /// Passageira: não vai para o arquivo, então um reinício volta com a luz escolhida.
    suspensa: bool,
}

impl Default for Estado {
    fn default() -> Self {
        let branca = Luz::Fixa([255, 255, 255]);
        Self {
            modo: Modo::Auto,
            luz: None,
            ultima_luz: branca,
            brilho: None,
            velocidade: Velocidade::MEDIA,
            salvas: Salvas::default(),
            bateria: Bateria::Meio,
            curva: Curva::padrao(),
            limites: Limites::default(),
            suspensa: false,
        }
    }
}

fn curva_gravada(texto: &str) -> Result<Curva> {
    let valor = texto.lines().find_map(|linha| linha.strip_prefix("curva="));
    valor
        .context("campo curva ausente")
        .and_then(Curva::ler_gravada)
}

pub(crate) fn ou_traco<T: fmt::Display>(valor: Option<T>) -> String {
    valor.map_or_else(|| "-".to_owned(), |v| format!("{v}"))
}

impl Estado {
    pub(crate) fn com(self, comando: Comando) -> Result<Self> {
        Ok(match comando {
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
            Comando::AlternarLuz if self.suspensa => Self {
                suspensa: false,
                ..self
            },
            Comando::AlternarLuz => self.com_luz(Luz::Apagada),
            Comando::Brilho(brilho) => Self {
                brilho: Some(brilho),
                suspensa: false,
                ..self
            },
            Comando::Velocidade(velocidade) => Self {
                velocidade,
                suspensa: false,
                ..self
            },
            Comando::Suspender => Self {
                suspensa: true,
                ..self
            },
            Comando::Retomar => Self {
                suspensa: false,
                ..self
            },
            Comando::Bateria(bateria) => Self { bateria, ..self },
            Comando::Curva(curva) => Self { curva, ..self },
            Comando::Limite(modo, ajuste) => Self {
                limites: self.limites.com(modo, ajuste)?,
                ..self
            },
            Comando::SalvarVelocidade => Self {
                salvas: self.salvas.guardar(self.velocidade)?,
                ..self
            },
            Comando::EsquecerVelocidade(velocidade) => Self {
                salvas: self.salvas.tirar(velocidade)?,
                ..self
            },
            Comando::PerfilSalvar(_)
            | Comando::PerfilUsar(_)
            | Comando::PerfilApagar(_)
            | Comando::PerfilLista => bail!("comando de perfil não passa pelo estado"),
            Comando::Aguardar(_) => bail!("aguardar não passa pelo estado"),
        })
    }

    pub(crate) const fn perfil(self) -> Perfil {
        Perfil {
            modo: self.modo,
            luz: self.luz,
            brilho: self.brilho,
            velocidade: self.velocidade,
            bateria: self.bateria,
            curva: self.curva,
        }
    }

    pub(crate) fn com_perfil(self, perfil: Perfil) -> Self {
        let ultima_luz = perfil
            .luz
            .filter(|luz| *luz != Luz::Apagada)
            .unwrap_or(self.ultima_luz);
        Self {
            modo: perfil.modo,
            luz: perfil.luz,
            ultima_luz,
            brilho: perfil.brilho,
            velocidade: perfil.velocidade,
            bateria: perfil.bateria,
            curva: perfil.curva,
            suspensa: false,
            ..self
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
            suspensa: false,
            ..self
        }
    }

    // Sem luz escolhida o serviço não mexe no teclado, nem para suspender.
    pub(crate) const fn brilho_aplicado(self) -> Option<u8> {
        if self.suspensa && self.luz.is_some() {
            Some(0)
        } else {
            self.brilho
        }
    }

    pub(crate) fn gravar(self) -> String {
        format!(
            "modo={}\nluz={}\nultima_luz={}\nbrilho={}\n{}\nvelocidade={}\nvelocidades={}\nbateria={}\ncurva={}\n",
            self.modo.nome(),
            ou_traco(self.luz),
            self.ultima_luz,
            ou_traco(self.brilho),
            self.limites.campos("\n"),
            self.velocidade,
            self.salvas,
            self.bateria.nome(),
            self.curva
        )
    }

    pub(crate) fn aviso_da_curva(texto: &str) -> Option<String> {
        curva_gravada(texto)
            .err()
            .map(|erro| format!("curva gravada não usada ({erro:#}); usando a padrão"))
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
        // Ausentes no estado gravado antes de existirem; estragados não custam o resto do estado.
        let velocidade = campo("velocidade").and_then(Velocidade::ler);
        Ok(Self {
            modo: Modo::ler(campo("modo")?)?,
            luz: luz.map(Luz::ler).transpose()?,
            ultima_luz,
            brilho: brilho.map(ler_brilho).transpose()?,
            velocidade: velocidade.unwrap_or(Velocidade::MEDIA),
            salvas: campo("velocidades").map_or_default(Salvas::ler),
            bateria: campo("bateria").and_then(Bateria::ler).unwrap_or_default(),
            curva: curva_gravada(texto).unwrap_or_default(),
            limites: Limites::ler(campo),
            suspensa: false,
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
    pub(crate) cpu_w: Option<u32>,
    pub(crate) cpu_mhz: Option<u32>,
    pub(crate) gpu_mhz: Option<u32>,
    pub(crate) gpu_w: Option<u32>,
    pub(crate) gpu_limite_w: Option<u32>,
    pub(crate) corte: bool,
}

pub(crate) fn linha_status(estado: Estado, leitura: Leitura) -> String {
    format!(
        "modo={} cpu_c={} gpu_c={} cpu_rpm={} gpu_rpm={} boost={} limite_w={} cpu_w={} cpu_mhz={} \
         luz={} brilho={} gpu_mhz={} gpu_w={} gpu_limite_w={} corte={} {} velocidade={} velocidades={} \
         suspensa={} bateria={} curva={}",
        estado.modo.nome(),
        ou_traco(leitura.cpu_c),
        ou_traco(leitura.gpu_c),
        ou_traco(leitura.cpu_rpm),
        ou_traco(leitura.gpu_rpm),
        ou_traco(leitura.boost),
        ou_traco(leitura.limite_w),
        ou_traco(leitura.cpu_w),
        ou_traco(leitura.cpu_mhz),
        ou_traco(estado.luz),
        ou_traco(estado.brilho),
        ou_traco(leitura.gpu_mhz),
        ou_traco(leitura.gpu_w),
        ou_traco(leitura.gpu_limite_w),
        if leitura.corte { "sim" } else { "nao" },
        estado.limites.campos(" "),
        estado.velocidade,
        estado.salvas,
        if estado.suspensa { "sim" } else { "nao" },
        estado.bateria.nome(),
        estado.curva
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
        "cpu_w" => ("Consumo do processador", " W"),
        "cpu_mhz" => ("Frequência do processador", " MHz"),
        "luz" => ("Luz", ""),
        "brilho" => ("Brilho", "%"),
        "gpu_mhz" => ("Frequência da placa", " MHz"),
        "gpu_w" => ("Consumo da placa", " W"),
        "gpu_limite_w" => ("Limite da placa", " W"),
        "corte" => ("Corte de proteção", ""),
        "velocidade" => ("Velocidade dos efeitos", ""),
        "velocidades" => ("Velocidades salvas", ""),
        "suspensa" => ("Luz suspensa", ""),
        "bateria" => ("Brilho na bateria", ""),
        "curva" => ("Curva da ventoinha", ""),
        "limite_auto" => ("Máximo do processador no Auto", " W"),
        "limite_max" => ("Máximo do processador no G-Mode", " W"),
        "frequencia_auto" => ("Teto de frequência no Auto", "%"),
        "frequencia_max" => ("Teto de frequência no G-Mode", "%"),
        "perfil" => ("Perfil", ""),
        "perfis" => ("Perfis", ""),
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
            "velocidade 299",
            "velocidade 6001",
            "velocidade 70000",
            "velocidade -500",
            "velocidade +1800",
            "velocidade 1.5",
            "velocidade salvar 1800",
            "velocidade esquecer",
            "velocidade esquecer abc",
            "velocidade esquecer 1800 2000",
            "luz suspender agora",
            "luz retomar FF0000",
            "bateria",
            "bateria 50",
            "bateria Meio",
            "bateria meio apagada",
        ];
        for linha in invalidos {
            assert!(Comando::ler(linha).is_err(), "{linha}");
        }
    }

    fn aplicar(estado: Estado, linha: &str) -> Result<Estado> {
        estado.com(Comando::ler(linha)?)
    }

    #[test]
    fn le_aguardar() {
        assert_eq!(Comando::ler("aguardar 0").unwrap(), Comando::Aguardar(0));
        assert_eq!(
            Comando::ler("aguardar 42\n").unwrap(),
            Comando::Aguardar(42)
        );
        for invalida in ["aguardar", "aguardar x", "aguardar -1", "aguardar 1 2"] {
            assert!(Comando::ler(invalida).is_err(), "{invalida}");
        }
    }

    #[test]
    fn le_velocidade_pronta_e_livre() {
        let pedido = |linha| Comando::ler(linha).unwrap();
        let ms = |ms| Comando::Velocidade(Velocidade(ms));
        assert_eq!(pedido("velocidade lenta"), ms(3000));
        assert_eq!(pedido("velocidade media"), ms(1200));
        assert_eq!(pedido("velocidade rapida"), ms(400));
        assert_eq!(pedido("velocidade 300"), ms(300));
        assert_eq!(pedido("velocidade 6000"), ms(6000));
        assert_eq!(pedido("velocidade 1800"), ms(1800));
        assert_eq!(Velocidade(1800).to_string(), "1800");
        assert_eq!(Velocidade(1200).to_string(), "media");
        assert_eq!(Velocidade::LENTA.duracao(), 3000);
        assert_eq!(
            Comando::ler("velocidade salvar").unwrap(),
            Comando::SalvarVelocidade
        );
        assert_eq!(
            Comando::ler("velocidade esquecer 1800").unwrap(),
            Comando::EsquecerVelocidade(Velocidade(1800))
        );
    }

    #[test]
    fn velocidade_invalida_nao_muda_o_estado() {
        let estado = aplicar(Estado::default(), "velocidade 1800").unwrap();
        assert!(aplicar(estado, "velocidade 7000").is_err());
        assert_eq!(estado.velocidade, Velocidade(1800));
    }

    #[test]
    fn salva_em_ordem_crescente_e_esquece() {
        let estado = aplicar(Estado::default(), "velocidade 2500").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        let estado = aplicar(estado, "velocidade 1800").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        assert_eq!(estado.salvas.to_string(), "1800,2500");
        let estado = aplicar(estado, "velocidade esquecer 1800").unwrap();
        assert_eq!(estado.salvas.to_string(), "2500");
        let estado = aplicar(estado, "velocidade esquecer 2500").unwrap();
        assert_eq!(estado.salvas, Salvas::default());
        assert_eq!(estado.salvas.to_string(), "-");
    }

    #[test]
    fn recusa_salvar_pronta_repetida_e_sexta() {
        let pronta = aplicar(Estado::default(), "velocidade salvar");
        assert!(pronta.is_err());

        let estado = aplicar(Estado::default(), "velocidade 1800").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        assert!(aplicar(estado, "velocidade salvar").is_err());
        assert_eq!(estado.salvas.to_string(), "1800");

        let mut cheio = Estado::default();
        for ms in [500, 600, 700, 800, 900] {
            cheio = aplicar(cheio, &format!("velocidade {ms}")).unwrap();
            cheio = aplicar(cheio, "velocidade salvar").unwrap();
        }
        let sexta = aplicar(cheio, "velocidade 1000").unwrap();
        assert!(aplicar(sexta, "velocidade salvar").is_err());
        assert_eq!(sexta.salvas.to_string(), "500,600,700,800,900");
    }

    #[test]
    fn recusa_esquecer_velocidade_que_nao_esta_salva() {
        let estado = aplicar(Estado::default(), "velocidade 1800").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        assert!(aplicar(estado, "velocidade esquecer 2500").is_err());
        assert!(aplicar(estado, "velocidade esquecer lenta").is_err());
        assert_eq!(estado.salvas.to_string(), "1800");
    }

    #[test]
    fn estado_gravado_vai_e_volta() {
        let zonas = Comando::ler("luz zonas FF0000 00FF00 0000FF FFFFFF").unwrap();
        let estado = Estado::default()
            .com(zonas)
            .unwrap()
            .com(Comando::Modo(Modo::Silencio))
            .unwrap()
            .com(Comando::Brilho(80))
            .unwrap()
            .com(Comando::Velocidade(Velocidade::RAPIDA))
            .unwrap()
            .com(Comando::AlternarLuz)
            .unwrap();
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
        assert!(Estado::ler("modo=auto\n").is_err());

        let livre = aplicar(estado, "velocidade 1800").unwrap();
        let livre = aplicar(livre, "velocidade salvar").unwrap();
        let gravado = livre.gravar();
        assert!(
            gravado.ends_with("velocidade=1800\nvelocidades=1800\nbateria=meio\ncurva=padrao\n"),
            "{gravado}"
        );
        assert_eq!(Estado::ler(&gravado).unwrap(), livre);
    }

    #[test]
    fn tecla_da_luz_volta_para_a_ultima_acesa() {
        let estado = Estado::default().com(Comando::Luz(Luz::Espectro)).unwrap();
        let apagado = estado.com(Comando::AlternarLuz).unwrap();
        assert_eq!(apagado.luz, Some(Luz::Apagada));
        let acesa = apagado.com(Comando::AlternarLuz).unwrap();
        assert_eq!(acesa.luz, Some(Luz::Espectro));
    }

    #[test]
    fn formata_linha_de_status() {
        let branca = Comando::Luz(Luz::Fixa([255, 255, 255]));
        let estado = Estado::default().com(branca).unwrap();
        let estado = estado.com(Comando::Brilho(80)).unwrap();
        let leitura = Leitura {
            cpu_c: Some(72),
            boost: Some(122),
            ..Leitura::default()
        };
        assert_eq!(
            linha_status(estado, leitura),
            "modo=auto cpu_c=72 gpu_c=- cpu_rpm=- gpu_rpm=- boost=122 limite_w=- cpu_w=- cpu_mhz=- \
             luz=fixa:FFFFFF brilho=80 gpu_mhz=- gpu_w=- gpu_limite_w=- corte=nao \
             limite_auto=55 limite_max=70 frequencia_auto=100 frequencia_max=100 \
             velocidade=media velocidades=- suspensa=nao bateria=meio curva=padrao"
        );
    }

    #[test]
    fn status_mostra_nome_da_pronta_ou_os_ms_e_a_lista() {
        let status = |estado| linha_status(estado, Leitura::default());
        let estado = aplicar(Estado::default(), "velocidade 2500").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        let estado = aplicar(estado, "velocidade 1800").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        let fim = "suspensa=nao bateria=meio curva=padrao";
        assert!(status(estado).ends_with(&format!("velocidade=1800 velocidades=1800,2500 {fim}")));
        let rapida = aplicar(estado, "velocidade rapida").unwrap();
        assert!(
            status(rapida).ends_with(&format!("velocidade=rapida velocidades=1800,2500 {fim}"))
        );
        let por_ms = aplicar(estado, "velocidade 3000").unwrap();
        assert!(status(por_ms).ends_with(&format!("velocidade=lenta velocidades=1800,2500 {fim}")));
    }

    #[test]
    fn le_suspender_retomar_e_bateria() {
        let pedido = |linha| Comando::ler(linha).unwrap();
        assert_eq!(pedido("luz suspender"), Comando::Suspender);
        assert_eq!(pedido("luz retomar"), Comando::Retomar);
        assert_eq!(pedido("bateria igual"), Comando::Bateria(Bateria::Igual));
        assert_eq!(pedido("bateria meio"), Comando::Bateria(Bateria::Meio));
        assert_eq!(
            pedido("bateria apagada"),
            Comando::Bateria(Bateria::Apagada)
        );
    }

    fn suspensa_com(luz: &str) -> Estado {
        let estado = aplicar(Estado::default(), luz).unwrap();
        let estado = aplicar(estado, "brilho 60").unwrap();
        aplicar(estado, "luz suspender").unwrap()
    }

    #[test]
    fn suspender_apaga_e_retomar_volta_ao_de_antes() {
        let acesa = aplicar(Estado::default(), "luz espectro").unwrap();
        let acesa = aplicar(acesa, "brilho 60").unwrap();
        let acesa = aplicar(acesa, "velocidade 1800").unwrap();
        assert_eq!(acesa.brilho_aplicado(), Some(60));

        let suspensa = aplicar(acesa, "luz suspender").unwrap();
        assert_eq!(suspensa.brilho_aplicado(), Some(0));
        assert_eq!(suspensa.luz, acesa.luz);
        assert_eq!(suspensa.brilho, acesa.brilho);
        assert_eq!(suspensa.velocidade, acesa.velocidade);
        assert_eq!(aplicar(suspensa, "luz suspender").unwrap(), suspensa);

        let retomada = aplicar(suspensa, "luz retomar").unwrap();
        assert_eq!(retomada, acesa);
        assert_eq!(retomada.brilho_aplicado(), Some(60));
        assert_eq!(aplicar(retomada, "luz retomar").unwrap(), acesa);
    }

    #[test]
    fn mudar_luz_brilho_ou_velocidade_retoma() {
        let suspensa = suspensa_com("luz fixa FF0000");
        for linha in [
            "luz espectro",
            "luz apagada",
            "brilho 30",
            "velocidade 1800",
        ] {
            let estado = aplicar(suspensa, linha).unwrap();
            assert_eq!(estado.brilho_aplicado(), estado.brilho, "{linha}");
            assert!(status_de(estado).contains("suspensa=nao"), "{linha}");
        }
        for linha in ["modo max", "bateria apagada"] {
            let estado = aplicar(suspensa, linha).unwrap();
            assert_eq!(estado.brilho_aplicado(), Some(0), "{linha}");
            assert!(status_de(estado).contains("suspensa=sim"), "{linha}");
        }
    }

    fn status_de(estado: Estado) -> String {
        linha_status(estado, Leitura::default())
    }

    #[test]
    fn tecla_da_luz_na_suspensao_so_retoma() {
        let suspensa = suspensa_com("luz fixa FF0000");
        let retomada = suspensa.com(Comando::AlternarLuz).unwrap();
        assert_eq!(retomada.luz, Some(Luz::Fixa([255, 0, 0])));
        assert_eq!(retomada.brilho_aplicado(), Some(60));
        assert!(status_de(retomada).contains("suspensa=nao"));
    }

    #[test]
    fn retomar_mantem_apagada_a_luz_que_ja_era_apagada() {
        let suspensa = suspensa_com("luz apagada");
        let retomada = aplicar(suspensa, "luz retomar").unwrap();
        assert_eq!(retomada.luz, Some(Luz::Apagada));
        assert!(status_de(retomada).contains("suspensa=nao"));

        let acesa = suspensa.com(Comando::AlternarLuz).unwrap();
        assert_eq!(acesa.luz, Some(Luz::Fixa([255, 255, 255])));
        assert!(status_de(acesa).contains("suspensa=nao"));
    }

    #[test]
    fn sem_luz_escolhida_suspender_nao_pede_brilho() {
        let suspensa = aplicar(Estado::default(), "luz suspender").unwrap();
        assert_eq!(suspensa.brilho_aplicado(), None);
        assert!(status_de(suspensa).contains("luz=- brilho=-"));
        assert!(status_de(suspensa).contains("suspensa=sim"));
    }

    #[test]
    fn suspensao_nao_vai_para_o_arquivo() {
        let suspensa = suspensa_com("luz respirar 0000FF");
        assert!(!suspensa.gravar().contains("suspensa"));
        let reiniciada = Estado::ler(&suspensa.gravar()).unwrap();
        assert_eq!(reiniciada, aplicar(suspensa, "luz retomar").unwrap());
        assert!(status_de(reiniciada).contains("luz=respirar:0000FF brilho=60"));
        assert_eq!(reiniciada.brilho_aplicado(), Some(60));
    }

    #[test]
    fn bateria_e_gravada_e_o_padrao_e_meio() {
        assert_eq!(Estado::default().bateria, Bateria::Meio);
        let apagada = aplicar(Estado::default(), "bateria apagada").unwrap();
        assert_eq!(apagada.bateria, Bateria::Apagada);
        assert!(apagada.gravar().contains("bateria=apagada\n"));
        assert_eq!(Estado::ler(&apagada.gravar()).unwrap(), apagada);
        for nome in ["igual", "meio", "apagada"] {
            let estado = aplicar(Estado::default(), &format!("bateria {nome}")).unwrap();
            assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado, "{nome}");
            assert!(
                status_de(estado).ends_with(&format!("bateria={nome} curva=padrao")),
                "{nome}"
            );
        }
    }

    #[test]
    fn estado_sem_bateria_ou_com_valor_estragado_vira_meio() {
        let base = "modo=max\nluz=espectro\nultima_luz=espectro\nbrilho=80\n";
        assert_eq!(Estado::ler(base).unwrap().bateria, Bateria::Meio);
        for estragado in ["bateria=", "bateria=xyz", "bateria=Apagada", "bateria=50"] {
            let estado = Estado::ler(&format!("{base}{estragado}\n")).unwrap();
            assert_eq!(estado.bateria, Bateria::Meio, "{estragado}");
            assert_eq!(estado.modo, Modo::Max, "{estragado}");
            assert_eq!(estado.luz, Some(Luz::Espectro), "{estragado}");
        }
    }

    #[test]
    fn mudar_a_bateria_nao_mexe_no_resto() {
        let acesa = aplicar(Estado::default(), "luz arcoiris").unwrap();
        let igual = aplicar(acesa, "bateria igual").unwrap();
        assert_eq!(
            igual,
            Estado {
                bateria: Bateria::Igual,
                ..acesa
            }
        );
    }

    #[test]
    fn estado_antigo_sem_velocidade_continua_valendo() {
        let antigo = "modo=max\nluz=espectro\nultima_luz=espectro\nbrilho=80\n";
        let estado = Estado::ler(antigo).unwrap();
        assert_eq!(estado.velocidade, Velocidade::MEDIA);
        assert_eq!(estado.salvas, Salvas::default());
    }

    #[test]
    fn estado_com_velocidade_estragada_mantem_o_resto() {
        let base = "modo=max\nluz=espectro\nultima_luz=espectro\nbrilho=80\n";
        let lista = "velocidade=abc\nvelocidades=1800,x,1800,3000,900,100,400\n";
        let estragado = format!("{base}{lista}");
        let estado = Estado::ler(&estragado).unwrap();
        assert_eq!(estado.modo, Modo::Max);
        assert_eq!(estado.luz, Some(Luz::Espectro));
        assert_eq!(estado.velocidade, Velocidade::MEDIA);
        assert_eq!(estado.salvas.to_string(), "900,1800");

        let sem_valor = format!("{base}velocidade=\nvelocidades=\n");
        let estado = Estado::ler(&sem_valor).unwrap();
        assert_eq!(estado.velocidade, Velocidade::MEDIA);
        assert_eq!(estado.salvas, Salvas::default());
    }

    #[test]
    fn estado_com_lista_acima_do_limite_guarda_so_cinco() {
        let base = "modo=auto\nluz=-\nultima_luz=fixa:FFFFFF\nbrilho=-\n";
        let texto = format!("{base}velocidades=900,800,700,600,500,400,1000\n");
        let estado = Estado::ler(&texto).unwrap();
        assert_eq!(estado.salvas.to_string(), "500,600,700,800,900");
    }

    #[test]
    fn le_o_comando_de_curva() {
        let pedido = |linha| Comando::ler(linha).unwrap();
        assert_eq!(pedido("curva padrao"), Comando::Curva(Curva::padrao()));
        assert_eq!(
            pedido("curva silenciosa"),
            Comando::Curva(Curva::silenciosa())
        );
        let livre = Curva::ler_gravada("50:0,65:40,75:110,82:200,86:255").unwrap();
        assert_eq!(
            pedido("curva 50:0 65:40 75:110 82:200 86:255"),
            Comando::Curva(livre)
        );
        for invalido in ["curva", "curva 50:0", "curva 50:0 86:254", "curva rapida"] {
            assert!(Comando::ler(invalido).is_err(), "{invalido}");
        }
    }

    #[test]
    fn curva_invalida_nao_muda_o_estado() {
        let silenciosa = aplicar(Estado::default(), "curva silenciosa").unwrap();
        assert!(aplicar(silenciosa, "curva 50:0 86:254").is_err());
        assert_eq!(silenciosa.curva, Curva::silenciosa());
    }

    #[test]
    fn curva_e_gravada_e_o_padrao_e_a_padrao() {
        assert_eq!(Estado::default().curva, Curva::padrao());
        for linha in [
            "curva padrao",
            "curva silenciosa",
            "curva 50:0 65:40 75:110 82:200 86:255",
        ] {
            let estado = aplicar(Estado::default(), linha).unwrap();
            assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado, "{linha}");
            assert!(
                status_de(estado).ends_with(&format!("curva={}", estado.curva)),
                "{linha}"
            );
        }
        let livre = aplicar(Estado::default(), "curva 50:0 65:40 75:110 82:200 86:255").unwrap();
        assert!(
            livre
                .gravar()
                .ends_with("curva=50:0,65:40,75:110,82:200,86:255\n")
        );
        assert!(status_de(livre).ends_with("curva=50:0,65:40,75:110,82:200,86:255"));
    }

    #[test]
    fn status_mostra_o_nome_se_os_pontos_forem_de_uma_pronta() {
        let igual = aplicar(Estado::default(), "curva 55:0 65:30 75:90 82:190 86:255").unwrap();
        assert!(status_de(igual).ends_with("curva=silenciosa"));
        assert_eq!(igual.curva, Curva::silenciosa());
    }

    #[test]
    fn mudar_a_curva_nao_mexe_no_resto() {
        let acesa = aplicar(Estado::default(), "luz arcoiris").unwrap();
        let silenciosa = aplicar(acesa, "curva silenciosa").unwrap();
        assert_eq!(
            silenciosa,
            Estado {
                curva: Curva::silenciosa(),
                ..acesa
            }
        );
    }

    #[test]
    fn estado_antigo_ou_com_curva_estragada_usa_a_padrao_e_avisa() {
        let base = "modo=max\nluz=espectro\nultima_luz=espectro\nbrilho=80\n";
        let antigo = Estado::ler(base).unwrap();
        assert_eq!(antigo.curva, Curva::padrao());
        assert!(
            Estado::aviso_da_curva(base)
                .unwrap()
                .contains("campo curva ausente")
        );
        for estragada in [
            "curva=",
            "curva=xyz",
            "curva=50:0,86:254",
            "curva=30:0,74:0,86:255",
            "curva=20:0,86:255",
        ] {
            let texto = format!("{base}{estragada}\n");
            let estado = Estado::ler(&texto).unwrap();
            assert_eq!(estado.curva, Curva::padrao(), "{estragada}");
            assert_eq!(estado.modo, Modo::Max, "{estragada}");
            assert!(Estado::aviso_da_curva(&texto).is_some(), "{estragada}");
        }
        let boa = format!("{base}curva=silenciosa\n");
        assert_eq!(Estado::ler(&boa).unwrap().curva, Curva::silenciosa());
        assert_eq!(Estado::aviso_da_curva(&boa), None);
    }

    #[test]
    fn sem_estado_gravado_a_luz_fica_indefinida() {
        let estado = Estado::default();
        let linha = linha_status(estado, Leitura::default());
        assert!(linha.contains(" luz=- brilho=- "), "{linha}");
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
    }
}
