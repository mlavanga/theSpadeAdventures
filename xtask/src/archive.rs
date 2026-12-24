//! A package as one file to pass on. It is packed with the tools that the systems bring along, and like them it remembers which files are
//! programs: a mail, a cloud or a USB stick forgets that.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::native::System;
use crate::proc;

/// The program that packs for this system, with everything but the names of the archive and of what goes into it.
fn packer(system: System) -> Command {
    let (program, options): (_, &[&str]) = match system {
        // Windows opens nothing else with a double click. The tar that it brings along makes such archives too, the one of Linux does not.
        System::Windows if cfg!(windows) => ("tar", &["-a", "-c", "-f"]),
        // Without the owner of the files, and it fails if something is missing.
        System::Windows => ("zip", &["-q", "-r", "-X", "-MM"]),
        // Without the name of whoever packs.
        System::Linux | System::Macos => ("tar", &["--numeric-owner", "-c", "-z", "-f"]),
    };
    let mut command = Command::new(program);
    command.args(options);
    command
}

/// Fails if this computer cannot pack for a system. Whoever asks before the build does not wait half an hour for the answer.
pub fn require_packer(system: System) -> Result<()> {
    let packer = packer(system);
    let program = packer.get_program();
    let about = format!("without {} nobody can pack for {}", program.display(), system.name());
    let question = if program == "zip" { "-v" } else { "--version" };
    proc::capture(Command::new(program).arg(question))
        .context(about)
        .map(|_| ())
}

/// Puts `parts` of a folder into an archive beside it, inside a folder of the same name. An older archive makes way.
pub fn pack(folder: &Path, parts: &[String], system: System) -> Result<PathBuf> {
    let about = || format!("pack {}", folder.display());
    let name = folder.file_name().with_context(about)?.to_string_lossy();
    let around = folder.parent().with_context(about)?;
    let ending = match system {
        System::Windows => "zip",
        System::Linux | System::Macos => "tar.gz",
    };
    let file = format!("{name}.{ending}");
    let archive = around.join(&file);
    // `zip` would add to the old one.
    if archive.exists() {
        std::fs::remove_file(&archive).with_context(|| format!("remove {}", archive.display()))?;
    }
    let mut packer = packer(system);
    packer.current_dir(around).arg(&file);
    packer.args(parts.iter().map(|part| format!("{name}/{part}")));
    if let Err(error) = proc::capture(&mut packer) {
        // Nobody shall pass on half an archive.
        let _ = std::fs::remove_file(&archive);
        return Err(error.context(about()));
    }
    Ok(archive)
}

/// Unpacks an archive into a folder that exists.
pub fn unpack(archive: &Path, to: &Path) -> Result<()> {
    let is_zip = archive.extension() == Some("zip".as_ref());
    // The tar of Windows and of macOS reads both kinds, the one of Linux does not.
    let (program, option) = if is_zip && cfg!(target_os = "linux") {
        ("unzip", "-q")
    } else {
        ("tar", "-xf")
    };
    proc::capture(Command::new(program).arg(option).arg(archive).current_dir(to)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files;

    #[test]
    fn nobody_gets_half_an_archive() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("package");
        files::create_folder(&folder).unwrap();
        files::write(&folder.join("here"), "x").unwrap();
        for system in [System::Linux, System::Windows, System::Macos] {
            if require_packer(system).is_err() {
                eprintln!("SKIPPED, this computer cannot pack for {system:?}");
                continue;
            }
            let archive = pack(&folder, &["here".into()], system).unwrap();
            assert!(archive.exists());
            let error = pack(&folder, &["here".into(), "gone".into()], system).unwrap_err();
            assert!(format!("{error:#}").contains("package"), "{error:#}");
            assert!(
                !archive.exists(),
                "{system:?}: neither the old one nor a part of the new one"
            );
        }
    }
}
