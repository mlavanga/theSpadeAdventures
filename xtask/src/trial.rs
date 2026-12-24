//! Starts the server of a finished package and asks it for the game. So whoever makes a package, on whichever system, knows that it runs.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::files;

/// What a browser needs before anything else, and the saved game.
const FILES: [&str; 6] = [
    "/",
    "/boot.js",
    "/gl/thespade.js",
    "/gl/thespade_bg.wasm",
    "/assets/data/hero.ron",
    "/api/health",
];
/// Longest wait for one answer.
const PATIENCE: Duration = Duration::from_secs(20);

/// A server that ends with its trial.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Where the server keeps what it writes during the trial: the package stays as it is.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = files::remove_folder(&self.0);
    }
}

fn place() -> PathBuf {
    std::env::temp_dir().join(format!("thespade-trial-{}", std::process::id()))
}

/// Runs the program from an empty folder, where it finds nothing but what lies beside it.
pub fn server(program: &Path) -> Result<()> {
    // Declared before the server, so it goes after it.
    let folder = Folder(place());
    let folder = &folder.0;
    files::create_folder(folder)?;
    let mut command = Command::new(program);
    command.current_dir(folder).args(["--port", "0", "--data"]);
    command
        .arg(folder.join("data"))
        .arg("--config")
        .arg(folder.join("thespade.toml"));
    // Nobody else has to reach it, so no firewall asks whether that is allowed.
    command.env("THESPADE_SERVER_BIND", Ipv4Addr::LOCALHOST.to_string());
    command.stdin(Stdio::null()).stdout(Stdio::piped());
    let server = command.spawn();
    let mut server = Server(server.with_context(|| format!("cannot start {}", program.display()))?);
    let said = server.0.stdout.take().context("the server cannot be heard")?;
    let mut lines = BufReader::new(said).lines().map_while(Result::ok);
    let port = lines.find_map(|line| port(&line));
    // Somebody has to listen to the end, or the server breaks down with its next line.
    std::thread::spawn(move || lines.for_each(drop));
    let port = port.with_context(|| format!("{} has ended instead of serving", program.display()))?;
    FILES.iter().try_for_each(|file| ask(port, file))
}

/// From the line with the address for this computer.
fn port(line: &str) -> Option<u16> {
    line.split_once("http://localhost:")?.1.trim().parse().ok()
}

fn ask(port: u16, file: &str) -> Result<()> {
    let ask = || -> std::io::Result<Vec<u8>> {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        stream.set_read_timeout(Some(PATIENCE))?;
        write!(
            stream,
            "GET {file} HTTP/1.1\r\nhost: localhost:{port}\r\nconnection: close\r\n\r\n"
        )?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer)?;
        Ok(answer)
    };
    let answer = ask().with_context(|| format!("no answer for {file}"))?;
    let status = answer.split(|byte| *byte == b'\r').next().unwrap_or_default();
    if status != b"HTTP/1.1 200 OK" {
        bail!("the server answers {file} with {}", String::from_utf8_lossy(status));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn the_address_is_found_among_everything_else() {
        assert_eq!(port("  Su questo computer:       http://localhost:38311"), Some(38311));
        assert_eq!(port("  Sugli altri dispositivi:  http://192.168.0.107:38311"), None);
        assert_eq!(port("TheSpade Adventures è pronto. Buona avventura!"), None);
    }

    #[test]
    fn a_file_that_does_not_come_is_named() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for status in ["200 OK", "404 Not Found"] {
                let mut stream = listener.accept().unwrap().0;
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while !lines.next().unwrap().unwrap().is_empty() {}
                write!(stream, "HTTP/1.1 {status}\r\n\r\n").unwrap();
            }
        });
        ask(port, "/").unwrap();
        let error = ask(port, "/boot.js").unwrap_err().to_string();
        assert_eq!(error, "the server answers /boot.js with HTTP/1.1 404 Not Found");
        server.join().unwrap();
        assert!(
            ask(port, "/gl/thespade.js")
                .unwrap_err()
                .to_string()
                .contains("/gl/thespade.js")
        );
    }

    #[test]
    fn a_program_that_serves_nothing_fails_the_trial() {
        let missing = server(Path::new("no-such-server")).unwrap_err().to_string();
        assert_eq!(missing, "cannot start no-such-server");
        assert!(!place().exists(), "and leaves nothing behind");
    }
}
