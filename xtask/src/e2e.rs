//! Gates G6 and G7: scripts play the game like a person and say whether everything works (`e2e/play.mjs`) and how fast it is
//! (`e2e/speed.mjs`). This builds the game with its test hooks, which a player never gets, in places of its own.

use std::fs::{File, TryLockError};
use std::process::Command;

use anyhow::{Context, Result};

use crate::native::{GAME, SERVER, Target};
use crate::{files, proc, site, web};

const HOOKS: &str = "testhooks";
/// Kept apart from `dist/web`, the folder of the game without hooks.
const FOLDER: &str = "dist/e2e";
/// The desktop program with hooks is copied to here, because every other build of the game replaces it where cargo puts it.
const DESKTOP: &str = "dist/e2e-desktop";
/// Whoever opens a window takes this lock, so that two games never share one screen. The same one as `flock target/browser.lock`: do not
/// start these commands with it.
const SCREEN: &str = "target/browser.lock";

#[derive(clap::Args)]
pub struct Args {
    /// Options of e2e/play.mjs, for example --browser firefox or --desktop. `cargo xtask e2e -- --help` lists them
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    play: Vec<String>,
}

pub fn run(args: &Args) -> Result<()> {
    let has = |name: &str| args.play.iter().any(|option| option == name);
    let game = match (has("--help"), has("--desktop")) {
        (true, _) => return node("play.mjs", &args.play),
        (_, true) => Game::Desktop("debug"),
        _ => Game::Web(web::Care::Plain),
    };
    game.play("play.mjs", &args.play)
}

#[derive(clap::Args)]
pub struct Bench {
    /// Measure the desktop program instead of a browser
    #[arg(long)]
    desktop: bool,
    /// chrome, brave or firefox
    #[arg(long, default_value = "chrome")]
    browser: String,
    /// Skip wasm-opt: ready minutes sooner, but players get a faster game
    #[arg(long)]
    fast: bool,
}

pub fn bench(args: &Bench) -> Result<()> {
    if args.desktop {
        return Game::Desktop("release").play("speed.mjs", &["--desktop".into()]);
    }
    let game = Game::Web(web::Care::of_players(args.fast));
    game.play("speed.mjs", &["--browser".into(), args.browser.clone()])
}

/// The game with its test hooks.
enum Game {
    Web(web::Care),
    /// `debug` or `release`.
    Desktop(&'static str),
}

impl Game {
    /// Builds it and lets a script of `e2e` play it.
    fn play(self, script: &str, options: &[String]) -> Result<()> {
        let (_screen, more) = self.prepare()?;
        node(script, &[options, &more].concat())
    }

    /// The screen and what the script has to know. Somebody may be playing at this moment: until the screen is free, nothing changes in the
    /// folders that are played from.
    fn prepare(self) -> Result<(File, Vec<String>)> {
        let this_computer = Target::this_computer()?;
        match self {
            Self::Web(care) => {
                let site = web::Args::game(FOLDER.into(), vec![HOOKS.into()], care);
                web::compile(&site, "gl")?;
                this_computer.build(SERVER)?;
                let screen = screen()?;
                site::build(&site)?;
                Ok((screen, Vec::new()))
            }
            Self::Desktop(profile) => {
                let mut build = proc::cargo();
                build.args(["build", "-p", GAME, "--features", HOOKS]);
                proc::run(build.args((profile == "release").then_some("--release")))?;
                let screen = screen()?;
                let (root, name) = (proc::root(), this_computer.system.program(GAME));
                let copy = root.join(DESKTOP).join(&name);
                files::create_folder(&root.join(DESKTOP))?;
                files::copy(&root.join("target").join(profile).join(name), &copy)?;
                Ok((screen, vec!["--program".into(), copy.display().to_string()]))
            }
        }
    }
}

fn node(script: &str, options: &[String]) -> Result<()> {
    let script = proc::root().join("e2e").join(script);
    proc::run(Command::new("node").arg(script).args(options).current_dir(proc::root()))
}

/// Waits until the screen is free. It is given back when the file is closed.
fn screen() -> Result<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(proc::root().join(SCREEN))
        .with_context(|| format!("cannot open {SCREEN}"))?;
    if let Err(TryLockError::WouldBlock) = file.try_lock() {
        println!("another window is open; waiting for {SCREEN}");
    }
    file.lock().with_context(|| format!("cannot lock {SCREEN}"))?;
    Ok(file)
}
