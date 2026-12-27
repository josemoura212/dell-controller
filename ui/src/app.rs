use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use gpui_kit::component::color_picker::ColorPickerState;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderState, ValueMapping};
use gpui_kit::{App, AppContext as _, Context, Entity, Focusable as _, Subscription, Window, rgb};
use smol::Timer;
use smol::channel::Receiver;

use crate::animacao;
use crate::perfil::{self, Gravacao};
use crate::servico::{Falha, Pedido, Resposta};
use crate::status::{Cor, Curva, Efeito, Luz, Modo, Status};
use crate::theme::{self, COR_INICIAL, Paleta};
use crate::velocidade;
use crate::warn;

mod ciclo;
mod iluminacao;

const AVISO: Duration = Duration::from_secs(4);
const CONFIRMACAO: Duration = Duration::from_secs(4);
const ARRASTO: Duration = Duration::from_millis(1500);
const PAUSA_DO_ENVIO: Duration = Duration::from_millis(250);
const SEM_SOLTAR: Duration = Duration::from_secs(30);

pub(crate) enum Conexao {
    Carregando,
    Ativa,
    Fora(Falha),
}

#[derive(Clone, Copy, Debug)]
struct Escolha {
    ms: u16,
    desde: Instant,
    solta: bool,
    enviada: bool,
}

impl Escolha {
    fn vencida(&self) -> bool {
        let limite = if self.solta { ARRASTO } else { SEM_SOLTAR };
        self.desde.elapsed() > limite
    }
}

pub(crate) struct Painel {
    pedidos: Sender<Pedido>,
    pub(crate) status: Status,
    pub(crate) conexao: Conexao,
    pub(crate) cores: [Cor; 4],
    pub(crate) zona: usize,
    aviso: Option<(String, Instant)>,
    mexeu_no_brilho: Option<Instant>,
    escolha: Option<Escolha>,
    geracao_de_envio: u64,
    apagando: Option<(String, Instant)>,
    desde: Instant,
    pub(crate) hex: Entity<InputState>,
    pub(crate) nome: Entity<InputState>,
    pub(crate) seletor: Entity<ColorPickerState>,
    pub(crate) brilho: Entity<SliderState>,
    pub(crate) velocidade: Entity<SliderState>,
    _assinaturas: [Subscription; 5],
}

