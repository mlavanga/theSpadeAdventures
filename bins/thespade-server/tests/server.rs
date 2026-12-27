//! The real program, asked over the network like a browser does.

#![expect(clippy::unwrap_used, reason = "the helpers of a test may stop it")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::marker::PhantomData;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Barrier;

use ts_core::{Difficulty, HeroId, Progress, Quality, Settings};
use ts_save::{Document, LONGEST, SAVE, SETTINGS};

const BACKENDS: [&str; 2] = ["sqlite", "json"];

/// A folder with a small game, a configuration and room for the data.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(place.path("web/gl")).unwrap();
        fs::create_dir_all(place.path("web/assets/data")).unwrap();
        fs::write(place.path("web/index.html"), "<!doctype html><title>Prova</title>").unwrap();
        fs::write(place.path("web/404.html"), "<!doctype html><title>Non trovata</title>").unwrap();
        fs::write(place.path("web/gl/thespade.js"), "export default 1").unwrap();
        fs::write(place.path("web/gl/thespade_bg.wasm"), "\0asm".repeat(500)).unwrap();
        fs::write(place.path("secret.txt"), "outside of the web folder").unwrap();
        place
    }

    fn path(&self, path: &str) -> PathBuf {
        path.split('/')
            .fold(self.0.path().to_owned(), |folder, part| folder.join(part))
    }

    fn start(&self, backend: &str) -> Server<'_> {
        Server::start(self.command(backend))
    }

    fn command(&self, backend: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_thespade-server"));
        command
            .env("THESPADE_LANGUAGE", "it")
            .env("THESPADE_STORAGE_BACKEND", backend)
            .arg("--config")
            .arg(self.path("config/thespade.toml"))
            .arg("--web")
            .arg(self.path("web"))
            .arg("--data")
            .arg(self.path("data"))
            .args(["--port", "0"]);
        command
    }
}

/// Puts a copy of the server program where a test is going to start it.
///
/// Linux does not run a file that somebody has open for writing ("Text file busy"), and whatever the other tests start at the same moment has
/// for an instant everything open that is open here. So a file that is going to run is always written by another process. Windows has neither
/// this trouble nor `cp`.
fn copy_server(to: &Path) {
    let server = env!("CARGO_BIN_EXE_thespade-server");
    if cfg!(windows) {
        fs::copy(server, to).unwrap();
    } else {
        let copied = Command::new("cp").arg(server).arg(to).status().unwrap();
        assert!(copied.success());
    }
}

/// Makes a stand-in for a program of the desktop. Another process writes it, for the same reason.
#[cfg(target_os = "linux")]
fn write_script(to: &Path, script: &str) {
    let write = r#"printf %s "$1" > "$0" && chmod +x "$0""#;
    let written = Command::new("sh")
        .args(["-c", write])
        .arg(to)
        .arg(script)
        .status()
        .unwrap();
    assert!(written.success());
}

struct Server<'a> {
    program: Child,
    port: u16,
    /// Everything up to the line with the address
    said: String,
    /// The folder disappears with the place.
    place: PhantomData<&'a Place>,
}

impl Server<'_> {
    fn start(mut command: Command) -> Self {
        let mut program = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
        let mut lines = BufReader::new(program.stdout.take().unwrap()).lines();
        let mut said = String::new();
        let port = loop {
            let line = lines.next().expect("the server prints its address").unwrap();
            said += &format!("{line}\n");
            if let Some((_, port)) = line.split_once("http://localhost:") {
                break port.parse().unwrap();
            }
        };
        // Somebody has to read the rest, or the program would wait for ever.
        std::thread::spawn(move || lines.for_each(drop));
        Self {
            program,
            port,
            said,
            place: PhantomData,
        }
    }

    fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Answer {
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nconnection: close\r\ncontent-length: {}\r\n",
            body.len()
        );
        if !headers.iter().any(|(name, _)| *name == "host") {
            request += &format!("host: localhost:{}\r\n", self.port);
        }
        for (name, value) in headers {
            request += &format!("{name}: {value}\r\n");
        }
        self.send(&request, body)
    }

    /// The request as it is, without a header more.
    fn send(&self, request: &str, body: &[u8]) -> Answer {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.write_all(format!("{request}\r\n").as_bytes()).unwrap();
        // A server that refuses a long body may close the door before it has heard everything.
        let _ = stream.write_all(body);
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        let end = answer
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("a head");
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();
        Answer {
            status: head.split(' ').nth(1).unwrap().parse().unwrap(),
            body: answer[end + 4..].to_vec(),
            head: head.to_lowercase(),
        }
    }

    fn get(&self, path: &str) -> Answer {
        self.ask("GET", path, &[], b"")
    }

    fn save(&self, game: &Progress, seen: u64) -> Answer {
        let revision = format!("\"{seen}\"");
        let text = SAVE.write(game).to_text();
        self.ask("PUT", "/api/save", &[("if-match", &revision)], text.as_bytes())
    }
}

