//! The package for players: a folder that is copied to another computer and started there with a double click. Nothing has to be
//! installed.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::native::{GAME, SERVER, System, Target};
use crate::{files, licences, proc, site, web, windows};

#[derive(clap::Args)]
pub struct Args {
    /// System that the package is for, for example x86_64-pc-windows-gnu. Without it: the system of this computer
    #[arg(long)]
    target: Option<String>,
    /// Folder in which the folder TheSpade-<system> is made, and the website that goes into it
    #[arg(long, default_value = "dist")]
    out: PathBuf,
    /// Skip wasm-opt: ready minutes sooner, but the browser has to load three times as much
    #[arg(long)]
    fast: bool,
}

/// What has been built for the package.
struct Built {
    game: PathBuf,
    server: PathBuf,
    /// The folder that the browser loads.
    web: PathBuf,
}

pub fn run(args: &Args) -> Result<()> {
    let root = proc::root();
    let target = Target::named(args.target.as_deref())?;
    // In the usual place this is the folder that `cargo xtask play` serves.
    let web = args.out.join("web");
    site::build(&web::Args::game(web.clone(), Vec::new(), !args.fast))?;
    let built = Built {
        server: target.build(SERVER)?,
        game: target.build(GAME)?,
        web: root.join(web),
    };
    if target.system == System::Windows {
        for (program, may_have_console) in [(&built.game, false), (&built.server, true)] {
            println!(
                "needs only what Windows has: {}",
                windows::check(program, may_have_console)?
            );
        }
    }
    let folder = root.join(&args.out).join(format!("TheSpade-{}", target.system.name()));
    pack(&root, &built, target.system, &folder)?;
    let count = licences::write(&folder.join(LICENCES).join("librerie.txt"), target.triple())?;
    println!("licences of {count} libraries");
    println!("ready to be copied: {}", folder.display());
    Ok(())
}

const LICENCES: &str = "licenze";
/// Bundle for WebGPU, which only the gate G5 builds so far: the page does not know it yet.
const UNUSED: [&str; 1] = ["gpu"];
/// Texts of the package: how to start (Italian; lines for one system only begin with its name), and what macOS wants to know.
const README: &str = include_str!("../package/leggimi.txt");
const INFO: &str = include_str!("../package/Info.plist");
/// Linux gives no window to a program that is started with a double click, so nobody would see the address of the server or could end
/// it. There the double click goes to the first file, which opens a terminal and runs the second one in it.
const STARTER: [(&str, &str); 2] = [
    (
        "Gioca nel browser.desktop",
        include_str!("../package/gioca-nel-browser.desktop"),
    ),
    ("thespade-server.sh", include_str!("../package/thespade-server.sh")),
];

/// Puts the package together, over an older one if there is one. What a player has added meanwhile stays, above all the saved
/// game and `config/thespade.toml`.
fn pack(root: &Path, built: &Built, system: System, folder: &Path) -> Result<()> {
    // On macOS a program with a window is a folder of its own. The game looks for its assets beside the program.
    let game = match system {
        System::Macos => folder.join("TheSpade Adventures.app").join("Contents").join("MacOS"),
        System::Linux | System::Windows => folder.to_owned(),
    };
    files::create_folder(&game)?;
    files::copy(&built.game, &game.join(system.program(GAME)))?;
    site::copy_assets(root, &game.join("assets"))?;
    if system == System::Macos {
        let info = INFO.replace("{version}", env!("CARGO_PKG_VERSION"));
        files::write(&game.with_file_name("Info.plist"), info)?;
    }

    let server = folder.join(system.program(SERVER));
    files::copy(&built.server, &server)?;
    if system == System::Linux {
        for (name, content) in STARTER {
            let file = folder.join(name);
            files::write(&file, content)?;
            // As much a program as its neighbour: file managers trust no other starter.
            std::fs::set_permissions(&file, std::fs::metadata(&server)?.permissions())
                .with_context(|| file.display().to_string())?;
        }
    }
    files::replace_folder(&built.web, &folder.join("web"), &UNUSED)?;
    let example = Path::new("config").join("thespade.example.toml");
    files::create_folder(&folder.join("config"))?;
    files::copy(&root.join(&example), &folder.join(&example))?;

    files::write(&folder.join("LEGGIMI.txt"), readme(system))?;
    files::copy(&root.join("GUIDA.md"), &folder.join("GUIDA.md"))?;
    let licences = folder.join(LICENCES);
    files::create_folder(&licences)?;
    files::copy(&root.join("LICENSE-NOTICE.md"), &licences.join("thespade.md"))?;
    files::copy(&root.join("assets").join("LICENSES.md"), &licences.join("risorse.md"))
}

