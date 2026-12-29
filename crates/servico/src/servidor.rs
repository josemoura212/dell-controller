use std::fs::{self, File, Permissions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::comando::{Comando, Estado, Leitura, linha_status};
use crate::controle::Termico;
use crate::luz::Pedido;
use crate::maquina::{self, Consumo, Maquina};
use crate::perfis::{Nome, Perfis};
use crate::placa::{self, Placa};
use crate::{Registro, luz, registrar, teclas};

const SOCKET: &str = "/run/dell-controller/sock";
const GRAVADO: &str = "/var/lib/dell-controller/estado";
const GRAVANDO: &str = "/var/lib/dell-controller/estado.tmp";
const PERFIS_GRAVADOS: &str = "/var/lib/dell-controller/perfis";
const PERFIS_GRAVANDO: &str = "/var/lib/dell-controller/perfis.tmp";
const TAMANHO_MAXIMO: usize = 128;
const PRAZO: Duration = Duration::from_secs(2);
const ESPERA: Duration = Duration::from_millis(400);
const VOLTA: Duration = Duration::from_secs(1);

const _: () = assert!(ESPERA.as_millis() < PRAZO.as_millis());

pub(crate) fn pedir(linha: &str) -> Result<String> {
    let mut conexao = UnixStream::connect(SOCKET)
        .with_context(|| format!("conectar em {SOCKET} (o serviço está ligado?)"))?;
    conexao.set_read_timeout(Some(PRAZO))?;
    conexao.set_write_timeout(Some(PRAZO))?;
    writeln!(conexao, "{linha}").context("enviar comando ao serviço")?;
    let mut resposta = String::new();
    conexao
        .read_to_string(&mut resposta)
        .context("ler resposta do serviço")?;
    if resposta.is_empty() {
        bail!("o serviço fechou a conexão sem responder");
    }
    Ok(resposta.trim_end().to_owned())
}

pub(crate) fn travar<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    trava.lock().unwrap_or_else(PoisonError::into_inner)
}

fn carregar() -> Estado {
    let texto = fs::read_to_string(GRAVADO).context("ler o arquivo");
    if let Some(aviso) = texto.as_deref().ok().and_then(Estado::aviso_da_curva) {
        registrar(&format!("aviso: {aviso}"));
    }
    let lido = texto.and_then(|texto| Estado::ler(&texto));
    lido.unwrap_or_else(|erro| {
        registrar(&format!(
            "aviso: estado gravado não usado ({erro:#}); usando auto"
        ));
        Estado::default()
    })
}

fn carregar_perfis() -> Perfis {
    match fs::read_to_string(PERFIS_GRAVADOS) {
        Ok(texto) => {
            let (perfis, avisos) = Perfis::ler(&texto);
            for aviso in &avisos {
                registrar(&format!("aviso: {aviso}"));
            }
            perfis
        }
        Err(erro) if erro.kind() == ErrorKind::NotFound => Perfis::default(),
        Err(erro) => {
            registrar(&format!(
                "aviso: perfis gravados não usados ({erro}); nenhum perfil"
            ));
            Perfis::default()
        }
    }
}

fn gravar_arquivo(texto: &str, provisorio: &str, destino: &str) -> Result<()> {
    let mut arquivo = File::create(provisorio)
        .with_context(|| format!("criar o arquivo temporário {provisorio}"))?;
    arquivo.write_all(texto.as_bytes())?;
    arquivo.sync_all()?;
    fs::rename(provisorio, destino).with_context(|| format!("trocar o arquivo {destino}"))
}

fn salvar(estado: Estado) -> Result<()> {
    gravar_arquivo(&estado.gravar(), GRAVANDO, GRAVADO)
}

fn salvar_perfis(guardados: &Perfis) -> Result<()> {
    gravar_arquivo(&guardados.gravar(), PERFIS_GRAVANDO, PERFIS_GRAVADOS)
}

#[derive(Debug)]
struct Mudancas {
    contador: Mutex<u64>,
    subiu: Condvar,
}

impl Default for Mudancas {
    fn default() -> Self {
        Self {
            contador: Mutex::new(1),
            subiu: Condvar::new(),
        }
    }
}

impl Mudancas {
    fn subir(&self) {
        let mut contador = travar(&self.contador);
        *contador = contador.wrapping_add(1);
        drop(contador);
        self.subiu.notify_all();
    }

    fn esperar(&self, visto: u64, prazo: Duration) -> u64 {
        let contador = travar(&self.contador);
        let (contador, _) = self
            .subiu
            .wait_timeout_while(contador, prazo, |atual| *atual == visto)
            .unwrap_or_else(PoisonError::into_inner);
        *contador
    }
}