impl Painel {
    pub(crate) fn new(
        pedidos: Sender<Pedido>,
        respostas: Receiver<Resposta>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hex = cx.new(|cx| InputState::new(window, cx).placeholder("#A000FF"));
        let nome = cx.new(|cx| InputState::new(window, cx).placeholder("nome do perfil"));
        let seletor = cx.new(|cx| ColorPickerState::new(window, cx));
        let brilho = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(100.)
        });
        let velocidade = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(f32::from(velocidade::PASSOS))
                .step(1.)
                .mapping(ValueMapping::custom(
                    velocidade::fracao_do_indice,
                    velocidade::indice_da_fracao,
                ))
                .default_value(velocidade::indice_do_ms(velocidade::MEDIA_MS))
        });
        let assinaturas = [
            cx.subscribe_in(&hex, window, Self::ao_digitar_hex),
            cx.subscribe_in(&seletor, window, Self::ao_escolher_no_seletor),
            cx.subscribe_in(&brilho, window, Self::ao_arrastar_brilho),
            cx.subscribe_in(&velocidade, window, Self::ao_mexer_na_velocidade),
            cx.subscribe_in(&nome, window, Self::ao_digitar_nome),
        ];
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(resposta) = respostas.recv().await {
                let entregue = this.update_in(cx, |this, window, cx| {
                    this.receber(resposta, window, cx);
                });
                if entregue.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let espera = this.update_in(cx, |this, window, cx| this.quadro(window, cx));
                let Ok(espera) = espera else {
                    break;
                };
                Timer::after(espera).await;
            }
        })
        .detach();
        Self {
            pedidos,
            status: Status::default(),
            conexao: Conexao::Carregando,
            cores: [COR_INICIAL; 4],
            zona: 0,
            aviso: None,
            mexeu_no_brilho: None,
            escolha: None,
            geracao_de_envio: 0,
            apagando: None,
            desde: Instant::now(),
            hex,
            nome,
            seletor,
            brilho,
            velocidade,
            _assinaturas: assinaturas,
        }
    }

    fn receber(&mut self, resposta: Resposta, window: &mut Window, cx: &mut Context<Self>) {
        match resposta {
            Resposta::Status(status) => {
                self.conexao = Conexao::Ativa;
                if let Some(cores) = status.luz.and_then(Luz::cores) {
                    self.cores = cores;
                }
                self.status = status;
                self.resolver_escolha();
                self.sincronizar(window, cx);
            }
            Resposta::Recusado(motivo) => {
                if self.escolha.is_some_and(|e| e.enviada) {
                    self.escolha = None;
                }
                self.avisar(format!("Comando recusado: {motivo}"));
            }
            Resposta::Falha(falha) => {
                self.conexao = Conexao::Fora(falha);
                self.status = Status::default();
                self.escolha = None;
            }
        }
        cx.notify();
    }

    fn resolver_escolha(&mut self) {
        let Some(escolha) = self.escolha else {
            return;
        };
        let confirmada = escolha.enviada && self.status.velocidade == Some(escolha.ms);
        if confirmada || escolha.vencida() {
            self.escolha = None;
        }
    }

    /// Leva o estado aos campos, sem tirar da mão do usuário o que ele está editando.
    fn sincronizar(&self, window: &mut Window, cx: &mut Context<Self>) {
        let cor = self.cor_ativa();
        let texto = format!("#{cor}");
        self.hex.update(cx, |campo, cx| {
            if !campo.focus_handle(cx).is_focused(window) && campo.value() != texto {
                campo.set_value(texto, window, cx);
            }
        });
        self.seletor.update(cx, |seletor, cx| {
            if !seletor.is_open() {
                seletor.set_value(rgb(cor.0), window, cx);
            }
        });
        if self.mexeu_no_brilho.is_none_or(|t| t.elapsed() > ARRASTO) {
            let brilho = f32::from(self.brilho_atual());
            self.brilho
                .update(cx, |barra, cx| barra.set_value(brilho, window, cx));
        }
        if self.escolha.is_none()
            && let Some(ms) = self.status.velocidade
        {
            let indice = velocidade::indice_do_ms(ms);
            self.velocidade
                .update(cx, |barra, cx| barra.set_value(indice, window, cx));
        }
    }

    pub(crate) const fn conectado(&self) -> bool {
        matches!(self.conexao, Conexao::Ativa)
    }

    pub(crate) fn paleta(&self) -> Paleta {
        theme::paleta(self.status.modo, self.conectado())
    }

    pub(crate) fn decorrido(&self) -> Duration {
        self.desde.elapsed()
    }

    fn pede_pulso(&self) -> bool {
        matches!(self.conexao, Conexao::Carregando) || self.status.corte == Some(true)
    }

    fn quadro(&self, window: &Window, cx: &mut Context<Self>) -> Duration {
        let efeito = self.efeito().filter(|_| self.conectado());
        let periodo = animacao::periodo(self.pede_pulso(), efeito, self.velocidade_atual());
        match periodo {
            Some(periodo) if window.is_window_active() => {
                cx.notify();
                periodo
            }
            _ => animacao::OCIOSO,
        }
    }

    pub(crate) fn aviso(&self) -> Option<&str> {
        self.aviso
            .as_ref()
            .filter(|(_, desde)| desde.elapsed() < AVISO)
            .map(|(texto, _)| texto.as_str())
    }

    fn avisar(&mut self, texto: String) {
        self.aviso = Some((texto, Instant::now()));
    }

    pub(crate) fn cor_ativa(&self) -> Cor {
        self.cores.get(self.zona).copied().unwrap_or(COR_INICIAL)
    }

    pub(crate) fn efeito(&self) -> Option<Efeito> {
        self.status.luz.map(Luz::efeito)
    }

    pub(crate) fn brilho_atual(&self) -> u8 {
        if self.status.luz == Some(Luz::Apagada) {
            0
        } else {
            self.status.brilho.unwrap_or(100)
        }
    }

    fn pedir(&self, pedido: Pedido) {
        if let Err(err) = self.pedidos.send(pedido) {
            warn(&format!("a consulta ao serviço parou: {err}"));
        }
    }

    pub(crate) fn reconectar(&self) {
        self.pedir(Pedido::Consultar);
    }

    pub(crate) fn escolher_modo(&mut self, modo: Modo, cx: &mut Context<Self>) {
        if !self.conectado() {
            return;
        }
        self.status.modo = Some(modo);
        self.pedir(Pedido::Comando(format!("modo {}", modo.palavra())));
        cx.notify();
    }

    pub(crate) fn escolher_curva(&mut self, curva: Curva, cx: &mut Context<Self>) {
        let Some(comando) = curva.comando().filter(|_| self.conectado()) else {
            return;
        };
        self.status.curva = Some(curva);
        self.pedir(Pedido::Comando(comando.to_owned()));
        cx.notify();
    }

    pub(crate) fn nome_do_perfil(&self, cx: &App) -> String {
        perfil::normalizar(self.nome.read(cx).value().as_ref())
    }

    pub(crate) fn usar_perfil(&mut self, nome: &str, cx: &mut Context<Self>) {
        if !self.conectado() {
            return;
        }
        self.apagando = None;
        self.status.perfil = Some(nome.to_owned());
        self.pedir(Pedido::Comando(format!("perfil usar {nome}")));
        cx.notify();
    }

    pub(crate) fn salvar_perfil(&self, cx: &mut Context<Self>) {
        let nome = self.nome_do_perfil(cx);
        let existentes = self.status.perfis.as_deref().unwrap_or_default();
        let grava = matches!(
            perfil::gravacao(&nome, existentes),
            Gravacao::Nova | Gravacao::Substitui
        );
        if !self.conectado() || !grava {
            return;
        }
        self.pedir(Pedido::Comando(format!("perfil salvar {nome}")));
        cx.notify();
    }

    pub(crate) fn apagando_agora(&self, nome: &str) -> bool {
        self.apagando
            .as_ref()
            .is_some_and(|(apagando, desde)| apagando == nome && desde.elapsed() < CONFIRMACAO)
    }

    pub(crate) fn apagar_perfil(&mut self, nome: &str, cx: &mut Context<Self>) {
        if !self.conectado() {
            return;
        }
        if self.apagando_agora(nome) {
            self.apagando = None;
            self.pedir(Pedido::Comando(format!("perfil apagar {nome}")));
            if let Some(lista) = self.status.perfis.as_mut() {
                lista.retain(|salvo| salvo != nome);
            }
        } else {
            self.apagando = Some((nome.to_owned(), Instant::now()));
        }
        cx.notify();
    }

    fn ao_digitar_nome(
        &mut self,
        campo: &Entity<InputState>,
        evento: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match evento {
            InputEvent::Change => {
                let texto = campo.read(cx).value().to_string();
                let normal = perfil::normalizar(&texto);
                if normal != texto {
                    campo.update(cx, |campo, cx| campo.set_value(normal, window, cx));
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => self.salvar_perfil(cx),
            InputEvent::Blur | InputEvent::Focus => {}
        }
    }
}
