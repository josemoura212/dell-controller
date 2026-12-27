use std::time::Instant;

use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{Context, Entity, Rgba, Window};

use super::Painel;
use crate::servico::Pedido;
use crate::status::{Cor, Efeito, Luz, arredondar};

impl Painel {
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

    pub(super) fn ao_arrastar_brilho(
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

    pub(super) fn ao_escolher_no_seletor(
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

    pub(super) fn ao_digitar_hex(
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
