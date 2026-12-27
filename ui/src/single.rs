//! A segunda execução pede à primeira que mostre a janela e sai.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use std::time::Duration;

const MOSTRAR: &str = "mostrar";
const LIMITE: Duration = Duration::from_secs(1);

/// `false`: já há uma janela aberta, que foi chamada para a frente.
pub(crate) fn claim(path: &Path, on_show: impl Fn() + Send + 'static) -> io::Result<bool> {
    // Duas tentativas: se outra execução ganhar o `bind` entre o nosso `connect` e o nosso `bind`, ela já atende.
    for _ in 0..2 {
        match UnixStream::connect(path) {
            Ok(mut stream) => {
                writeln!(stream, "{MOSTRAR}")?;
                return Ok(false);
            }
            // Arquivo sem ninguém escutando é sobra de uma execução anterior.
            Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => {
                std::fs::remove_file(path)?;
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
        }
        match UnixListener::bind(path) {
            Ok(listener) => {
                serve(listener, on_show)?;
                return Ok(true);
            }
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {}
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AddrInUse,
        format!("o soquete {} está ocupado", path.display()),
    ))
}

fn serve(listener: UnixListener, on_show: impl Fn() + Send + 'static) -> io::Result<()> {
    thread::Builder::new()
        .name("instancia-unica".to_owned())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream.and_then(ler) {
                    Ok(linha) if linha.trim_end() == MOSTRAR => on_show(),
                    Ok(_) => {}
                    Err(err) => crate::warn(&format!("instância única: {err}")),
                }
            }
        })
        .map(drop)
}

fn ler(stream: UnixStream) -> io::Result<String> {
    // Sem o limite, um cliente que conecta e não escreve prende a thread e o próximo "mostrar" espera.
    stream.set_read_timeout(Some(LIMITE))?;
    let mut linha = String::new();
    BufReader::new(stream.take(64)).read_line(&mut linha)?;
    Ok(linha)
}
