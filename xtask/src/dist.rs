//! The package for players: a folder that is copied to another computer and started there with a double click. Nothing has to be
//! installed.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::native::{GAME, SERVER, System, Target};
use crate::{
    android, anonymous, apple, archive, files, guide, licences, linux, macos, proc, site, trial, web, windows,
};

#[derive(clap::Args)]
pub struct Args {
    /// System that the package is for, for example x86_64-pc-windows-gnu. Without it: the system of this computer
    #[arg(long)]
    target: Option<String>,
    /// Folder in which the folder TheSpade-<system> is made, and the website that goes into it
    #[arg(long, default_value = "dist")]
    out: PathBuf,
    /// Also put the folder into one file to pass on: TheSpade-<system>.tar.gz, for Windows .zip. With the package for this computer comes
    /// the app for Android, if the Android SDK is here
    #[arg(long)]
    archive: bool,
    /// Skip wasm-opt, and the optimisation of the app for Android as a whole: ready minutes sooner, but there the game runs a little slower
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
    if args.archive {
        archive::require_packer(target.system)?;
    }
    // In the usual place this is the folder that `cargo xtask play` serves.
    let web = args.out.join("web");
    site::build(&web::Args::game(
        web.clone(),
        Vec::new(),
        web::Care::of_players(args.fast),
    ))?;
    let built = Built {
        server: target.build(SERVER)?,
        game: target.build(GAME)?,
        web: root.join(web),
    };
    for (program, is_server) in [(&built.game, false), (&built.server, true)] {
        let needs = match target.system {
            System::Windows => windows::check(program, is_server)?,
            System::Linux if target.triple() == linux::TRIPLE => linux::check(program)?,
            System::Linux => continue,
            System::Macos => {
                macos::check(program)?;
                continue;
            }
        };
        println!("needs only what every {} has: {needs}", target.system.name());
    }
    let folder = root.join(&args.out).join(format!("TheSpade-{}", target.system.name()));
    pack(&root, &built, target.system, &folder)?;
    shrink(&folder, &target);
    if target.system == System::Linux && target.triple() == linux::TRIPLE {
        for name in [GAME, SERVER] {
            linux::silence(&folder.join(target.system.program(name)))?;
        }
    }
    if target.system == System::Macos {
        link_assets(&folder.join(APP))?;
        for changed in signed(&folder) {
            if let Err(error) = proc::capture(&mut signature(&changed)) {
                println!(
                    "{} is not signed, so a Mac may refuse to start it: {error:#}",
                    changed.display()
                );
            }
        }
    }
    let count = licences::write(&folder.join(LICENCES).join("librerie.txt"), target.triple())?;
    println!("licences of {count} libraries");
    let archive = args
        .archive
        .then(|| archive::pack(&folder, &parts(target.system), target.system));
    let archive = archive.transpose()?;
    if target.is_this_computer() {
        match &archive {
            Some(archive) => trial::archive(archive, target.system)?,
            None => trial::package(&folder, target.system)?,
        }
    }
    println!("ready to be copied: {}", folder.display());
    if let Some(archive) = archive {
        let size = std::fs::metadata(&archive)?.len() as f64 / 1e6;
        println!("the same as one file to pass on: {} ({size:.0} MB)", archive.display());
        if target.is_this_computer() {
            android::run_if_possible(&root.join(&args.out), args.fast)?;
        }
    }
    Ok(())
}

pub const LICENCES: &str = "licenze";
/// On macOS a program with a window is a folder of its own.
pub const APP: &str = "TheSpade Adventures.app";
/// Bundle for WebGPU, which only the gate G5 builds so far: the page does not know it yet.
const UNUSED: [&str; 1] = ["gpu"];
/// How to start, in each language of the game. Lines for one system only begin with its name.
const READMES: [(&str, &str); 3] = [
    ("LEGGIMI.txt", include_str!("../package/leggimi.txt")),
    ("README.txt", include_str!("../package/readme.txt")),
    ("LEEME.txt", include_str!("../package/leeme.txt")),
];
/// The guides for the player, and the files from which they are made.
const GUIDES: [(&str, &str); 3] = [
    ("GUIDA.txt", "GUIDA.md"),
    ("GUIDE.txt", "GUIDE.md"),
    ("GUIA.txt", "GUIA.md"),
];
/// What macOS wants to know, and the icon that it shows. `tools/icons.py` draws it.
const INFO: &str = include_str!("../package/Info.plist");
const ICON: (&str, &[u8]) = ("icon.icns", include_bytes!("../package/icon.icns"));
/// Linux gives no window to a program that is started with a double click. This file asks for one.
const STARTER: (&str, &str) = (
    "Gioca nel browser.desktop",
    include_str!("../package/gioca-nel-browser.desktop"),
);

