//! Gates G6 and G7: scripts play the game like a person and say whether everything works (`e2e/play.mjs`) and how fast it is
//! (`e2e/speed.mjs`). This builds the game with its test hooks, which a player never gets, in places of its own.

use std::fs::File;
use std::process::Command;

use anyhow::Result;

use crate::native::{GAME, SERVER, Target};
use crate::{files, proc, screen, site, web};

const HOOKS: &str = "testhooks";
/// Kept apart from `dist/web`, the folder of the game without hooks.
const FOLDER: &str = "dist/e2e";
/// The desktop program with hooks is copied to here, because every other build of the game replaces it where cargo puts it.
const DESKTOP: &str = "dist/e2e-desktop";
/// Whoever plays from these two folders holds this lock, so that nobody changes them meanwhile.
const FOLDERS: &str = "target/e2e.lock";
/// The only option that `play.mjs` does not know.
const VISIBLE: &str = "--visible";

#[derive(clap::Args)]
pub struct Args {
    /// Options of e2e/play.mjs, for example --browser firefox or --desktop. `cargo xtask e2e -- --help` lists them. One more: with --visible you
    /// can watch. Otherwise the game runs on a screen of its own where that is possible, on Linux with KDE Plasma, and is in nobody's way
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    play: Vec<String>,
}

pub fn run(args: &Args) -> Result<()> {
    let has = |name: &str| args.play.iter().any(|option| option == name);
    let options = without(VISIBLE, &args.play);
    let game = match (has("--help"), has("--desktop")) {
        (true, _) => return node(None, "play.mjs", &options),
        (_, true) => Game::Desktop("debug"),
        _ => Game::Web(web::Care::Plain),
    };
    if matches!(game, Game::Web(_)) {
        compare_the_ends()?;
    }
    let screen = if has(VISIBLE) { None } else { screen::invisible() };
    if screen.is_some() {
        println!("the game will run on a screen that nobody sees; {VISIBLE} shows it");
    }
    game.play(screen, "play.mjs", &options)
}

/// In the browser and on phones a picture ends straight in the window, on most computers in one more copy. An example draws the same picture in
/// both ways and compares them. It needs a graphics card, but no window.
fn compare_the_ends() -> Result<()> {
    let example = [
        "run",
        "-p",
        "ts_render",
        "--example",
        "straight",
        "--",
        "artifacts/straight",
    ];
    proc::run(proc::cargo().args(example))
}

fn without(option: &str, options: &[String]) -> Vec<String> {
    options.iter().filter(|other| *other != option).cloned().collect()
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
    // Only the real screen shows how fast it is.
    let screen = None;
    if args.desktop {
        return Game::Desktop("release").play(screen, "speed.mjs", &["--desktop".into()]);
    }
    let game = Game::Web(web::Care::of_players(args.fast));
    game.play(screen, "speed.mjs", &["--browser".into(), args.browser.clone()])
}

/// The game with its test hooks.
enum Game {
    Web(web::Care),
    /// `debug` or `release`.
    Desktop(&'static str),
}

impl Game {
    /// Builds it and lets a script of `e2e` play it, on the real screen or on the one that `screen` opens.
    fn play(self, screen: Option<Command>, script: &str, options: &[String]) -> Result<()> {
        let (_folders, more) = self.prepare()?;
        let _screen = screen.is_none().then(|| screen::lock(screen::REAL)).transpose()?;
        node(screen, script, &[options, &more].concat())
    }

    /// The lock on the folders and what the script has to know. Somebody may be playing at this moment: until he has finished, nothing changes
    /// in the folders that are played from.
    fn prepare(self) -> Result<(File, Vec<String>)> {
        let this_computer = Target::this_computer()?;
        match self {
            Self::Web(care) => {
                let site = web::Args::game(FOLDER.into(), vec![HOOKS.into()], care);
                web::compile(&site, "gl")?;
                this_computer.build(SERVER)?;
                let folders = screen::lock(FOLDERS)?;
                site::build(&site)?;
                Ok((folders, Vec::new()))
            }
            Self::Desktop(profile) => {
                let mut build = proc::cargo();
                build.args(["build", "-p", GAME, "--features", HOOKS]);
                proc::run(build.args((profile == "release").then_some("--release")))?;
                let folders = screen::lock(FOLDERS)?;
                let (root, name) = (proc::root(), this_computer.system.program(GAME));
                let copy = root.join(DESKTOP).join(&name);
                files::create_folder(&root.join(DESKTOP))?;
                files::copy(&root.join("target").join(profile).join(name), &copy)?;
                Ok((folders, vec!["--program".into(), copy.display().to_string()]))
            }
        }
    }
}

/// Runs a script of `e2e`, on the real screen if there is no other.
fn node(screen: Option<Command>, script: &str, options: &[String]) -> Result<()> {
    let mut command = match screen {
        Some(mut screen) => {
            screen.arg("node");
            screen
        }
        None => Command::new("node"),
    };
    let script = proc::root().join("e2e").join(script);
    proc::run(command.arg(script).args(options).current_dir(proc::root()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_wants_to_watch_may_say_so_anywhere() {
        let read = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        let wanted = read(&["--browser", "firefox", "--lan"]);
        for place in 0..=wanted.len() {
            let mut options = wanted.clone();
            options.insert(place, VISIBLE.into());
            assert_eq!(without(VISIBLE, &options), wanted);
        }
        assert_eq!(without(VISIBLE, &wanted), wanted);
    }
}
