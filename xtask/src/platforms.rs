//! Gate G11: do the game and the server still compile for the other systems? Finds code that only one system knows, long before
//! anybody tries it there.

use std::process::Command;

use anyhow::Result;

use crate::native::{self, CROSS, GAME, SERVER};
use crate::proc;

/// One system of each other family is enough to find what does not compile. The CI builds and tests on the systems themselves.
const SYSTEMS: [&str; 2] = ["x86_64-pc-windows-gnu", "aarch64-apple-darwin"];

/// A check looks at no C code, but some libraries bring a little along, and Linux has no compiler that makes it for macOS. So here a
/// program that does nothing takes the place of the compiler.
const NO_C_CODE: [(&str, &str); 2] = [("CC_aarch64_apple_darwin", "true"), ("AR_aarch64_apple_darwin", "true")];

pub fn run() -> Result<()> {
    native::require_installed(&SYSTEMS)?;
    proc::run(&mut check())?;
    println!("{GAME} and {SERVER} compile for {}", SYSTEMS.join(" and "));
    Ok(())
}

/// One call for everything, so that the common crates are checked once per system.
fn check() -> Command {
    let mut cargo = proc::cargo();
    cargo.args(["check", "-p", GAME, "-p", SERVER]);
    cargo.args(SYSTEMS.iter().flat_map(|system| ["--target", system]));
    cargo.env("CARGO_TARGET_DIR", CROSS);
    if cfg!(target_os = "linux") {
        cargo.envs(NO_C_CODE);
    }
    cargo
}