impl Drop for Server<'_> {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

struct Answer {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        let mut lines = self.head.lines().skip(1).filter_map(|line| line.split_once(": "));
        lines.find(|(found, _)| *found == name).map(|(_, value)| value)
    }

    fn revision(&self) -> u64 {
        self.header("etag").unwrap().trim_matches('"').parse().unwrap()
    }

    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap()
    }

    fn game(&self) -> Progress {
        SAVE.read(&Document::from_text(self.text()).unwrap()).unwrap()
    }
}

fn game(level: u32) -> Progress {
    Progress {
        level,
        place: Some([1.5, 9.25, -40.0]),
        ..Progress::new(HeroId::Ambra, Difficulty::Facile, u64::MAX)
    }
}

#[test]
fn a_game_is_stored_and_survives_the_server() {
    for backend in BACKENDS {
        let place = Place::new();
        let server = place.start(backend);
        let empty = server.get("/api/save");
        assert_eq!(
            (empty.status, empty.revision(), empty.body.len()),
            (204, 0, 0),
            "{backend}"
        );
        let first = server.save(&game(2), 0);
        assert_eq!(
            (first.status, first.revision()),
            (200, 1),
            "{backend}: {}",
            first.text()
        );
        assert_eq!(server.save(&game(3), 1).revision(), 2);
        let answer = server.get("/api/save");
        assert_eq!((answer.status, answer.revision(), answer.game()), (200, 2, game(3)));
        assert_eq!(answer.header("content-type"), Some("application/json"));
        assert_eq!(answer.header("cache-control"), Some("no-store"));
        drop(server);
        let answer = place.start(backend).get("/api/save");
        assert_eq!((answer.revision(), answer.game()), (2, game(3)), "{backend}");
    }
}

#[test]
fn a_second_device_is_told_about_the_game_of_the_first_one() {
    for backend in BACKENDS {
        let place = Place::new();
        let server = place.start(backend);
        server.save(&game(5), 0);
        let refused = server.save(&game(1), 0);
        assert_eq!(
            (refused.status, refused.revision(), refused.game()),
            (409, 1, game(5)),
            "{backend}"
        );
        assert_eq!(server.get("/api/save").game(), game(5));
        assert_eq!(server.save(&game(1), 1).status, 200, "it has seen the other game now");
        assert_eq!(
            server.ask("DELETE", "/api/save", &[("if-match", "\"1\"")], b"").status,
            409
        );
        assert_eq!(
            server.ask("DELETE", "/api/save", &[("if-match", "\"2\"")], b"").status,
            200
        );
        let refused = server.save(&game(9), 2);
        assert_eq!(
            (refused.status, refused.revision(), refused.body.len()),
            (409, 3, 0),
            "emptied meanwhile"
        );
    }
}

#[test]
fn of_two_writers_at_once_exactly_one_wins() {
    for backend in BACKENDS {
        let place = Place::new();
        // Two servers on the same data, as when somebody starts the program twice.
        let servers = [place.start(backend), place.start(backend)];
        for round in 0..6 {
            let start = Barrier::new(4);
            let mut answers: Vec<u16> = std::thread::scope(|scope| {
                let writers: Vec<_> = (0..4)
                    .map(|writer| {
                        let (server, start) = (&servers[writer % 2], &start);
                        scope.spawn(move || {
                            start.wait();
                            server.save(&game(10 * round as u32 + writer as u32 + 1), round).status
                        })
                    })
                    .collect();
                writers.into_iter().map(|writer| writer.join().unwrap()).collect()
            });
            answers.sort_unstable();
            assert_eq!(answers, [200, 409, 409, 409], "{backend}");
        }
        assert_eq!(servers[0].get("/api/save").revision(), 6);
    }
}