#[derive(Debug)]
pub(crate) struct Servico {
    estado: Mutex<Estado>,
    leitura: Mutex<Leitura>,
    perfis: Mutex<Perfis>,
    mudancas: Mudancas,
    ordem_de_gravacao: Mutex<()>,
    luz: Sender<Pedido>,
    placa: Arc<Placa>,
}

impl Servico {
    fn linha_de_status(&self) -> String {
        let estado = *travar(&self.estado);
        let leitura = *travar(&self.leitura);
        let campos = travar(&self.perfis).campos_do_status(estado);
        format!("{} {campos}", linha_status(estado, leitura))
    }

    fn enviar_luz(&self, estado: Estado) {
        let pedido = (
            estado.luz,
            estado.brilho_aplicado(),
            estado.velocidade,
            estado.bateria,
        );
        if self.luz.send(pedido).is_err() {
            registrar("erro: a thread da luz parou");
        }
    }

    pub(crate) fn executar(&self, comando: Comando) -> String {
        match comando {
            Comando::Status => self.linha_de_status(),
            Comando::Aguardar(visto) => {
                let mudanca = self.mudancas.esperar(visto, ESPERA);
                format!("{} mudanca={mudanca}", self.linha_de_status())
            }
            Comando::PerfilLista => travar(&self.perfis).lista(),
            Comando::PerfilSalvar(nome) => {
                self.mudar_perfis(|guardados, estado| guardados.salvar(nome, estado.perfil()))
            }
            Comando::PerfilApagar(nome) => self.mudar_perfis(|guardados, _| guardados.apagar(nome)),
            Comando::PerfilUsar(nome) => self.usar_perfil(nome),
            outro => self.mudar_estado(|anterior| anterior.com(outro)),
        }
    }

    fn usar_perfil(&self, nome: Nome) -> String {
        let procurado = travar(&self.perfis).obter(nome);
        procurado.map_or_else(
            |erro| format!("erro: {erro:#}"),
            |perfil| self.mudar_estado(|anterior| Ok(anterior.com_perfil(perfil))),
        )
    }

    fn mudar_estado(&self, mudar: impl FnOnce(Estado) -> Result<Estado>) -> String {
        // Trava própria: o disco não pode segurar a trava que o laço térmico usa.
        let ordem = travar(&self.ordem_de_gravacao);
        let anterior = *travar(&self.estado);
        let novo = match mudar(anterior) {
            Ok(novo) => novo,
            Err(erro) => return format!("erro: {erro:#}"),
        };
        *travar(&self.estado) = novo;
        self.mudancas.subir();
        self.enviar_luz(novo);
        let gravado = salvar(novo);
        drop(ordem);
        if let Err(erro) = gravado {
            let aviso = format!("erro: aplicado, mas o estado não foi gravado: {erro:#}");
            registrar(&aviso);
            return aviso;
        }
        "ok".to_owned()
    }

    fn mudar_perfis(&self, mudar: impl FnOnce(&Perfis, Estado) -> Result<Perfis>) -> String {
        let ordem = travar(&self.ordem_de_gravacao);
        let estado = *travar(&self.estado);
        let atuais = travar(&self.perfis).clone();
        let novos = match mudar(&atuais, estado) {
            Ok(novos) => novos,
            Err(erro) => return format!("erro: {erro:#}"),
        };
        *travar(&self.perfis) = novos.clone();
        self.mudancas.subir();
        let gravado = salvar_perfis(&novos);
        drop(ordem);
        if let Err(erro) = gravado {
            let aviso = format!("erro: aplicado, mas os perfis não foram gravados: {erro:#}");
            registrar(&aviso);
            return aviso;
        }
        "ok".to_owned()
    }

    fn controlar(&self) {
        let mut termico = Termico::default();
        let mut registro = Registro::default();
        let mut consumo = Consumo::default();
        loop {
            let maquina = Maquina::descobrir();
            let temperaturas = maquina.temperaturas();
            let Estado {
                modo,
                curva,
                limites,
                ..
            } = *travar(&self.estado);
            termico.limites = limites;
            let alvo = termico.passo(modo, curva, temperaturas);
            self.placa.definir_teto(alvo.teto_gpu);
            let aplicacao = maquina.aplicar(alvo);
            if aplicacao.boost_escrito {
                termico.boost_escrito(alvo.boost);
            }
            let mut erros = aplicacao.erros;
            erros.extend(maquina::definir_energia(modo.energia()));
            if let Some(teto) = limites.frequencia(modo) {
                erros.extend(maquina::limitar_frequencia(teto));
            }
            if temperaturas.is_none() {
                erros.push("leitura de temperatura falhou".to_owned());
            }
            registro.anotar(erros);
            let placa = self.placa.leitura();
            let leitura = Leitura {
                cpu_w: consumo.medir(),
                gpu_mhz: placa.mhz,
                gpu_w: placa.watts,
                gpu_limite_w: placa.limite_w,
                corte: alvo.corte,
                ..maquina.leitura()
            };
            *travar(&self.leitura) = leitura;
            thread::sleep(VOLTA);
        }
    }
}