/// Everything that [`pack`] puts into a package. Whatever else lies in the folder is there because somebody has played, above all a saved
/// game, and is nobody else's business.
fn parts(system: System) -> Vec<String> {
    let server = system.program(SERVER);
    let mut parts = vec![server.as_str(), "web", "config/thespade.example.toml", LICENCES];
    parts.extend(READMES.map(|(name, _)| name));
    parts.extend(GUIDES.map(|(name, _)| name));
    let game = system.program(GAME);
    match system {
        System::Linux => parts.extend([&game, "assets", STARTER.0]),
        System::Windows => parts.extend([&game, "assets"]),
        System::Macos => parts.push(APP),
    }
    parts.into_iter().map(str::to_owned).collect()
}

/// Puts the package together, over an older one if there is one. What a player has added meanwhile stays, above all the saved
/// game and `config/thespade.toml`.
fn pack(root: &Path, built: &Built, system: System, folder: &Path) -> Result<()> {
    let app = folder.join(APP);
    let (game, assets) = match system {
        // Among the programs macOS allows nothing else, and refuses to sign the app otherwise.
        System::Macos => (
            app.join("Contents").join("MacOS"),
            app.join("Contents").join("Resources").join("assets"),
        ),
        System::Linux | System::Windows => (folder.to_owned(), folder.join("assets")),
    };
    files::remove_folder(&app)?;
    files::create_folder(&game)?;
    let program = game.join(system.program(GAME));
    files::copy(&built.game, &program)?;
    anonymous::hide_account(&program)?;
    site::copy_assets(root, &assets)?;
    if system == System::Macos {
        // Where there is no Xcode the game starts all the same: only the store asks with what it was made.
        let made_with = apple::Xcode::ask("macosx").unwrap_or_default();
        files::write(&game.with_file_name("Info.plist"), info(&made_with))?;
        files::write(&assets.with_file_name(ICON.0), ICON.1)?;
    }

    let server = folder.join(system.program(SERVER));
    files::copy(&built.server, &server)?;
    anonymous::hide_account(&server)?;
    if system == System::Linux {
        let (name, content) = STARTER;
        let file = folder.join(name);
        files::write(&file, content)?;
        // As much a program as its neighbour: file managers trust no other starter.
        std::fs::set_permissions(&file, std::fs::metadata(&server)?.permissions())
            .with_context(|| file.display().to_string())?;
    }
    files::replace_folder(&built.web, &folder.join("web"), &UNUSED)?;
    let example = Path::new("config").join("thespade.example.toml");
    files::create_folder(&folder.join("config"))?;
    files::copy(&root.join(&example), &folder.join(&example))?;

    for (name, text) in READMES {
        files::write(&folder.join(name), readme(system, text))?;
    }
    for (name, source) in GUIDES {
        let guide = root.join(source);
        let guide = std::fs::read_to_string(&guide).with_context(|| guide.display().to_string())?;
        let guide = text_for(system, guide::plain(&guide).lines().map(str::to_owned));
        files::write(&folder.join(name), guide)?;
    }
    let licences = folder.join(LICENCES);
    files::create_folder(&licences)?;
    files::copy(&root.join("LICENSE-NOTICE.md"), &licences.join("thespade.md"))?;
    files::copy(&root.join("assets").join("LICENSES.md"), &licences.join("risorse.md"))
}

/// The description of the app without anything left open.
fn info(made_with: &apple::Xcode) -> String {
    let info = made_with.describe(INFO);
    info.replace("{version}", env!("CARGO_PKG_VERSION"))
        .replace("{oldest}", macos::OLDEST)
}