#[test]
fn nonsense_is_refused_and_changes_nothing() {
    let place = Place::new();
    let server = place.start("sqlite");
    server.save(&game(4), 0);
    let put = |text: &str, headers: &[(&str, &str)]| server.ask("PUT", "/api/save", headers, text.as_bytes()).status;
    let seen = [("if-match", "\"1\"")];
    let good = SAVE.write(&game(5)).to_text();
    assert_eq!(put(&good, &[]), 428, "without a revision");
    assert_eq!(put(&good, &[("if-match", "*")]), 428);
    assert_eq!(put("", &seen), 400);
    assert_eq!(put("{}", &seen), 400);
    assert_eq!(put(&good.replace("ambra", "iara"), &seen), 400, "changed on the way");
    assert_eq!(put(&good[..good.len() - 20], &seen), 400, "cut off");
    assert_eq!(put(&Document::new(1, "{}".into()).to_text(), &seen), 422, "no game");
    assert_eq!(
        put(&Document::new(99, "{}".into()).to_text(), &seen),
        422,
        "of a later version"
    );
    assert_eq!(
        server.ask("PUT", "/api/save", &seen, &[0xFF; 90]).status,
        400,
        "no text"
    );
    let long = Document::new(1, format!("{{\"hero\":\"{}\"}}", "x".repeat(LONGEST))).to_text();
    assert_eq!(put(&long, &seen), 413);
    assert_eq!(server.ask("PUT", "/api/settings", &[], long.as_bytes()).status, 413);
    assert_eq!(server.ask("POST", "/api/save", &seen, good.as_bytes()).status, 405);
    assert_eq!(server.get("/api/nothing").status, 404);
    let answer = server.get("/api/save");
    assert_eq!((answer.revision(), answer.game()), (1, game(4)));
}

#[test]
fn pages_from_elsewhere_can_change_nothing() {
    let place = Place::new();
    let server = place.start("json");
    let own = format!("localhost:{}", server.port);
    let own_origin = format!("http://{own}");
    let text = SAVE.write(&game(2)).to_text();
    let put = |headers: &[(&str, &str)]| {
        let headers = [&[("if-match", "\"0\"")], headers].concat();
        server.ask("PUT", "/api/save", &headers, text.as_bytes())
    };
    for foreign in [
        &[("origin", "http://example.com")][..],
        &[("origin", "null")],
        &[("origin", "http://localhost:1")],
        &[("origin", &own_origin), ("sec-fetch-site", "cross-site")],
        &[("sec-fetch-site", "same-site")],
        &[("origin", &own_origin), ("host", "192.168.1.20:8080")],
    ] {
        let answer = put(foreign);
        assert_eq!(answer.status, 403, "{foreign:?}");
        assert!(answer.text().contains("foreign-origin"));
        assert_eq!(answer.header("access-control-allow-origin"), None);
        assert_eq!(
            server.ask("DELETE", "/api/save", foreign, b"").status,
            403,
            "{foreign:?}"
        );
        assert_eq!(
            server.ask("PUT", "/api/settings", foreign, b"{}").status,
            403,
            "{foreign:?}"
        );
    }
    // Before it writes, the browser asks for permission. It gets none.
    let question = [
        ("origin", "http://example.com"),
        ("access-control-request-method", "PUT"),
    ];
    let answer = server.ask("OPTIONS", "/api/save", &question, b"");
    assert_eq!(answer.header("access-control-allow-origin"), None);
    assert_eq!(server.get("/api/save").status, 204);
    let network = [("origin", "http://192.168.1.20:8080"), ("host", "192.168.1.20:8080")];
    assert_eq!(put(&network).status, 200, "the page itself, on another device");
}

