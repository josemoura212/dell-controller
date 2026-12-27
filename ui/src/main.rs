mod animacao;
mod app;
mod perfil;
mod recursos;
mod servico;
mod single;
mod status;
mod telas;
mod theme;
mod velocidade;

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process::{self, ExitCode, Stdio};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    App, AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use smol::channel::{Receiver, Sender};

use crate::app::Painel;
use crate::recursos::Recursos;

const TITULO: &str = "Dell Controller";
const APP_ID: &str = "dell-ui";
// A fonte padrão do sistema costuma ser variável, e o gpui a desenha sempre no peso normal.
const FONTES_COM_NEGRITO: [&str; 3] = ["Liberation Sans", "Noto Sans", "DejaVu Sans"];
const LARGURA_INICIAL: f32 = 900.;
const ALTURA_INICIAL: f32 = 600.;

fn main() -> ExitCode {
    let (mostrar, pedidos_de_mostrar) = smol::channel::unbounded();
    match instancia_unica(mostrar) {
        Ok(true) => {}
        Ok(false) => return ExitCode::SUCCESS,
        Err(err) => warn(&format!("instância única desligada: {err}")),
    }
    gpui_kit::application()
        .with_assets(Recursos)
        .run(move |cx| iniciar(pedidos_de_mostrar, cx));
    ExitCode::SUCCESS
}

fn instancia_unica(mostrar: Sender<()>) -> io::Result<bool> {
    // Fora de uma sessão gráfica não há pasta só do usuário; um soquete em /tmp ficaria ao alcance de outros.
    let pasta = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR ausente"))?;
    single::claim(&pasta.join("dell-ui.sock"), move || {
        if let Err(err) = mostrar.send_blocking(()) {
            warn(&format!("pedido de mostrar a janela perdido: {err}"));
        }
    })
}

fn iniciar(pedidos_de_mostrar: Receiver<()>, cx: &mut App) {
    gpui_kit::init(cx);
    Theme::change(ThemeMode::Dark, None, cx);
    escolher_fonte(cx);
    let (pedidos, respostas) = match servico::iniciar() {
        Ok(canais) => canais,
        Err(err) => {
            warn(&format!("não iniciei a consulta ao serviço: {err}"));
            cx.quit();
            return;
        }
    };
    let tamanho = size(px(LARGURA_INICIAL), px(ALTURA_INICIAL));
    let limites = Bounds::centered(None, tamanho, cx);
    gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(limites)),
            window_min_size: Some(tamanho),
            titlebar: Some(TitlebarOptions {
                title: Some(TITULO.into()),
                ..Default::default()
            }),
            app_id: Some(APP_ID.to_owned()),
            ..Default::default()
        },
        cx,
        move |window, cx| cx.new(|cx| Painel::new(pedidos, respostas, window, cx)),
    )
    .detach_and_log_err(cx);
    cx.spawn(async move |cx| {
        while pedidos_de_mostrar.recv().await.is_ok() {
            cx.update(mostrar_janela);
        }
    })
    .detach();
}

fn escolher_fonte(cx: &mut App) {
    let instaladas = cx.text_system().all_font_names();
    let fonte = FONTES_COM_NEGRITO
        .into_iter()
        .find(|fonte| instaladas.iter().any(|nome| nome == fonte));
    if let Some(fonte) = fonte {
        Theme::global_mut(cx).font_family = fonte.into();
    }
}

fn mostrar_janela(cx: &mut App) {
    let Some(janela) = cx.windows().first().copied() else {
        return;
    };
    match janela.update(cx, |_, window, _| window.activate_window()) {
        Ok(()) => focar_no_hyprland(),
        Err(err) => warn(&format!("a janela não veio para a frente: {err:#}")),
    }
}

/// O pedido de ativação do Wayland sai sem o toque recente que o Hyprland exige, e a janela fica atrás.
fn focar_no_hyprland() {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let dispatch = format!("hl.dsp.focus({{ window = \"pid:{}\" }})", process::id());
    std::thread::spawn(move || {
        let status = process::Command::new("hyprctl")
            .args(["dispatch", &dispatch])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if let Err(err) = status {
            warn(&format!("hyprctl não rodou: {err}"));
        }
    });
}

pub(crate) fn warn(mensagem: &str) {
    let _ = writeln!(io::stderr(), "dell-ui: {mensagem}");
}
