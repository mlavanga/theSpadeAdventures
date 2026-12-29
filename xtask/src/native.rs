//! The programs that players start, the desktop game and the server, built for this computer or for another system.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{linux, macos, proc};

/// The desktop program. It is a program with a window, the server one with a console.
pub const GAME: &str = "thespade";
pub const SERVER: &str = "thespade-server";

/// Builds for other systems lie in a folder of their own: in the common one they block every other build.
pub const CROSS: &str = "target/cross";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Windows,
    Macos,
}

impl System {
    fn of(triple: &str) -> Result<Self> {
        let is = |name: &str| triple.split('-').any(|part| part == name);
        match () {
            () if is("windows") => Ok(Self::Windows),
            () if is("darwin") => Ok(Self::Macos),
            () if is("linux") => Ok(Self::Linux),
            () => bail!("{triple} is no system that the desktop program is made for"),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Windows => "windows",
            Self::Macos => "macos",
        }
    }

    /// File name of a program.
    pub fn program(self, name: &str) -> String {
        match self {
            Self::Windows => format!("{name}.exe"),
            Self::Linux | Self::Macos => name.into(),
        }
    }
}

/// What a program is built for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    triple: String,
    is_this_computer: bool,
    pub system: System,
}

impl Target {
    pub fn this_computer() -> Result<Self> {
        let version = proc::capture(proc::cargo().arg("-vV"))?;
        let version = String::from_utf8_lossy(&version.stdout).into_owned();
        let triple = version.lines().find_map(|line| line.strip_prefix("host: "));
        let triple = triple.context("cargo does not say which system this is")?.to_owned();
        Ok(Self {
            system: System::of(&triple)?,
            triple,
            is_this_computer: true,
        })
    }

    /// The system with this name in Rust, for example `x86_64-pc-windows-gnu`. Without a name it is this computer.
    pub fn named(triple: Option<&str>) -> Result<Self> {
        let this = Self::this_computer()?;
        match triple {
            Some(triple) if triple != this.triple => {
                let system = System::of(triple)?;
                require_installed(&[triple])?;
                Ok(Self {
                    triple: triple.into(),
                    is_this_computer: false,
                    system,
                })
            }
            _ => Ok(this),
        }
    }

    pub fn triple(&self) -> &str {
        &self.triple
    }

    /// Whether the programs can be started here.
    pub fn is_this_computer(&self) -> bool {
        self.is_this_computer
    }

    /// The cargo call that builds a package for players.
    pub fn release(&self, package: &str) -> Result<Command> {
        // The server needs none of them.
        let has_doors = package == GAME && self.is_this_computer && self.triple == linux::TRIPLE;
        let doors = has_doors.then(linux::doors).transpose()?;
        Ok(self.call(package, doors.as_deref()))
    }