/// The name of a hostile page leads to its own server at first and to this computer a moment later. For the browser both are the same place, so
/// it lets the page ask, with the same name in `Origin` and `Host`.
#[test]
fn a_page_that_sends_its_own_name_here_gets_nothing() {
    let place = Place::new();
    let server = place.start("json");
    server.save(&game(4), 0);
    let (save, settings) = (
        SAVE.write(&game(1)).to_text(),
        SETTINGS.write(&Settings::default()).to_text(),
    );
    for name in [
        "example.com",
        "localhost.example.com",
        "192.168.1.20.example.com",
        "salotto.local.example.com",
        "example-fritz.box",
    ] {
        let host = format!("{name}:{}", server.port);
        let origin = format!("http://{host}");
        for (method, path, body) in [
            ("GET", "/", ""),
            ("HEAD", "/", ""),
            ("GET", "/gl/thespade.js", ""),
            ("GET", "/gl/missing.js", ""),
            ("GET", "/api/health", ""),
            ("GET", "/api/save", ""),
            ("GET", "/api/settings", ""),
            ("GET", "/api/nothing", ""),
            ("OPTIONS", "/api/save", ""),
            ("POST", "/api/save", &save),
            ("PUT", "/api/save", &save),
            ("PUT", "/api/settings", &settings),
            ("DELETE", "/api/save", ""),
        ] {
            let mut page = vec![("host", &*host), ("origin", &*origin)];
            if matches!(method, "PUT" | "DELETE") {
                page.push(("if-match", "\"1\""));
            }
            let answer = server.ask(method, path, &page, body.as_bytes());
            assert_eq!(answer.status, 421, "{method} {path} for {name}");
            assert_eq!(answer.header("etag"), None, "{method} {path} for {name}");
        }
    }
    // No browser gives two names. If somebody does, neither may be foreign. HTTP/2 has its name where the first of these requests has it.
    for (target, hosts) in [
        ("http://example.com/api/save", &[("host", "localhost")][..]),
        ("http://localhost/api/save", &[("host", "example.com")]),
        ("/api/save", &[("host", "localhost"), ("host", "example.com")]),
    ] {
        assert_eq!(server.ask("GET", target, hosts, b"").status, 421, "{target} {hosts:?}");
    }
    let answer = server.get("/api/save");
    assert_eq!((answer.revision(), answer.game()), (1, game(4)), "nothing has changed");
}

#[test]
fn addresses_and_names_of_a_home_network_get_an_answer() {
    let place = Place::new();
    let server = place.start("json");
    let settings = SETTINGS.write(&Settings::default()).to_text();
    for name in [
        "127.0.0.1",
        "192.168.1.20",
        "[::1]",
        "[fd00::20]",
        "[::ffff:192.168.1.20]",
        "localhost",
        "gioco.localhost",
        "salotto",
        "Salotto_2",
        "salotto.",
        "salotto.local",
        "SALOTTO.LOCAL.",
        "salotto.lan",
        "salotto.home",
        "salotto.home.arpa",
        "salotto.internal",
        "salotto.localdomain",
        "salotto.fritz.box",
    ] {
        for host in [name.to_owned(), format!("{name}:{}", server.port)] {
            let origin = format!("http://{host}");
            let page = [("host", &*host), ("origin", &*origin)];
            for (method, path, body) in [
                ("GET", "/", ""),
                ("GET", "/gl/thespade.js", ""),
                ("GET", "/api/settings", ""),
                ("PUT", "/api/settings", &settings),
            ] {
                let answer = server.ask(method, path, &page, body.as_bytes());
                assert_eq!(answer.status, 200, "{method} {path} for {host}");
            }
        }
    }
    // Every browser gives a name. What gives none is a simple program, and no page speaks through it.
    assert_eq!(server.send("GET /api/health HTTP/1.0\r\n", b"").status, 200);
}

#[test]
fn a_name_from_the_configuration_gets_an_answer() {
    let place = Place::new();
    fs::create_dir(place.path("config")).unwrap();
    let config = "[server]\nnames = [\"Gioco.Example.com\", \"example.org\"]\n";
    fs::write(place.path("config/thespade.toml"), config).unwrap();
    let server = place.start("json");
    for (host, status) in [
        ("gioco.example.com", 200),
        ("GIOCO.example.com.:8080", 200),
        ("example.org:8080", 200),
        ("localhost", 200),
        ("example.com", 421),
        ("altro.gioco.example.com", 421),
    ] {
        assert_eq!(server.ask("GET", "/", &[("host", host)], b"").status, status, "{host}");
    }
}

