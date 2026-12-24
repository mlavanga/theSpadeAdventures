//! Where a window opens: on the screen of this computer, which everybody shares, or on one of its own that nobody sees.

use std::fs::{File, TryLockError};
use std::process::Command;

use anyhow::{Context, Result};

use crate::proc;

/// Whoever opens a window on the real screen holds this lock, so that two games never share it. The same one as `flock target/browser.lock`:
/// do not start a command that takes it with `flock`.
pub const REAL: &str = "target/browser.lock";

/// The beginning of a command. Whatever program follows runs on a screen of its own, drawn by the real graphics chip, and nobody sees or hears
/// it. Several of them can run side by side. Nothing waits there for a screen to refresh, so timing needs the real one. `None` where there is
/// no such screen: `e2e/tools/invisible.sh` needs KDE Plasma, and systemd to end whatever is left at the end.
pub fn invisible() -> Option<Command> {
    let can_run = cfg!(target_os = "linux") && ["kwin_wayland", "systemd-run"].into_iter().all(is_installed);
    can_run.then(|| {
        let mut command = Command::new(proc::root().join("e2e/tools/invisible.sh"));
        // Our browsers are silent of their own accord, the desktop program is not. PipeWire plays it no louder than this.
        command.env("PIPEWIRE_ALSA", "{ channelmix.max-volume=0.0 }");
        command
    })
}

fn is_installed(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}

/// Waits until nobody else holds this lock. It is given back when the file is closed.
pub fn lock(name: &str) -> Result<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(proc::root().join(name))
        .with_context(|| format!("cannot open {name}"))?;
    if let Err(TryLockError::WouldBlock) = file.try_lock() {
        println!("another game is running; waiting for {name}");
    }
    file.lock().with_context(|| format!("cannot lock {name}"))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its own tests are in `e2e/tests/screen.test.mjs`.
    #[test]
    fn a_command_on_the_invisible_screen_runs_as_it_does_anywhere_else() {
        // Only a computer with KDE Plasma has one.
        let Some(mut screen) = invisible() else { return };
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let ask = r#"echo "on $WAYLAND_DISPLAY in $PWD"; echo trouble >&2; exit 7"#;
        let output = screen.args(["sh", "-c", ask]).current_dir(&folder).output().unwrap();
        let said = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(7), "{said}{errors}");
        assert!(said.starts_with("on invisible-"), "{said}");
        assert!(said.ends_with(&format!(" in {}\n", folder.display())), "{said}");
        assert_eq!(errors, "trouble\n");
    }

    #[test]
    fn programs_are_found_where_the_system_looks_for_them() {
        assert!(is_installed(if cfg!(windows) { "cmd.exe" } else { "sh" }));
        assert!(!is_installed("no-such-program"));
    }
}