/// Takes the names of all functions out of the programs: a third of the game, and no player needs them. For macOS the compiler leaves them out,
/// because a program that is changed later has to be signed again, and Microsoft's linker puts them into a file of their own.
fn shrink(folder: &Path, target: &Target) {
    let strip = match target.system {
        System::Linux => "strip",
        System::Windows if target.triple().ends_with("-gnu") => "x86_64-w64-mingw32-strip",
        System::Windows | System::Macos => return,
    };
    for name in [GAME, SERVER] {
        let program = folder.join(target.system.program(name));
        if let Err(error) = proc::capture(Command::new(strip).arg(&program)) {
            println!("{name} stays larger than it has to be: {error:#}");
        }
    }
}

/// The game looks for its assets beside the program, which in an app is no place for them.
fn link_assets(app: &Path) -> Result<()> {
    let link = app.join("Contents").join("MacOS").join("assets");
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink("../Resources/assets", &link);
    #[cfg(not(unix))]
    let made: std::io::Result<()> = Err(std::io::ErrorKind::Unsupported.into());
    made.with_context(|| format!("link {}", link.display()))
}

/// What needs a new signature on a Mac. The linker has signed both programs, and [`pack`] has changed them since then: a Mac with an Apple
/// processor ends a program that no longer matches its signature. That of the app holds for the game in it.
fn signed(folder: &Path) -> [PathBuf; 2] {
    [folder.join(APP), folder.join(SERVER)]
}

/// Signs without the certificate of a registered developer. A Mac still wants the consent of the player before it starts. But without
/// any signature it says that the app is damaged, and offers nothing but the bin.
fn signature(app: &Path) -> Command {
    let mut codesign = Command::new("codesign");
    codesign.args(["--force", "--sign", "-"]).arg(app);
    codesign
}

/// The lines for all systems and those for this one.
fn readme(system: System, text: &str) -> String {
    let own = |line: &str| match line.strip_prefix('[').and_then(|line| line.split_once("] ")) {
        Some((systems, line)) => systems
            .split(' ')
            .any(|name| name == system.name())
            .then(|| line.to_owned()),
        None => Some(line.to_owned()),
    };
    text_for(system, text.lines().filter_map(own))
}