#[test]
fn a_refused_name_is_explained_to_the_player() {
    let place = Place::new();
    for (language, words) in [
        ("it", "non risponde al nome \"gioco.example.com\""),
        ("en", "doesn't answer to the name \"gioco.example.com\""),
        ("es", "no responde al nombre \"gioco.example.com\""),
    ] {
        let mut command = place.command("json");
        command.env("THESPADE_LANGUAGE", language);
        let server = Server::start(command);
        let ask = |host: &str| server.ask("GET", "/", &[("host", host)], b"");
        let answer = ask("Gioco.Example.com:8080");
        assert_eq!(answer.header("content-type"), Some("text/plain; charset=utf-8"));
        for part in [words, "names = [\"gioco.example.com\"]", "config/thespade.toml"] {
            assert!(answer.text().contains(part), "{part} in {}", answer.text());
        }
        // Whatever else a stranger writes there is not repeated.
        let long = format!("{}.example.com", "x".repeat(1000));
        for odd in [
            "<b>gioco</b>.example.com",
            "giocò.example.com",
            "a b.example.com",
            "",
            &long,
        ] {
            let answer = ask(odd);
            assert_eq!(answer.status, 421, "{odd}");
            assert!(answer.text().contains("\"…\""), "{}", answer.text());
            assert!(!answer.text().contains("example"), "{}", answer.text());
        }
    }
}

#[test]
fn damaged_data_is_replaced_by_the_backup_copy() {
    for (backend, file) in [("sqlite", "data/thespade.db"), ("json", "data/save.json")] {
        let place = Place::new();
        let server = place.start(backend);
        server.save(&game(2), 0);
        server.save(&game(3), 1);
        fs::write(place.path(file), "x".repeat(3000)).unwrap();
        let answer = server.get("/api/save");
        assert_eq!((answer.status, answer.game()), (200, game(2)), "{backend}");
        assert_eq!(answer.header("x-thespade-trouble"), Some("restored"), "{backend}");
        assert_eq!(server.save(&game(4), answer.revision()).status, 200, "{backend}");
        let answer = server.get("/api/save");
        assert_eq!(
            (answer.game(), answer.header("x-thespade-trouble")),
            (game(4), None),
            "{backend}"
        );
    }
}

#[test]
fn a_game_of_the_first_version_is_served() {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("crates")
        .join("save")
        .join("samples")
        .join("v1");
    for backend in BACKENDS {
        let place = Place::new();
        fs::create_dir(place.path("data")).unwrap();
        for entry in fs::read_dir(&sample).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), place.path("data").join(entry.file_name())).unwrap();
        }
        let server = place.start(backend);
        let game = server.get("/api/save").game();
        assert_eq!((game.hero, game.level), (HeroId::Iara, 7), "{backend}");
        let settings = Document::from_text(server.get("/api/settings").text()).unwrap();
        assert_eq!(SETTINGS.read(&settings).unwrap().quality, Quality::Alto, "{backend}");
    }
}

#[test]
fn settings_come_from_the_configuration_until_the_player_changes_them() {
    let place = Place::new();
    fs::create_dir(place.path("config")).unwrap();
    fs::write(
        place.path("config/thespade.toml"),
        "[settings]\ndifficulty = \"medio\"\nvolume = 0.5\n",
    )
    .unwrap();
    let read = |server: &Server| {
        let answer = server.get("/api/settings");
        assert_eq!(answer.status, 200);
        SETTINGS.read(&Document::from_text(answer.text()).unwrap()).unwrap()
    };
    let server = place.start("json");
    let configured = Settings {
        difficulty: Difficulty::Medio,
        volume: 0.5,
        ..Settings::default()
    };
    assert_eq!(read(&server), configured);
    let config: serde_json::Value = serde_json::from_slice(&server.get("/api/config").body).unwrap();
    assert_eq!(config["settings"]["difficulty"], "medio");
    let chosen = Settings {
        quality: Quality::Basso,
        ..configured
    };
    let text = SETTINGS.write(&chosen).to_text();
    assert_eq!(server.ask("PUT", "/api/settings", &[], text.as_bytes()).status, 200);
    drop(server);
    assert_eq!(read(&place.start("json")), chosen);
}