/// The lines for all systems and those for this one.
fn readme(system: System) -> String {
    let own = |line: &str| match line.strip_prefix('[').and_then(|line| line.split_once("] ")) {
        Some((systems, line)) => systems
            .split(' ')
            .any(|name| name == system.name())
            .then(|| line.to_owned()),
        None => Some(line.to_owned()),
    };
    let end = if system == System::Windows { "\r\n" } else { "\n" };
    README.lines().filter_map(own).map(|line| line + end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEMS: [System; 3] = [System::Linux, System::Windows, System::Macos];

    /// Everything that a package is made of, with the name of each file as its content.
    fn project(root: &Path) -> Built {
        for file in [
            "GUIDA.md",
            "LICENSE-NOTICE.md",
            "assets/LICENSES.md",
            "assets/characters/ambra.glb",
            "assets/vendor/raw.zip",
            "config/thespade.example.toml",
            "dist/web/index.html",
            "dist/web/.gl",
            "dist/web/gl/thespade.js",
            "dist/web/gpu/thespade.js",
            "target/game",
            "target/server",
        ] {
            let path = root.join(file);
            files::create_folder(path.parent().unwrap()).unwrap();
            files::write(&path, file).unwrap();
        }
        Built {
            game: root.join("target/game"),
            server: root.join("target/server"),
            web: root.join("dist/web"),
        }
    }

    #[test]
    fn every_system_gets_a_complete_package() {
        let root = tempfile::tempdir().unwrap();
        let built = project(root.path());
        for system in SYSTEMS {
            let folder = root.path().join("dist").join(system.name());
            pack(root.path(), &built, system, &folder).unwrap();
            let has = |file: &str| folder.join(file).exists();
            let (game, exe) = match system {
                System::Linux => ("", ""),
                System::Windows => ("", ".exe"),
                System::Macos => ("TheSpade Adventures.app/Contents/MacOS/", ""),
            };
            for file in [
                format!("{game}thespade{exe}"),
                format!("{game}assets/characters/ambra.glb"),
                format!("thespade-server{exe}"),
                "web/index.html".into(),
                "web/gl/thespade.js".into(),
                "config/thespade.example.toml".into(),
                "LEGGIMI.txt".into(),
                "GUIDA.md".into(),
                "licenze/risorse.md".into(),
                "licenze/thespade.md".into(),
            ] {
                assert!(has(&file), "{system:?}: {file} is missing");
            }
            for file in [&format!("{game}assets/vendor"), "web/.gl", "web/gpu"] {
                assert!(!has(file), "{system:?}: {file} does not belong there");
            }
            assert_eq!(
                has("TheSpade Adventures.app/Contents/Info.plist"),
                system == System::Macos
            );
            for (file, _) in STARTER {
                assert_eq!(has(file), system == System::Linux, "{system:?}: {file}");
            }
            // What the readme sends the player to. No file manager shows the last two endings.
            let text = readme(system);
            let clicks = text.split("Fai doppio clic su \"").skip(1);
            let names: Vec<_> = clicks.filter_map(|rest| rest.split('"').next()).collect();
            assert_eq!(names.len(), 2, "{system:?}: the game and the server");
            for name in names {
                let is_there = ["", ".app", ".desktop"].map(|end| has(&format!("{name}{end}")));
                assert!(is_there.contains(&true), "{system:?}: the readme names {name}");
            }
        }
    }

    /// The starter as a file manager treats it: it puts the place of the file into the command and runs that somewhere else.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_double_click_on_linux_starts_one_server_with_a_window() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::process::{Command, Stdio};

        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let program = |name: &str, line: &str| {
            let file = root.join(name);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, format!("#!/bin/sh\n{line}\n")).unwrap();
            std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
            file
        };
        // This server only notes how it was started, and this browser where it was sent.
        let mut built = project(&root);
        built.server = program("server", r#"echo "$PWD $*" >> "$NOTES""#);
        program("programs/xdg-open", r#"echo "$1" >> "$NOTES""#);
        let folder = root.join("TheSpade di prova");
        pack(&root, &built, System::Linux, &folder).unwrap();
        let notes = root.join("notes");
        let programs = format!("{}:{}", root.join("programs").display(), std::env::var("PATH").unwrap());
        let noted = || {
            let noted = std::fs::read_to_string(&notes).unwrap_or_default();
            let _ = std::fs::remove_file(&notes);
            noted
        };
        // Returns when the window closes, and what the player could read in it.
        let double_click = |file: &Path| {
            assert_ne!(std::fs::metadata(file).unwrap().permissions().mode() & 0o111, 0);
            let starter = std::fs::read_to_string(file).unwrap();
            assert!(starter.contains("\nTerminal=true\n"));
            // In such a file every backslash is written twice.
            let command = starter.lines().find_map(|line| line.strip_prefix("Exec=")).unwrap();
            let command = command.replace(r"\\", r"\");
            let output = Command::new("sh")
                .args(["-c", &command.replace("%k", &format!("'{}'", file.display()))])
                .current_dir("/")
                .env("PATH", &programs)
                .env("NOTES", &notes)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        let starter = folder.join("Gioca nel browser.desktop");
        let on_the_desktop = root.join("Gioca nel browser");
        symlink(&starter, &on_the_desktop).unwrap();
        for file in [&starter, &on_the_desktop] {
            // Nothing is left to read when the server has ended in good order, so the window closes at once.
            assert_eq!(double_click(file), "");
            assert_eq!(noted(), format!("{} --open\n", folder.display()));
        }

        let server = folder.join("thespade-server");
        let serve = |lines: &str| files::write(&server, format!("#!/bin/sh\n{lines}\n")).unwrap();
        serve("echo Errore; exit 1");
        let said = double_click(&starter);
        assert_eq!(said, "Errore\nPremi Invio per chiudere.\n", "somebody has to read it");

        // Two clicks at the same moment. As long as the first server does not listen yet, the second one waits.
        serve(r#"echo begin >> "$NOTES"; sleep 0.3; echo end >> "$NOTES""#);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| double_click(&starter));
            }
        });
        assert_eq!(noted(), "begin\nend\nbegin\nend\n", "never two servers at a time");

        // Another program takes the place of the server and holds its socket.
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("http://localhost:{}", socket.local_addr().unwrap().port());
        std::fs::remove_file(&server).unwrap();
        symlink("/bin/sleep", &server).unwrap();
        let mut running = Command::new(&server);
        let mut running = running
            .arg("60")
            .stdin(std::os::fd::OwnedFd::from(socket))
            .spawn()
            .unwrap();
        let said = double_click(&starter);
        running.kill().unwrap();
        running.wait().unwrap();
        assert_eq!(noted(), format!("{address}\n"), "only the browser opens. {said}");
    }

    #[test]
    fn a_new_package_keeps_the_saved_game_and_drops_old_files() {
        let root = tempfile::tempdir().unwrap();
        let built = project(root.path());
        let folder = root.path().join("package");
        for file in [
            "data/thespade.db",
            "config/thespade.toml",
            "web/gl/old.js",
            "assets/old.glb",
        ] {
            let file = folder.join(file);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, "old").unwrap();
        }
        pack(root.path(), &built, System::Linux, &folder).unwrap();
        assert!(folder.join("data/thespade.db").exists() && folder.join("config/thespade.toml").exists());
        assert!(!folder.join("web/gl/old.js").exists() && !folder.join("assets/old.glb").exists());
    }

    #[test]
    fn the_readme_speaks_only_of_the_system_at_hand() {
        for system in SYSTEMS {
            let text = readme(system);
            for other in SYSTEMS {
                let tag = format!("[{}", other.name());
                assert!(!text.contains(&tag), "{system:?} shows a mark");
            }
            assert_eq!(text.contains("thespade.exe"), system == System::Windows);
            assert_eq!(text.contains("chmod"), system == System::Linux);
            assert_eq!(text.contains("Privacy e sicurezza"), system == System::Macos);
            assert_eq!(text.contains("\r\n"), system == System::Windows);
            for line in text.lines() {
                assert!(line.chars().count() <= 100, "too long for a small window: {line}");
            }
        }
    }

    #[test]
    fn macos_finds_the_program_that_the_description_names() {
        assert!(INFO.contains(&format!("<key>CFBundleExecutable</key>\n  <string>{GAME}</string>")));
    }
}
