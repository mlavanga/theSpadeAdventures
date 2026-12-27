//! Gate G11: do the game, the server and the app for iPhone and iPad still compile for the other systems? Finds code that only one system knows,
//! long before anybody tries it there.

use std::path::PathBuf;
use std::process::Command;

use anyhow::Result;

use crate::native::{self, CROSS, GAME, SERVER};
use crate::{files, ios, proc};

/// One system of each other family is enough to find what does not compile. The CI builds and tests on the systems themselves.
const SYSTEMS: [&str; 2] = ["x86_64-pc-windows-gnu", "aarch64-apple-darwin"];

/// A check looks at no C code, but some libraries bring a little along, and Linux has no compiler that makes it for the systems of Apple. So here a
/// program that does nothing takes the place of the compiler.
const NO_C_CODE: [(&str, &str); 4] = [
    ("CC_aarch64_apple_darwin", "true"),
    ("AR_aarch64_apple_darwin", "true"),
    ("CC_aarch64_apple_ios", "true"),
    ("AR_aarch64_apple_ios", "true"),
];

pub fn run() -> Result<()> {
    let phone = ios::DEVICE.triple;
    native::require_installed(&[&SYSTEMS[..], &[phone]].concat())?;
    proc::run(&mut check(&[GAME, SERVER], &SYSTEMS))?;
    // A call of its own: a phone has no server.
    proc::run(check(&[ios::PACKAGE], &[phone]).envs(no_libraries()?))?;
    println!(
        "{GAME} and {SERVER} compile for {}, {} for {phone}",
        SYSTEMS.join(" and "),
        ios::PACKAGE
    );
    Ok(())
}

/// One call for several packages and systems, so that the common crates are checked once per system.
fn check(packages: &[&str], systems: &[&str]) -> Command {
    let mut cargo = proc::cargo();
    cargo.arg("check");
    cargo.args(packages.iter().flat_map(|package| ["-p", package]));
    cargo.args(systems.iter().flat_map(|system| ["--target", system]));
    cargo.env("CARGO_TARGET_DIR", CROSS);
    if cfg!(target_os = "linux") {
        cargo.envs(NO_C_CODE);
    }
    cargo
}

/// Whoever compiles C for iOS asks a Mac where its libraries are, even if nothing is compiled. This is the answer of all other computers: an empty
/// folder.
fn no_libraries() -> Result<Option<(&'static str, PathBuf)>> {
    if cfg!(target_os = "macos") {
        return Ok(None);
    }
    let folder = proc::root().join(CROSS).join("no-sdk");
    files::create_folder(&folder)?;
    Ok(Some(("SDKROOT", folder)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_checked_without_the_server_and_without_a_mac() {
        let call = check(&[ios::PACKAGE], &[ios::DEVICE.triple]);
        let words: Vec<_> = call.get_args().map(|word| word.to_string_lossy()).collect();
        assert_eq!(words.join(" "), "check -p thespade-ios --target aarch64-apple-ios");
        if cfg!(target_os = "linux") {
            // The names that the libraries look for come from the system.
            for tool in ["CC", "AR"] {
                let name = format!("{tool}_{}", ios::DEVICE.triple.replace('-', "_"));
                assert!(
                    call.get_envs().any(|(key, _)| key == name.as_str()),
                    "{name} is missing"
                );
            }
        }
    }
}