#[test]
fn files_come_with_the_right_labels() {
    let place = Place::new();
    let server = place.start("sqlite");
    let start = server.get("/");
    assert_eq!((start.status, start.header("content-type")), (200, Some("text/html")));
    for (path, kind) in [
        ("/gl/thespade_bg.wasm", "application/wasm"),
        ("/gl/thespade.js", "text/javascript"),
    ] {
        let answer = server.get(path);
        assert_eq!(
            (answer.status, answer.header("content-type")),
            (200, Some(kind)),
            "{path}"
        );
        assert_eq!(answer.header("cache-control"), Some("no-cache"));
        assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
        let tag = answer.header("etag").unwrap();
        let again = server.ask("GET", path, &[("if-none-match", tag)], b"");
        assert_eq!((again.status, again.body.len()), (304, 0), "{path}");
    }
    assert_eq!(start.header("cross-origin-opener-policy"), Some("same-origin"));
    let elsewhere = server.ask("GET", "/", &[("host", "192.168.1.20:8080")], b"");
    assert_eq!(elsewhere.header("cross-origin-opener-policy"), None);
    let missing = server.get("/gl/missing.js");
    assert_eq!(missing.status, 404);
    assert!(missing.text().contains("Non trovata"));
}

#[test]
fn packed_copies_are_used_only_while_they_are_fresh() {
    let place = Place::new();
    let wasm = place.path("web/gl/thespade_bg.wasm");
    fs::write(place.path("web/gl/thespade_bg.wasm.gz"), "gzip").unwrap();
    fs::write(place.path("web/gl/thespade_bg.wasm.br"), "brotli").unwrap();
    let server = place.start("sqlite");
    let ask = |accepted: &str| server.ask("GET", "/gl/thespade_bg.wasm", &[("accept-encoding", accepted)], b"");
    for (accepted, encoding) in [("gzip, deflate, br", "br"), ("gzip, deflate", "gzip")] {
        let answer = ask(accepted);
        assert_eq!(answer.header("content-encoding"), Some(encoding));
        assert_eq!(answer.header("content-type"), Some("application/wasm"));
        assert_eq!(answer.header("x-full-length"), Some("2000"));
        assert_eq!(answer.header("vary"), Some("accept-encoding"));
    }
    assert_eq!(ask("identity").body.len(), 2000);
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(wasm)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let answer = ask("gzip, deflate, br");
    assert_eq!((answer.header("content-encoding"), answer.body.len()), (None, 2000));
}

#[test]
fn no_path_leads_out_of_the_folder() {
    let place = Place::new();
    let server = place.start("sqlite");
    for path in [
        "/../secret.txt",
        "/gl/../../secret.txt",
        "/%2e%2e/secret.txt",
        "/..%2fsecret.txt",
        "/%2e%2e%2fsecret.txt",
        "/..%5csecret.txt",
        "/gl/%2e%2e/%2e%2e/secret.txt",
        "//secret.txt",
        "/..;/secret.txt",
        "/%00/../../secret.txt",
        "/assets/data/../../../config/thespade.toml",
    ] {
        let answer = server.get(path);
        assert!((400..500).contains(&answer.status), "{path}: {}", answer.status);
        assert!(!String::from_utf8_lossy(&answer.body).contains("outside"), "{path}");
    }
    let list = server.get("/assets/data/");
    assert_eq!(list.status, 404, "folders are not listed");
    assert_eq!(
        server.get("/gl/../gl/thespade.js").status,
        404,
        "not even if it leads back"
    );
    assert_eq!(server.get("/gl/thespade.js").status, 200);
}

#[test]
fn hidden_files_stay_hidden() {
    let place = Place::new();
    fs::create_dir_all(place.path("web/gl/.tools")).unwrap();
    for file in [".gl", "gl/.stamp", "gl/.tools/log.txt"] {
        fs::write(place.path(&format!("web/{file}")), "built in /home/somebody").unwrap();
    }
    let server = place.start("sqlite");
    for path in [
        "/.gl",
        "/%2egl",
        "/gl/.stamp",
        "/gl/%2Estamp",
        "/gl/.tools/log.txt",
        "/gl%2f.stamp",
        "/gl%5c.stamp",
    ] {
        let answer = server.get(path);
        assert_eq!(answer.status, 404, "{path}");
        assert!(!String::from_utf8_lossy(&answer.body).contains("somebody"), "{path}");
    }
}