/// Lines with the ends that the plainest editor of this system knows.
fn text_for(system: System, lines: impl Iterator<Item = String>) -> String {
    let end = if system == System::Windows { "\r\n" } else { "\n" };
    lines.map(|line| line + end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEMS: [System; 3] = [System::Linux, System::Windows, System::Macos];

    /// Everything that a package is made of, with the name of each file as its content.
    fn project(root: &Path) -> Built {
        for file in [
            "GUIDA.md",
            "GUIDE.md",
            "GUIA.md",
            "LICENSE-NOTICE.md",
            "assets/LICENSES.md",
            "assets/characters/ambra.glb",
            "assets/data/hero.ron",
            "assets/vendor/raw.zip",
            "config/thespade.example.toml",
            "dist/web/index.html",
            "dist/web/.gl",
            "dist/web/gl/thespade.js",
            "dist/web/gl/thespade.js.gz",
            "dist/web/gpu/thespade.js",
            "target/game",
            "target/server",
        ] {
            let path = root.join(file);
            files::create_folder(path.parent().unwrap()).unwrap();
            files::write(&path, file).unwrap();
        }
        // In the same second, or nearly.
        for (file, millis) in [("thespade.js", 900), ("thespade.js.gz", 1100)] {
            let file = std::fs::File::options()
                .write(true)
                .open(root.join("dist/web/gl").join(file))
                .unwrap();
            let time = std::time::Duration::from_secs(1_000_000_000) + std::time::Duration::from_millis(millis);
            file.set_modified(std::time::SystemTime::UNIX_EPOCH + time).unwrap();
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
            let (game, assets, exe) = match system {
                System::Linux => ("", "", ""),
                System::Windows => ("", "", ".exe"),
                System::Macos => (
                    "TheSpade Adventures.app/Contents/MacOS/",
                    "TheSpade Adventures.app/Contents/Resources/",
                    "",
                ),
            };
            for file in [
                format!("{game}thespade{exe}"),
                format!("{assets}assets/characters/ambra.glb"),
                format!("thespade-server{exe}"),
                "web/index.html".into(),
                "web/gl/thespade.js".into(),
                "config/thespade.example.toml".into(),
                "licenze/risorse.md".into(),
                "licenze/thespade.md".into(),
            ] {
                assert!(has(&file), "{system:?}: {file} is missing");
            }
            for file in [&format!("{assets}assets/vendor"), "web/.gl", "web/gpu"] {
                assert!(!has(file), "{system:?}: {file} does not belong there");
            }
            #[cfg(unix)]
            if system == System::Macos {
                link_assets(&folder.join(APP)).unwrap();
                assert!(has(&format!("{game}assets/characters/ambra.glb")), "beside the program");
            }
            for file in ["Info.plist", "Resources/icon.icns"] {
                let file = format!("TheSpade Adventures.app/Contents/{file}");
                assert_eq!(has(&file), system == System::Macos, "{system:?}: {file}");
            }
            assert_eq!(has(STARTER.0), system == System::Linux, "{system:?}");
            let words = ["Fai doppio clic su \"", "Double-click \"", "Haz doble clic en \""];
            for (((readme_name, text), (guide, _)), double_click) in READMES.into_iter().zip(GUIDES).zip(words) {
                assert!(has(readme_name), "{system:?}: {readme_name} is missing");
                // What the readme sends the player to. File managers hide these endings.
                let text = readme(system, text);
                let clicks = text.split(double_click).skip(1);
                let names: Vec<_> = clicks.filter_map(|rest| rest.split('"').next()).collect();
                assert_eq!(names.len(), 2, "{system:?}, {readme_name}: the game and the server");
                for name in names {
                    let is_there = ["", ".exe", ".app", ".desktop"].map(|end| has(&format!("{name}{end}")));
                    assert!(is_there.contains(&true), "{system:?}: {readme_name} names {name}");
                }
                // Whatever else it names lies there as well, or appears at the first start.
                for name in [guide, "web", "licenze"] {
                    assert!(
                        text.contains(&format!("\"{name}\"")) && has(name),
                        "{system:?}, {readme_name}: {name}"
                    );
                }
                assert!(text.contains("\"config/thespade.toml\"") && has("config"));
            }
        }
    }

    /// On a Mac nobody has tried it yet.
    #[test]
    fn every_program_of_a_mac_is_signed_after_it_was_changed() {
        let root = tempfile::tempdir().unwrap();
        let built = project(root.path());
        let folder = root.path().join("dist").join("macos");
        pack(root.path(), &built, System::Macos, &folder).unwrap();
        let signed = signed(&folder);
        let files = walkdir::WalkDir::new(&folder).into_iter().map(Result::unwrap);
        let programs = files.filter(|file| {
            let content = std::fs::read_to_string(file.path()).unwrap_or_default();
            ["target/game", "target/server"].contains(&content.as_str())
        });
        let programs: Vec<_> = programs.map(walkdir::DirEntry::into_path).collect();
        assert_eq!(programs.len(), 2, "{programs:?}");
        for program in programs {
            assert!(
                signed.iter().any(|signed| program.starts_with(signed)),
                "{} is not signed",
                program.display()
            );
        }
    }

    /// Every file and link in a folder, and which of them are programs. Windows tells that only from the name.
    fn content(folder: &Path) -> Vec<(PathBuf, bool)> {
        let is_program = |file: &Path| {
            #[cfg(unix)]
            let is_program =
                std::os::unix::fs::PermissionsExt::mode(&file.metadata().unwrap().permissions()) & 0o111 != 0;
            #[cfg(not(unix))]
            let is_program = file.extension() == Some("exe".as_ref());
            is_program && !file.is_symlink()
        };
        let entries = walkdir::WalkDir::new(folder).sort_by_file_name().into_iter();
        let files = entries.map(Result::unwrap).filter(|entry| !entry.file_type().is_dir());
        files
            .map(|file| {
                (
                    file.path().strip_prefix(folder).unwrap().to_owned(),
                    is_program(file.path()),
                )
            })
            .collect()
    }

    #[test]
    fn the_archive_holds_the_whole_package_and_nothing_of_a_player() {
        let root = tempfile::tempdir().unwrap();
        let built = project(root.path());
        #[cfg(unix)]
        for program in [&built.game, &built.server] {
            std::fs::set_permissions(program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        for system in SYSTEMS {
            if archive::require_packer(system).is_err() {
                eprintln!("SKIPPED, this computer cannot pack for {system:?}");
                continue;
            }
            let name = format!("TheSpade-{}", system.name());
            let folder = root.path().join("dist").join(&name);
            pack(root.path(), &built, system, &folder).unwrap();
            #[cfg(unix)]
            if system == System::Macos {
                link_assets(&folder.join(APP)).unwrap();
            }
            let fresh = content(&folder);
            // Somebody has played from this folder, and keeps the saved game somewhere else than usual.
            for file in ["data/thespade.db", "config/thespade.toml", "partite/thespade.db"] {
                let file = folder.join(file);
                files::create_folder(file.parent().unwrap()).unwrap();
                files::write(&file, "mine").unwrap();
            }
            let elsewhere = root.path().join("elsewhere").join(system.name());
            files::create_folder(&elsewhere).unwrap();
            let archive = archive::pack(&folder, &parts(system), system).unwrap();
            archive::unpack(&archive, &elsewhere).unwrap();
            let unpacked = elsewhere.join(name);
            assert_eq!(content(&unpacked), fresh, "{system:?}");
            if cfg!(unix) {
                let programs = fresh.iter().filter(|(_, can_run)| *can_run).count();
                let is_linux = system == System::Linux;
                assert_eq!(programs, if is_linux { 3 } else { 2 }, "{system:?}: {fresh:?}");
            }
            // The server gives out a packed copy only if it is not older than its file, and an archive knows no parts of a second.
            let time = |file: &str| std::fs::metadata(unpacked.join(file)).unwrap().modified().unwrap();
            assert!(
                time("web/gl/thespade.js.gz") >= time("web/gl/thespade.js"),
                "{system:?}"
            );
        }
    }

    /// The starter as a file manager treats it: it puts the place of the file into the command and runs that somewhere else.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_double_click_on_linux_starts_the_server_in_a_window() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::process::Command;

        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let mut built = project(&root);
        // This server only tells how it was started.
        built.server = root.join("server");
        files::write(&built.server, "#!/bin/sh\necho \"$0 $*\"\n").unwrap();
        std::fs::set_permissions(&built.server, PermissionsExt::from_mode(0o755)).unwrap();
        let folder = root.join("TheSpade \"di prova\"");
        pack(&root, &built, System::Linux, &folder).unwrap();
        // The same file once more, written by another process: Linux does not run one that somebody has open for writing, and whatever another
        // test starts while `pack` writes keeps it open for a moment.
        let server = folder.join("thespade-server");
        let renew = r#"cp "$0" "$0.new" && mv "$0.new" "$0""#;
        let renewed = Command::new("sh").args(["-c", renew]).arg(&server).status();
        assert!(renewed.unwrap().success());
        let starter = folder.join(STARTER.0);
        let on_the_desktop = root.join("Gioca nel browser");
        symlink(&starter, &on_the_desktop).unwrap();
        for file in [&starter, &on_the_desktop] {
            assert_ne!(std::fs::metadata(file).unwrap().permissions().mode() & 0o111, 0);
            let text = std::fs::read_to_string(file).unwrap();
            assert!(text.contains("\nTerminal=true\n"));
            // In such a file every backslash is written twice.
            let command = text.lines().find_map(|line| line.strip_prefix("Exec=")).unwrap();
            let command = command
                .replace(r"\\", r"\")
                .replace("%k", &format!("'{}'", file.display()));
            let output = Command::new("sh").args(["-c", &command]).current_dir("/").output();
            let said = String::from_utf8(output.unwrap().stdout).unwrap();
            assert_eq!(said, format!("{} --window\n", server.display()));
        }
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
        for system in SYSTEMS {
            pack(root.path(), &built, system, &folder).unwrap();
            assert!(folder.join("data/thespade.db").exists() && folder.join("config/thespade.toml").exists());
        }
        assert!(!folder.join("web/gl/old.js").exists() && !folder.join("assets/old.glb").exists());
    }

    #[test]
    fn the_readme_speaks_only_of_the_system_at_hand() {
        let words = [
            ["Privacy e sicurezza", "Estrai tutto"],
            ["Privacy & Security", "Extract All"],
            ["Privacidad y seguridad", "Extraer todo"],
        ];
        for ((name, text), [privacy, extract]) in READMES.into_iter().zip(words) {
            for system in SYSTEMS {
                let text = readme(system, text);
                for other in SYSTEMS {
                    let tag = format!("[{}", other.name());
                    assert!(!text.contains(&tag), "{name}, {system:?} shows a mark");
                }
                assert_eq!(text.contains("thespade.exe"), system == System::Windows, "{name}");
                assert_eq!(text.contains("chmod"), system == System::Linux, "{name}");
                assert_eq!(text.contains(privacy), system == System::Macos, "{name}");
                assert_eq!(text.contains(extract), system == System::Windows, "{name}");
                assert_eq!(text.contains("\r\n"), system == System::Windows, "{name}");
                for line in text.lines() {
                    assert!(line.chars().count() <= 100, "too long for a small window: {line}");
                }
            }
        }
    }

    #[test]
    fn macos_finds_the_program_and_the_icon_that_the_description_names() {
        let icon = ICON.0.strip_suffix(".icns").unwrap();
        for (key, value) in [("Executable", GAME), ("IconFile", icon)] {
            let line = format!("<key>CFBundle{key}</key>\n  <string>{value}</string>");
            assert!(INFO.contains(&line), "{line}");
        }
    }

    /// Under this name Apple knows the game on every device.
    #[test]
    fn a_mac_and_an_iphone_know_the_game_by_the_same_name() {
        let name = "<key>CFBundleIdentifier</key>\n  <string>thespade.adventures</string>";
        for description in [INFO, include_str!("../package/ios/Info.plist")] {
            assert!(description.contains(name));
        }
    }

    /// The questions that somebody asks who has never seen this folder.
    #[test]
    fn the_readme_helps_with_the_first_start_the_other_computers_and_when_nothing_happens() {
        let titles = [
            [
                "PRIMA DI COMINCIARE",
                "COME SI GIOCA",
                "LA PRIMA VOLTA",
                "DA UN ALTRO COMPUTER DI CASA",
                "SE QUALCOSA NON VA",
                "LA PARTITA SALVATA",
            ],
            [
                "BEFORE YOU START",
                "HOW TO PLAY",
                "THE FIRST TIME",
                "FROM ANOTHER COMPUTER AT HOME",
                "IF SOMETHING GOES WRONG",
                "YOUR SAVED GAME",
            ],
            [
                "ANTES DE EMPEZAR",
                "CÓMO SE JUEGA",
                "LA PRIMERA VEZ",
                "DESDE OTRO EQUIPO DE CASA",
                "SI ALGO VA MAL",
                "LA PARTIDA GUARDADA",
            ],
        ];
        let answers = [
            ["Non succede niente", "più grande dello schermo: premi F", "driver"],
            ["Nothing happens", "larger than the screen: press F", "driver"],
            ["No pasa nada", "más grande que la pantalla: pulsa F", "controlador"],
        ];
        // The guides name the same key.
        let keys = [
            (include_str!("../../GUIDA.md"), "| F | Schermo intero |"),
            (include_str!("../../GUIDE.md"), "| F | Full screen |"),
            (include_str!("../../GUIA.md"), "| F | Pantalla completa |"),
        ];
        for (((name, text), titles), (answers, (guide, key))) in
            READMES.into_iter().zip(titles).zip(answers.into_iter().zip(keys))
        {
            for system in SYSTEMS {
                let text = readme(system, text);
                let places = titles.map(|title| text.find(title).unwrap_or_else(|| panic!("{name}: {title}")));
                assert!(places.is_sorted(), "{name}, {system:?}: {places:?}");
                for answer in answers.into_iter().chain(["http://192.168.1.20:8080"]) {
                    assert!(text.contains(answer), "{name}, {system:?}: {answer}");
                }
            }
            assert!(guide.contains(key), "{key}");
        }
    }

    /// Whoever starts the server reads the same words in its window.
    #[test]
    fn the_readme_quotes_the_server() {
        let texts = [
            include_str!("../../bins/thespade-server/texts/it.toml"),
            include_str!("../../bins/thespade-server/texts/en.toml"),
            include_str!("../../bins/thespade-server/texts/es.toml"),
        ];
        for ((name, readme), texts) in READMES.into_iter().zip(texts) {
            let line = texts.lines().find_map(|line| line.strip_prefix("other-devices = \""));
            let line = line.unwrap().trim_matches('"').trim();
            let line = line.replace("{address}", "http://192.168.1.20:8080");
            assert!(readme.contains(&line), "{name} has no line {line}");
        }
    }
}
