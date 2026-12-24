//! Gate G6: `e2e/play.mjs` plays the game like a person. This builds the game with its test hooks, which a player never gets, in
//! places of its own.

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
/// start this command with it.
const SCREEN: &str = "target/browser.lock";

#[derive(clap::Args)]
pub struct Args {
    /// Options of e2e/play.mjs, for example --browser firefox or --desktop; --help lists them
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    play: Vec<String>,
}

pub fn run(args: &Args) -> Result<()> {
    let has = |name: &str| args.play.iter().any(|option| option == name);
    let mut program = None;
    if !has("--help") {
        if has("--desktop") {
            proc::run(proc::cargo().args(["build", "-p", GAME, "--features", HOOKS]))?;
            let name = Target::this_computer()?.system.program(GAME);
            let (built, copy) = (
                proc::root().join("target").join("debug").join(&name),
                proc::root().join(DESKTOP),
            );
            files::create_folder(&copy)?;
            files::copy(&built, &copy.join(&name))?;
            program = Some(copy.join(name));
        } else {
            site::build(&web::Args::game(FOLDER.into(), vec![HOOKS.into()], false))?;
            Target::this_computer()?.build(SERVER)?;
        }
    }
    let _screen = screen()?;
    let script = proc::root().join("e2e").join("play.mjs");
    proc::run(
        Command::new("node")
            .arg(script)
            .args(
                program
                    .iter()
                    .flat_map(|program| ["--program".as_ref(), program.as_os_str()]),
            )
            .args(&args.play)
            .current_dir(proc::root()),
    )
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