#[test]
fn the_first_start_makes_the_configuration_and_a_missing_game_is_explained() {
    let place = Place::new();
    let server = place.start("sqlite");
    assert!(place.path("config/thespade.toml").is_file());
    assert!(
        server.said.contains("Ho creato il file di configurazione"),
        "{}",
        server.said
    );
    let health: serde_json::Value = serde_json::from_slice(&server.get("/api/health").body).unwrap();
    assert_eq!(
        (&health["save_version"], &health["storage"]),
        (&SAVE.version().into(), &"sqlite".into())
    );

    // Somebody has copied the program without its folder, or starts it inside an archive.
    let program = place
        .path("elsewhere")
        .join(format!("server{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir(place.path("elsewhere")).unwrap();
    copy_server(&program);
    // An argument, because without one the program behaves as after a double click and opens a window.
    let mut start = Command::new(&program);
    let output = start
        .env("THESPADE_LANGUAGE", "it")
        .args(["--port", "0"])
        .current_dir(place.path("elsewhere"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8(output.stderr).unwrap();
    let missing = place.path("elsewhere/dist/web/index.html").display().to_string();
    for part in ["Non trovo il gioco", &missing, "ZIP", "\"web\"", "--web"] {
        assert!(said.contains(part), "{part} in {said}");
    }
    let files = fs::read_dir(place.path("elsewhere")).unwrap();
    assert_eq!(files.count(), 1, "it leaves nothing behind");
}

#[test]
fn the_server_speaks_the_language_of_the_computer() {
    let help = |variables: &[(&str, &str)]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_thespade-server"));
        for name in ["THESPADE_LANGUAGE", "LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            command.env_remove(name);
        }
        command.arg("--help").envs(variables.iter().copied());
        String::from_utf8(command.output().unwrap().stdout).unwrap()
    };
    let words = [("it", "[opzioni]"), ("en", "[options]"), ("es", "[opciones]")];
    for (language, word) in words {
        assert!(help(&[("THESPADE_LANGUAGE", language)]).contains(word), "{language}");
    }
    // The other systems keep it somewhere else.
    if cfg!(target_os = "linux") {
        let of_the_system = [
            ("it_IT.UTF-8", words[0].1),
            ("de_CH.UTF-8", words[1].1),
            ("es_MX.UTF-8", words[2].1),
        ];
        for (language, word) in of_the_system {
            assert!(help(&[("LANG", language)]).contains(word), "{language}");
        }
        let both = [("LANG", "en_US.UTF-8"), ("THESPADE_LANGUAGE", "it")];
        assert!(help(&both).contains(words[0].1), "one variable wins over the system");
    }
}

#[test]
fn a_second_start_finds_the_server_that_runs() {
    let place = Place::new();
    let first = place.start("json");
    let second = |port: &str| {
        let output = place.command("json").args(["--port", port]).output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    // Whatever port it was told: there is one saved game, so there is one server.
    for port in ["0", "1"] {
        let said = second(port);
        let address = format!("Il server è già acceso: http://localhost:{}\n", first.port);
        assert!(said.ends_with(&address), "{said}");
    }
    assert_eq!(first.get("/api/health").status, 200, "it goes on");
    let elsewhere = Place::new();
    let other = elsewhere.start("json");
    assert_ne!(other.port, first.port, "another saved game has a server of its own");

    // It is killed and leaves its address behind.
    drop(first);
    assert!(place.path("data/server.txt").is_file());
    let next = place.start("json");
    assert!(next.said.contains("Su questo computer"), "{}", next.said);
    assert_eq!(next.get("/api/health").status, 200);
}

#[test]
fn of_two_starts_at_once_one_serves() {
    let place = Place::new();
    for _ in 0..5 {
        let mut servers = [(); 2].map(|()| {
            let mut command = place.command("sqlite");
            command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap()
        });
        let ports = servers.each_mut().map(|server| {
            let mut lines = BufReader::new(server.stdout.take().unwrap()).lines();
            let port = lines.find_map(|line| Some(line.unwrap().split_once("http://localhost:")?.1.to_owned()));
            std::thread::spawn(move || lines.for_each(drop));
            port.unwrap()
        });
        assert_eq!(ports[0], ports[1]);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let running = servers.each_mut().map(|server| server.try_wait().unwrap().is_none());
        for server in &mut servers {
            let _ = server.kill();
            let _ = server.wait();
        }
        assert_ne!(running[0], running[1], "exactly one goes on");
    }
}

/// A file manager starts a program without a terminal.
#[cfg(target_os = "linux")]
#[test]
fn nobody_gets_a_server_without_a_window() {
    let place = Place::new();
    let note = place.path("notes");
    let terminal = format!("#!/bin/sh\necho \"$@\" > '{}'\n", note.display());
    write_script(&place.path("xdg-terminal-exec"), &terminal);
    // The program names itself without links, and the build folder may be one.
    let server = fs::canonicalize(env!("CARGO_BIN_EXE_thespade-server")).unwrap();
    let start = |words: &[&str]| {
        let mut command = Command::new(&server);
        command.args(words).env("PATH", place.0.path()).stdin(Stdio::null());
        command.env("THESPADE_LANGUAGE", "it").output().unwrap()
    };
    assert!(start(&[]).status.success());
    let begin = std::time::Instant::now();
    while !fs::read_to_string(&note).is_ok_and(|text| text.ends_with('\n')) {
        assert!(begin.elapsed().as_secs() < 10, "no terminal was opened");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        fs::read_to_string(&note).unwrap(),
        format!("{} --window\n", server.display())
    );

    // That terminal shows nothing either. It must not open one after the other.
    let output = start(&["--window"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("finestra di un terminale")
    );
}

/// Ctrl+C in a terminal goes to the server and to everything that belongs to it. On some desktops `xdg-open` itself becomes the browser, as the
/// stand-in does here.
#[cfg(target_os = "linux")]
#[test]
fn ctrl_c_ends_the_server_and_leaves_the_browser_open() {
    use std::os::unix::process::CommandExt;
    use std::time::{Duration, Instant};

    let place = Place::new();
    let note = place.path("browser.pid");
    let opener = format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n", note.display());
    write_script(&place.path("xdg-open"), &opener);
    let programs = std::env::var_os("PATH").unwrap_or_default();
    let programs = [place.0.path().to_owned()]
        .into_iter()
        .chain(std::env::split_paths(&programs));
    let mut command = place.command("json");
    command
        .arg("--open")
        .env("PATH", std::env::join_paths(programs).unwrap())
        // A terminal gives every program that is started in it a group of its own.
        .process_group(0);
    let mut server = Server::start(command);
    let group = server.program.id().to_string();

    let until = |what: &str, is_reached: &mut dyn FnMut() -> bool| {
        let start = Instant::now();
        while !is_reached() {
            assert!(start.elapsed() < Duration::from_secs(10), "waited in vain for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    // What the system tells about a program, or nothing if there is none.
    let fact = |program: &str, name: &str| {
        let facts = fs::read_to_string(format!("/proc/{program}/status")).ok()?;
        let mut facts = facts.lines().filter_map(|line| line.split_once(":\t"));
        facts.find(|(found, _)| *found == name).map(|(_, fact)| fact.to_owned())
    };
    let mut browser = String::new();
    until("the browser", &mut || {
        browser = fs::read_to_string(&note).unwrap_or_default();
        browser.ends_with('\n')
    });
    let browser = browser.trim();
    // A program that has ended is a zombie until its parent asks for the result.
    let is_open = || fact(browser, "State").is_some_and(|state| !state.starts_with('Z'));
    assert!(is_open());
    // A browser that Ctrl+C reaches as well may take a moment to end, so its group says it first.
    assert_ne!(
        fact(browser, "NSpgid").unwrap(),
        group,
        "Ctrl+C goes to this whole group"
    );
    // The server opens the browser a moment before it listens, and nobody at a keyboard is that quick. In the set of the signals that a
    // program takes care of, Ctrl+C is the second bit.
    until("the server to listen for Ctrl+C", &mut || {
        let signals = fact(&group, "SigCgt").unwrap();
        u64::from_str_radix(&signals, 16).unwrap() & 0b10 != 0
    });
    let sent = Command::new("kill").args(["-INT", "--", &format!("-{group}")]).status();
    assert!(sent.unwrap().success());
    let mut result = None;
    until("the end of the server", &mut || {
        result = server.program.try_wait().unwrap();
        result.is_some()
    });
    let was_left_open = is_open();
    let _ = Command::new("kill").arg(browser).status();
    assert!(result.unwrap().success(), "the server ends in good order");
    assert!(was_left_open, "the browser was closed as well");
}
