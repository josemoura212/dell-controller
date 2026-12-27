use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState, ValueMapping};
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, Rgba, Subscription, Window, rgb,
};
use smol::Timer;
use smol::channel::Receiver;

use crate::perfil::{self, Gravacao};
use crate::servico::{Falha, Pedido, Resposta};
use crate::status::{Cor, Curva, Efeito, Luz, Modo, Status, arredondar};
use crate::theme::{self, COR_INICIAL, Destaque};
use crate::velocidade::{self, MAXIMO_SALVAS, Velocidade};
use crate::warn;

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

    pub(crate) fn destaque(&self) -> Destaque {
        theme::destaque(self.status.modo, self.conectado())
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

    pub(crate) fn velocidade_liberada(&self) -> bool {
        self.conectado() && self.efeito().is_some_and(Efeito::usa_velocidade)
    }

    pub(crate) fn slider_de_velocidade_liberado(&self) -> bool {
        self.velocidade_liberada() && self.status.velocidades.is_some()
    }

    pub(crate) fn velocidade_atual(&self) -> Option<u16> {
        self.escolha.map(|e| e.ms).or(self.status.velocidade)
    }

    pub(crate) fn velocidades_salvas(&self) -> &[u16] {
        self.status.velocidades.as_deref().unwrap_or_default()
    }

    pub(crate) fn pode_salvar_velocidade(&self) -> bool {
        let salvas = self.velocidades_salvas();
        self.slider_de_velocidade_liberado()
            && salvas.len() < MAXIMO_SALVAS
            && self
                .velocidade_atual()
                .is_some_and(|ms| !velocidade::e_pronta(ms) && !salvas.contains(&ms))
    }

    pub(crate) fn escolher_velocidade(
        &mut self,
        velocidade: Velocidade,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.velocidade_liberada() {
            return;
        }
        let comando = format!("velocidade {}", velocidade.palavra());
        self.pedir(Pedido::Comando(comando));
        self.fixar_velocidade(velocidade.ms(), window, cx);
    }

    pub(crate) fn escolher_velocidade_salva(
        &mut self,
        ms: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.slider_de_velocidade_liberado() {
            return;
        }
        self.pedir(Pedido::Comando(format!("velocidade {ms}")));
        self.fixar_velocidade(ms, window, cx);
    }

    fn fixar_velocidade(&mut self, ms: u16, window: &mut Window, cx: &mut Context<Self>) {
        self.geracao_de_envio = self.geracao_de_envio.wrapping_add(1);
        self.escolha = Some(Escolha {
            ms,
            desde: Instant::now(),
            solta: true,
            enviada: true,
        });
        let indice = velocidade::indice_do_ms(ms);
        self.velocidade
            .update(cx, |barra, cx| barra.set_value(indice, window, cx));
        cx.notify();
    }

    pub(crate) fn salvar_velocidade(&mut self, cx: &mut Context<Self>) {
        let Some(atual) = self
            .velocidade_atual()
            .filter(|_| self.pode_salvar_velocidade())
        else {
            return;
        };
        self.geracao_de_envio = self.geracao_de_envio.wrapping_add(1);
        self.enviar_escolha_pendente();
        self.pedir(Pedido::Comando("velocidade salvar".to_owned()));
        if let Some(lista) = self.status.velocidades.as_mut() {
            lista.push(atual);
        }
        cx.notify();
    }

    pub(crate) fn esquecer_velocidade(&mut self, ms: u16, cx: &mut Context<Self>) {
        if !self.slider_de_velocidade_liberado() {
            return;
        }
        self.pedir(Pedido::Comando(format!("velocidade esquecer {ms}")));
        if let Some(lista) = self.status.velocidades.as_mut() {
            lista.retain(|&salva| salva != ms);
        }
        cx.notify();
    }

    fn enviar_escolha_pendente(&mut self) {
        let Some(escolha) = self.escolha.filter(|e| !e.enviada) else {
            return;
        };
        if self.slider_de_velocidade_liberado() {
            self.pedir(Pedido::Comando(format!("velocidade {}", escolha.ms)));
            self.escolha = Some(Escolha {
                enviada: true,
                ..escolha
            });
        } else {
            self.escolha = None;
        }
    }

    fn agendar_envio_da_velocidade(&mut self, window: &Window, cx: &Context<Self>) {
        self.geracao_de_envio = self.geracao_de_envio.wrapping_add(1);
        let geracao = self.geracao_de_envio;
        cx.spawn_in(window, async move |this, cx| {
            Timer::after(PAUSA_DO_ENVIO).await;
            let _ = this.update_in(cx, |this, _, cx| {
                if this.geracao_de_envio == geracao {
                    this.enviar_escolha_pendente();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn ao_mexer_na_velocidade(
        &mut self,
        _: &Entity<SliderState>,
        evento: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.slider_de_velocidade_liberado() {
            return;
        }
        let (valor, solta) = match evento {
            SliderEvent::Change(valor) => (valor, false),
            SliderEvent::Release(valor) => (valor, true),
        };
        self.escolha = Some(Escolha {
            ms: velocidade::ms_do_indice(valor.end()),
            desde: Instant::now(),
            solta,
            enviada: false,
        });
        if solta {
            self.agendar_envio_da_velocidade(window, cx);
        }
        cx.notify();
    }

    fn aplicar_luz(&mut self, luz: Luz, window: &mut Window, cx: &mut Context<Self>) {
        if !self.conectado() {
            return;
        }
        self.status.luz = Some(luz);
        self.pedir(Pedido::Comando(luz.comando()));
        self.sincronizar(window, cx);
        cx.notify();
    }

    pub(crate) fn escolher_efeito(
        &mut self,
        efeito: Efeito,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let luz = Luz::montar(efeito, self.cores, self.cor_ativa());
        if let Some(cores) = luz.cores() {
            self.cores = cores;
        }
        self.aplicar_luz(luz, window, cx);
    }

    pub(crate) fn escolher_cor(&mut self, cor: Cor, window: &mut Window, cx: &mut Context<Self>) {
        let efeito = self
            .efeito()
            .filter(|e| e.usa_cor())
            .unwrap_or(Efeito::Fixa);
        if efeito == Efeito::Zonas {
            if let Some(zona) = self.cores.get_mut(self.zona) {
                *zona = cor;
            }
        } else {
            self.cores = [cor; 4];
        }
        self.aplicar_luz(Luz::montar(efeito, self.cores, cor), window, cx);
    }

    pub(crate) fn aplicar_em_todas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cores = [self.cor_ativa(); 4];
        self.aplicar_luz(Luz::Zonas(self.cores), window, cx);
    }

    pub(crate) fn escolher_zona(
        &mut self,
        zona: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.zona = zona;
        self.sincronizar(window, cx);
        cx.notify();
    }

    fn definir_brilho(&mut self, brilho: u8, window: &mut Window, cx: &mut Context<Self>) {
        if !self.conectado() {
            return;
        }
        self.mexeu_no_brilho = Some(Instant::now());
        let religar = brilho > 0 && self.status.luz == Some(Luz::Apagada);
        self.status.brilho = Some(brilho);
        if religar {
            self.aplicar_luz(Luz::Fixa(self.cor_ativa()), window, cx);
        }
        self.pedir(Pedido::Comando(format!("brilho {brilho}")));
        cx.notify();
    }

    pub(crate) fn passo_do_brilho(
        &mut self,
        passo: i8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let brilho = self.brilho_atual().saturating_add_signed(passo).min(100);
        self.brilho.update(cx, |barra, cx| {
            barra.set_value(f32::from(brilho), window, cx);
        });
        self.definir_brilho(brilho, window, cx);
    }

    fn ao_arrastar_brilho(
        &mut self,
        _: &Entity<SliderState>,
        evento: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let SliderEvent::Change(valor) = evento {
            self.definir_brilho(arredondar(valor.start(), 100), window, cx);
        }
    }

    fn ao_escolher_no_seletor(
        &mut self,
        _: &Entity<ColorPickerState>,
        evento: &ColorPickerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let ColorPickerEvent::Change(Some(tom)) = evento {
            let canais = Rgba::from(*tom);
            let cor = Cor::de_canais(canais.r, canais.g, canais.b);
            self.escolher_cor(cor, window, cx);
        }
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

    fn ao_digitar_hex(
        &mut self,
        campo: &Entity<InputState>,
        evento: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texto = campo.read(cx).value();
        match evento {
            InputEvent::Change => {
                if let Some(cor) = Cor::ler(&texto).filter(|&cor| cor != self.cor_ativa()) {
                    self.escolher_cor(cor, window, cx);
                }
            }
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                if !texto.is_empty() && Cor::ler(&texto).is_none() {
                    self.avisar("Cor inválida. Use 6 dígitos hex (ex.: 5CC8FF).".to_owned());
                    cx.notify();
                }
            }
            InputEvent::Focus => {}
        }
    }
}
