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

    fn ler(texto: &str) -> Result<Self> {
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
            ["velocidade", "salvar"] => Self::SalvarVelocidade,
            ["velocidade", "esquecer", valor] => Self::EsquecerVelocidade(Velocidade::ler(valor)?),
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
    salvas: Salvas,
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
        }
    }
}

fn ou_traco<T: fmt::Display>(valor: Option<T>) -> String {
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
            Comando::AlternarLuz => self.com_luz(Luz::Apagada),
            Comando::Brilho(brilho) => Self {
                brilho: Some(brilho),
                ..self
            },
            Comando::Velocidade(velocidade) => Self { velocidade, ..self },
            Comando::SalvarVelocidade => Self {
                salvas: self.salvas.guardar(self.velocidade)?,
                ..self
            },
            Comando::EsquecerVelocidade(velocidade) => Self {
                salvas: self.salvas.tirar(velocidade)?,
                ..self
            },
        })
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
            "modo={}\nluz={}\nultima_luz={}\nbrilho={}\nvelocidade={}\nvelocidades={}\n",
            self.modo.nome(),
            ou_traco(self.luz),
            self.ultima_luz,
            ou_traco(self.brilho),
            self.velocidade,
            self.salvas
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
        // Ausentes no estado gravado antes de existirem; estragados não custam o resto do estado.
        let velocidade = campo("velocidade").and_then(Velocidade::ler);
        Ok(Self {
            modo: Modo::ler(campo("modo")?)?,
            luz: luz.map(Luz::ler).transpose()?,
            ultima_luz,
            brilho: brilho.map(ler_brilho).transpose()?,
            velocidade: velocidade.unwrap_or(Velocidade::MEDIA),
            salvas: campo("velocidades").map_or_default(Salvas::ler),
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
         luz={} brilho={} gpu_mhz={} gpu_w={} gpu_limite_w={} corte={} velocidade={} velocidades={}",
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
        estado.velocidade,
        estado.salvas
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
        "velocidades" => ("Velocidades salvas", ""),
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
        ];
        for linha in invalidos {
            assert!(Comando::ler(linha).is_err(), "{linha}");
        }
    }

    fn aplicar(estado: Estado, linha: &str) -> Result<Estado> {
        estado.com(Comando::ler(linha)?)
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
            gravado.ends_with("velocidade=1800\nvelocidades=1800\n"),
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
            "modo=auto cpu_c=72 gpu_c=- cpu_rpm=- gpu_rpm=- boost=122 limite_w=- cpu_mhz=- \
             luz=fixa:FFFFFF brilho=80 gpu_mhz=- gpu_w=- gpu_limite_w=- corte=nao \
             velocidade=media velocidades=-"
        );
    }

    #[test]
    fn status_mostra_nome_da_pronta_ou_os_ms_e_a_lista() {
        let status = |estado| linha_status(estado, Leitura::default());
        let estado = aplicar(Estado::default(), "velocidade 2500").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        let estado = aplicar(estado, "velocidade 1800").unwrap();
        let estado = aplicar(estado, "velocidade salvar").unwrap();
        assert!(status(estado).ends_with("velocidade=1800 velocidades=1800,2500"));
        let rapida = aplicar(estado, "velocidade rapida").unwrap();
        assert!(status(rapida).ends_with("velocidade=rapida velocidades=1800,2500"));
        let por_ms = aplicar(estado, "velocidade 3000").unwrap();
        assert!(status(por_ms).ends_with("velocidade=lenta velocidades=1800,2500"));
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
    fn sem_estado_gravado_a_luz_fica_indefinida() {
        let estado = Estado::default();
        let linha = linha_status(estado, Leitura::default());
        assert!(linha.contains(" luz=- brilho=- "), "{linha}");
        assert_eq!(Estado::ler(&estado.gravar()).unwrap(), estado);
    }
}
