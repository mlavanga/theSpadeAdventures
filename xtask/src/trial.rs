//! Starts the programs of a finished package as a computer does that has never seen them: with an empty home folder. The server has to give out
//! the game, and the desktop program has to run for a while. So whoever makes a package, on whichever system, knows that it starts.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::native::{GAME, SERVER, System};
use crate::{archive, files, screen};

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
/// So long the desktop program has to run. Its title is there after half of that.
const A_WHILE: Duration = Duration::from_secs(20);
/// Variables that name another place than the home folder for what a program keeps.
const ELSEWHERE: [&str; 5] = [
    "THESPADE_STORAGE_FOLDER",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
];
/// An error in the log that says nothing about the game: the computer was too busy to feed the sound card in time.
const EXCUSED: &str = "audio stream error";

/// A folder that goes with the trial.
struct Folder(PathBuf);

impl Folder {
    /// An empty one inside another.
    fn new(around: &Path) -> Result<Self> {
        let place = Self::place(around);
        files::remove_folder(&place)?;
        files::create_folder(&place)?;
        Ok(Self(place))
    }

    /// With a name that nobody else uses.
    fn place(around: &Path) -> PathBuf {
        around.join(format!("thespade-trial-{}", std::process::id()))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = files::remove_folder(&self.0);
    }
}

/// Tries what comes out of an archive, unpacked beside it into an empty folder.
pub fn archive(archive: &Path, system: System) -> Result<()> {
    let around = archive.parent().with_context(|| archive.display().to_string())?;
    let place = Folder::new(around)?;
    archive::unpack(archive, &place.0)?;
    println!("trying what comes out of the archive, in an empty folder");
    package(&place.0.join(format!("TheSpade-{}", system.name())), system)
}

/// Tries both programs of a package. Whatever they write goes somewhere else: the package stays as it is.
pub fn package(folder: &Path, system: System) -> Result<()> {
    // Declared before the server, so it goes after it.
    let place = Folder::new(&std::env::temp_dir())?;
    let home = place.0.join("home");
    files::create_folder(&home)?;
    let server = Server::start(&folder.join(system.program(SERVER)), &place.0, &home)?;
    FILES.iter().try_for_each(|file| ask(server.port, file))?;
    println!("the server starts and gives out the game");
    match screen::invisible() {
        Some(screen) => {
            let said = game(screen, &folder.join(system.program(GAME)), &home, A_WHILE)?;
            print!("{said}");
            println!("the desktop program ran for {} s without an error", A_WHILE.as_secs());
        }
        None => println!(
            "the desktop program was not started: that needs a screen that nobody sees, on Linux with KDE Plasma"
        ),
    }
    server.end()
}

/// A server that ends with its trial.
struct Server {
    child: Child,
    port: u16,
    /// Collects what it reports, until it ends.
    errors: Option<JoinHandle<String>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// Runs the program in a folder where it finds nothing but what lies beside itself.
    fn start(program: &Path, place: &Path, home: &Path) -> Result<Self> {
        let mut command = Command::new(program);
        command.current_dir(place).args(["--port", "0"]);
        command.arg("--data").arg(place.join("data"));
        command.arg("--config").arg(place.join("thespade.toml"));
        command.env("HOME", home);
        // Nobody else has to reach it, so no firewall asks whether that is allowed.
        command.env("THESPADE_SERVER_BIND", Ipv4Addr::LOCALHOST.to_string());
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = command
            .spawn()
            .with_context(|| format!("cannot start {}", program.display()))?;
        let mut server = Self {
            child,
            port: 0,
            errors: None,
        };
        if let Some(errors) = server.child.stderr.take() {
            let read = || std::io::read_to_string(errors).unwrap_or_default();
            server.errors = Some(std::thread::spawn(read));
        }
        let said = server.child.stdout.take().into_iter();
        let mut lines = said.flat_map(|said| BufReader::new(said).lines()).map_while(Result::ok);
        let Some(port) = lines.find_map(|line| port(&line)) else {
            bail!(
                "{} has ended instead of serving:\n{}",
                program.display(),
                server.errors()
            )
        };
        server.port = port;
        // It would break down if nobody took what else it says.
        std::thread::spawn(move || lines.for_each(drop));
        Ok(server)
    }

    /// Fails if it does not answer any more, or has reported anything meanwhile.
    fn end(mut self) -> Result<()> {
        ask(self.port, FILES[0])?;
        let errors = self.errors();
        if !errors.is_empty() {
            bail!("the server runs, but reports errors:\n{errors}");
        }
        Ok(())
    }