    fn call(&self, package: &str, doors: Option<&Path>) -> Command {
        let mut cargo = proc::cargo();
        if self.triple.ends_with("-msvc") {
            // Puts Microsoft's runtime into the program: a fresh Windows does not have it.
            let flags = r#".rustflags=["-Ctarget-feature=+crt-static"]"#;
            cargo.arg("--config").arg(format!("target.{}{flags}", self.triple));
        }
        if self.system == System::Macos {
            // The names of all functions have to go before the linker signs the program, see `shrink` in dist.rs.
            cargo.args(["--config", r#"profile.release.strip="symbols""#]);
            cargo.env("MACOSX_DEPLOYMENT_TARGET", macos::OLDEST);
        }
        let action = if doors.is_some() { "rustc" } else { "build" };
        cargo.args([action, "--release", "-p", package]);
        if !self.is_this_computer {
            cargo.args(["--target", &self.triple]).env("CARGO_TARGET_DIR", CROSS);
        }
        if let Some(doors) = doors {
            // Only the last crate gets it, so nothing else is compiled again.
            let mut argument = OsString::from("-Clink-arg=");
            argument.push(doors);
            cargo.args(["--bin", package, "--"]).arg(argument);
        }
        cargo
    }

    /// Where [`Self::release`] puts the program.
    pub fn program(&self, package: &str) -> PathBuf {
        let root = proc::root();
        let folder = if self.is_this_computer {
            root.join("target")
        } else {
            root.join(CROSS).join(&self.triple)
        };
        folder.join("release").join(self.system.program(package))
    }

    /// Builds a program and says where it is.
    pub fn build(&self, package: &str) -> Result<PathBuf> {
        let patience = match package {
            GAME => ". At the end the game is optimised as a whole: for minutes nothing seems to happen",
            _ => "",
        };
        println!("{package} for {}{patience}", self.triple);
        proc::run(&mut self.release(package)?)?;
        Ok(self.program(package))
    }
}

/// Names the systems that this Rust cannot build for yet. It does not install them: that is up to the owner of the computer.
pub fn require_installed(triples: &[&str]) -> Result<()> {
    let list = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .current_dir(proc::root())
        .output();
    // A Rust from somewhere else has no rustup. Then cargo itself says what is missing.
    let Ok(list) = list else { return Ok(()) };
    let installed = String::from_utf8_lossy(&list.stdout).into_owned();
    let missing = missing(triples, &installed);
    if list.status.success() && !missing.is_empty() {
        let missing = missing.join(" ");
        bail!("this Rust cannot build for {missing} yet. To install what it needs: rustup target add {missing}");
    }
    Ok(())
}

fn missing<'a>(triples: &[&'a str], installed: &str) -> Vec<&'a str> {
    let is_missing = |triple: &&str| !installed.lines().any(|line| line.trim() == *triple);
    triples.iter().copied().filter(is_missing).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(triple: &str, is_this_computer: bool) -> Target {
        Target {
            triple: triple.into(),
            is_this_computer,
            system: System::of(triple).unwrap(),
        }
    }

    fn arguments(call: &Command) -> String {
        let arguments: Vec<_> = call.get_args().map(|argument| argument.to_string_lossy()).collect();
        arguments.join(" ")
    }

    #[test]
    fn systems_are_told_apart_by_their_rust_names() {
        for (triple, system) in [
            ("x86_64-unknown-linux-gnu", System::Linux),
            ("aarch64-unknown-linux-gnu", System::Linux),
            ("x86_64-pc-windows-gnu", System::Windows),
            ("x86_64-pc-windows-msvc", System::Windows),
            ("aarch64-apple-darwin", System::Macos),
        ] {
            assert_eq!(System::of(triple).unwrap(), system);
        }
        assert!(System::of("wasm32-unknown-unknown").is_err());
        Target::this_computer().unwrap();
    }

    #[test]
    fn programs_for_another_system_are_built_in_a_folder_of_their_own() {
        let windows = target("x86_64-pc-windows-gnu", false);
        let call = windows.release(GAME).unwrap();
        assert_eq!(
            arguments(&call),
            "build --release -p thespade --target x86_64-pc-windows-gnu"
        );
        let folder = call.get_envs().find(|(name, _)| *name == "CARGO_TARGET_DIR");
        assert_eq!(folder, Some(("CARGO_TARGET_DIR".as_ref(), Some(CROSS.as_ref()))));
        let program = windows.program(GAME);
        assert!(
            program.ends_with("target/cross/x86_64-pc-windows-gnu/release/thespade.exe"),
            "{program:?}"
        );
        let here = target(linux::TRIPLE, true);
        assert!(here.program(GAME).ends_with("target/release/thespade"));
    }

    #[test]
    fn only_the_game_for_linux_gets_the_doors_to_older_functions() {
        let linux = target(linux::TRIPLE, true);
        assert_eq!(
            arguments(&linux.call(GAME, Some(Path::new("doors.o")))),
            "rustc --release -p thespade --bin thespade -- -Clink-arg=doors.o"
        );
        for (system, package) in [
            (&linux, SERVER),
            (&target("aarch64-unknown-linux-gnu", true), GAME),
            (&target("aarch64-apple-darwin", false), GAME),
        ] {
            let call = arguments(&system.release(package).unwrap());
            assert!(call.contains(&format!("build --release -p {package}")), "{call}");
        }
    }

    #[test]
    fn on_windows_the_programs_bring_the_runtime_along() {
        let windows = target("x86_64-pc-windows-msvc", true);
        for package in [GAME, SERVER] {
            let call = arguments(&windows.release(package).unwrap());
            assert!(
                call.starts_with("--config target.x86_64-pc-windows-msvc.rustflags="),
                "{call}"
            );
        }
    }

    #[test]
    fn missing_systems_are_named() {
        let installed = "wasm32-unknown-unknown\nx86_64-pc-windows-gnu\n";
        let wanted = ["x86_64-pc-windows-gnu", "aarch64-apple-darwin"];
        assert_eq!(missing(&wanted, installed), ["aarch64-apple-darwin"]);
    }
}
