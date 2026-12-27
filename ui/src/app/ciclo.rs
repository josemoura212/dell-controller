use std::time::Instant;

use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{Context, Entity, Window};
use smol::Timer;

use super::{Escolha, PAUSA_DO_ENVIO, Painel};
use crate::servico::Pedido;
use crate::status::Efeito;
use crate::velocidade::{self, MAXIMO_SALVAS, Velocidade};

impl Painel {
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

    pub(super) fn ao_mexer_na_velocidade(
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
}