    /// Stops it and says what it has reported.
    fn errors(&mut self) -> String {
        let _ = self.child.kill();
        let errors = self.errors.take().and_then(|errors| errors.join().ok());
        errors.unwrap_or_default()
    }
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

/// Runs the desktop program on a screen that is opened with the command `screen`, and ends it after a while like Ctrl+C. Fails if it ends of its
/// own accord or reports an error. Says what it has said. It starts in the empty home folder: what it does not find beside itself, it looks for
/// where it is started, and in the folder of the project it would find it.
fn game(mut screen: Command, program: &Path, home: &Path, a_while: Duration) -> Result<String> {
    /// How `timeout` says that the program was still running.
    const STILL_RUNNING: i32 = 124;
    screen.current_dir(home).arg("env");
    screen.args(ELSEWHERE.iter().flat_map(|name| ["-u", name]));
    screen.arg(format!("HOME={}", home.display()));
    // Without "--foreground" the program gets a second Ctrl+C, meant for its whole group, and the engine reports that as an error.
    screen.args(["timeout", "--foreground", "--signal=INT", "--kill-after=10"]);
    screen.arg(a_while.as_secs_f32().to_string()).arg(program);
    let output = screen.output().context("cannot start the invisible screen")?;
    let said = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    if output.status.code() != Some(STILL_RUNNING) {
        let why = if said.is_empty() {
            "It has told why in a window that nobody has seen. Start it yourself to read that"
        } else {
            &said
        };
        bail!("{} does not run for long: {}\n{why}", program.display(), output.status);
    }
    let is_error = |line: &&str| (line.contains("ERROR") && !line.contains(EXCUSED)) || line.contains("panicked at");
    let errors: Vec<&str> = said.lines().filter(is_error).collect();
    if !errors.is_empty() {
        bail!("the desktop program runs, but reports errors:\n{}", errors.join("\n"));
    }
    Ok(said.into_owned())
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

    /// A server that gives these answers, one after the other, and its port.
    fn answers(answers: &'static [&str]) -> (JoinHandle<()>, u16) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for status in answers {
                let mut stream = listener.accept().unwrap().0;
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while !lines.next().unwrap().unwrap().is_empty() {}
                write!(stream, "HTTP/1.1 {status}\r\n\r\n").unwrap();
            }
        });
        (server, port)
    }

    #[test]
    fn a_file_that_does_not_come_is_named() {
        let (server, port) = answers(&["200 OK", "404 Not Found"]);
        ask(port, "/").unwrap();
        let error = ask(port, "/boot.js").unwrap_err().to_string();
        assert_eq!(error, "the server answers /boot.js with HTTP/1.1 404 Not Found");
        server.join().unwrap();
        let error = ask(port, "/gl/thespade.js").unwrap_err().to_string();
        assert!(error.contains("/gl/thespade.js"), "{error}");
    }

    #[test]
    fn a_folder_without_programs_fails_the_trial() {
        let folder = tempfile::tempdir().unwrap();
        let missing = package(folder.path(), System::Linux).unwrap_err().to_string();
        assert!(
            missing.starts_with("cannot start ") && missing.ends_with(SERVER),
            "{missing}"
        );
        assert!(
            !Folder::place(&std::env::temp_dir()).exists(),
            "and leaves nothing behind"
        );
    }

    /// A program that this test makes. Another process writes it: Linux does not run a file that somebody has open for writing, and whatever
    /// another test starts meanwhile would keep it open for a moment.
    #[cfg(target_os = "linux")]
    fn script(folder: &Path, name: &str, lines: &str) -> PathBuf {
        let file = folder.join(name);
        let write = r#"printf '#!/bin/sh\n%s\n' "$1" > "$0" && chmod +x "$0""#;
        let made = Command::new("sh").args(["-c", write]).arg(&file).arg(lines).status();
        assert!(made.unwrap().success());
        file
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_server_that_ends_at_once_or_reports_an_error_fails_the_trial() {
        let folder = tempfile::tempdir().unwrap();
        let start = |lines: &str| Server::start(&script(folder.path(), "server", lines), folder.path(), folder.path());
        let error = start("echo 'la porta 1 è occupata' >&2; exit 1")
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.ends_with("has ended instead of serving:\nla porta 1 è occupata\n"),
            "{error}"
        );
        for (report, is_fine) in [("", true), ("echo 'non posso salvare' >&2;", false)] {
            let (server, port) = answers(&["200 OK"]);
            let trial = start(&format!(
                "{report} echo '  Su questo computer:  http://localhost:{port}'; exec sleep 60"
            ));
            let end = trial.unwrap().end().map_err(|error| error.to_string());
            assert_eq!(end.is_ok(), is_fine, "{end:?}");
            assert!(is_fine || end.unwrap_err().contains("non posso salvare"));
            server.join().unwrap();
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_game_that_ends_or_reports_an_error_fails_the_trial() {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().join("home sweet home");
        files::create_folder(&home).unwrap();
        // `nice` stands for the screen: it runs what follows as well.
        let play = |lines: &str| {
            let program = script(folder.path(), "game", lines);
            game(Command::new("nice"), &program, &home, Duration::from_millis(400)).map_err(|error| error.to_string())
        };
        let said = play(r#"echo "home is $HOME, data ${XDG_DATA_HOME:-nowhere}"; exec sleep 60"#).unwrap();
        assert_eq!(said, format!("home is {}, data nowhere\n", home.display()));
        let error = play("echo no graphics card >&2; exit 3").unwrap_err();
        assert!(
            error.contains("does not run for long: exit status: 3\nno graphics card"),
            "{error}"
        );
        let error = play("exit 1").unwrap_err();
        assert!(error.contains("exit status: 1\nIt has told why in a window"), "{error}");
        let error = play("echo 'ERROR ts_app: the forest is lost'; exec sleep 60").unwrap_err();
        assert!(
            error.ends_with("reports errors:\nERROR ts_app: the forest is lost"),
            "{error}"
        );
        let busy = "2026-12-24T02:24:03Z ERROR rodio::stream: audio stream error: Buffer underrun/overrun occurred.";
        assert_eq!(
            play(&format!("echo '{busy}'; exec sleep 60")).unwrap(),
            format!("{busy}\n")
        );
    }

    /// The game looks for its assets beside itself, and then in the folder where it is started (`files` in `crates/app/src/native.rs`). In the
    /// one of the project it finds them, so a package that has lost its own would pass.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_game_is_started_where_it_finds_nothing_of_the_project() {
        let folder = tempfile::tempdir().unwrap();
        let program = script(folder.path(), "game", "pwd; exec sleep 60");
        let said = game(
            Command::new("nice"),
            &program,
            folder.path(),
            Duration::from_millis(400),
        )
        .unwrap();
        assert_ne!(Path::new(said.trim()), std::env::current_dir().unwrap());
    }
}