fn abrir_socket() -> Result<UnixListener> {
    if let Err(erro) = fs::remove_file(SOCKET)
        && erro.kind() != ErrorKind::NotFound
    {
        return Err(erro).context("remover o socket antigo");
    }
    let socket = UnixListener::bind(SOCKET).with_context(|| format!("abrir {SOCKET}"))?;
    fs::set_permissions(SOCKET, Permissions::from_mode(0o660)).context("permissão do socket")?;
    Ok(socket)
}

fn ler_pedido(conexao: &UnixStream) -> Result<Comando> {
    let limite = u64::try_from(TAMANHO_MAXIMO)?.saturating_add(1);
    let mut linha = String::new();
    BufReader::new(conexao.take(limite))
        .read_line(&mut linha)
        .context("ler o comando")?;
    if linha.len() > TAMANHO_MAXIMO {
        bail!("comando com mais de {TAMANHO_MAXIMO} bytes");
    }
    Comando::ler(&linha)
}

fn atender(servico: &Servico, mut conexao: &UnixStream) -> Result<()> {
    conexao.set_read_timeout(Some(PRAZO))?;
    conexao.set_write_timeout(Some(PRAZO))?;
    let resposta = ler_pedido(conexao).map_or_else(
        |erro| format!("erro: {erro:#}"),
        |comando| servico.executar(comando),
    );
    writeln!(conexao, "{resposta}").context("responder")
}

fn aceitar(servico: &Arc<Servico>, socket: &UnixListener) {
    for conexao in socket.incoming() {
        let servico = Arc::clone(servico);
        let resultado = conexao.and_then(|conexao| {
            // Uma thread por conexão: um cliente lento não atrasa os outros.
            thread::Builder::new().spawn(move || {
                if let Err(erro) = atender(&servico, &conexao) {
                    registrar(&format!("socket: {erro:#}"));
                }
            })
        });
        if let Err(erro) = resultado {
            registrar(&format!("socket: conexão recusada: {erro}"));
            thread::sleep(VOLTA);
        }
    }
}

pub(crate) fn rodar() -> Result<()> {
    for erro in maquina::limitar_frequencia(100) {
        registrar(&erro);
    }
    let estado = carregar();
    let socket = abrir_socket()?;
    let (luz, pedidos) = mpsc::channel();
    let servico = Arc::new(Servico {
        estado: Mutex::new(estado),
        leitura: Mutex::new(Leitura::default()),
        perfis: Mutex::new(carregar_perfis()),
        mudancas: Mudancas::default(),
        ordem_de_gravacao: Mutex::new(()),
        luz,
        placa: Arc::new(Placa::default()),
    });
    placa::iniciar(&servico.placa)?;
    servico.enviar_luz(estado);
    thread::Builder::new().spawn(move || luz::cuidar(&pedidos))?;
    let teclado = Arc::clone(&servico);
    thread::Builder::new().spawn(move || teclas::vigiar(&teclado))?;
    let clientes = Arc::clone(&servico);
    thread::Builder::new().spawn(move || aceitar(&clientes, &socket))?;
    servico.controlar();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    const CURTO: Duration = Duration::from_millis(30);
    const LONGO: Duration = Duration::from_secs(5);

    #[test]
    fn responde_na_hora_com_contador_antigo() {
        let mudancas = Mudancas::default();
        let inicio = Instant::now();
        assert_eq!(mudancas.esperar(0, LONGO), 1);
        mudancas.subir();
        assert_eq!(mudancas.esperar(1, LONGO), 2);
        assert!(inicio.elapsed() < LONGO);
    }

    #[test]
    fn espera_o_prazo_com_contador_atual() {
        let mudancas = Mudancas::default();
        let inicio = Instant::now();
        assert_eq!(mudancas.esperar(1, CURTO), 1);
        assert!(inicio.elapsed() >= CURTO);
    }

    #[test]
    fn acorda_quando_muda_em_outra_thread() {
        let mudancas = Arc::new(Mudancas::default());
        let outra = Arc::clone(&mudancas);
        let inicio = Instant::now();
        let subida = thread::spawn(move || {
            thread::sleep(CURTO);
            outra.subir();
        });
        assert_eq!(mudancas.esperar(1, LONGO), 2);
        assert!(inicio.elapsed() < LONGO);
        subida.join().unwrap();
    }
}
