//! Copies of files and folders, with the path in every error.

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result};
use walkdir::{DirEntry, WalkDir};

/// Copies a folder with everything in it, over what is there already. Leaves out hidden files, and the entries directly in the
/// folder that `skip` names.
pub fn copy_folder(from: &Path, to: &Path, skip: &[&str]) -> Result<()> {
    let is_wanted = |entry: &DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() == 0 || !(name.starts_with('.') || (entry.depth() == 1 && skip.contains(&name.as_ref())))
    };
    for entry in WalkDir::new(from).into_iter().filter_entry(is_wanted) {
        let entry = entry.with_context(|| from.display().to_string())?;
        let target = to.join(entry.path().strip_prefix(from)?);
        if entry.file_type().is_dir() {
            create_folder(&target)?;
        } else {
            copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The same for a folder that nobody but xtask writes to: what is no longer in `from` disappears.
pub fn replace_folder(from: &Path, to: &Path, skip: &[&str]) -> Result<()> {
    remove_folder(to)?;
    copy_folder(from, to, skip)
}

/// With everything in it, if there is one.
pub fn remove_folder(folder: &Path) -> Result<()> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).with_context(|| format!("remove {}", folder.display()))?;
    }
    Ok(())
}

/// The copy is as old as the original. The server compares the times of a file and of its packed copy.
///
/// It is a new file: macOS ends a program at once whose file was overwritten since it last ran, and Linux does not let anybody write into
/// one that runs.
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    let copy = || -> std::io::Result<()> {
        if to.exists() {
            std::fs::remove_file(to)?;
        }
        std::fs::copy(from, to)?;
        let modified = std::fs::metadata(from)?.modified()?;
        File::options().write(true).open(to)?.set_modified(modified)
    };
    copy().with_context(|| format!("copy {} to {}", from.display(), to.display()))
}

pub fn create_folder(folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder).with_context(|| format!("create {}", folder.display()))
}

pub fn write(file: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    std::fs::write(file, content).with_context(|| format!("write {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_copied_without_hidden_and_skipped_entries_and_without_leftovers() {
        let folder = tempfile::tempdir().unwrap();
        let (from, to) = (folder.path().join("from"), folder.path().join("to"));
        for file in [
            "a.txt",
            "vendor/raw.bin",
            "deep/vendor/kept.bin",
            ".git/config",
            "deep/.stamp",
        ] {
            let file = from.join(file);
            create_folder(file.parent().unwrap()).unwrap();
            write(&file, "x").unwrap();
        }
        create_folder(&to).unwrap();
        write(&to.join("old.txt"), "x").unwrap();
        let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let file = File::options().write(true).open(from.join("a.txt")).unwrap();
        file.set_modified(past).unwrap();
        let copied = || {
            let files = WalkDir::new(&to).sort_by_file_name().into_iter().map(Result::unwrap);
            let files = files.filter(|entry| entry.file_type().is_file());
            let files = files.map(|entry| entry.path().strip_prefix(&to).unwrap().to_path_buf());
            files.collect::<Vec<_>>()
        };
        let kept = Path::new("deep").join("vendor").join("kept.bin");
        copy_folder(&from, &to, &["vendor"]).unwrap();
        assert_eq!(copied(), [Path::new("a.txt"), &kept, Path::new("old.txt")]);
        let copy = std::fs::metadata(to.join("a.txt")).unwrap();
        assert_eq!(copy.modified().unwrap(), past);
        replace_folder(&from, &to, &["vendor"]).unwrap();
        assert_eq!(copied(), [Path::new("a.txt"), &kept]);
    }

    /// On Windows nobody can replace a program that runs. There the error names the file.
    #[cfg(unix)]
    #[test]
    fn a_program_can_be_replaced_while_it_runs() {
        let folder = tempfile::tempdir().unwrap();
        let sleep = ["/bin/sleep", "/usr/bin/sleep"].map(Path::new);
        let sleep = sleep.into_iter().find(|file| file.exists()).unwrap();
        let program = folder.path().join("sleep");
        // The first copy is not made here: nothing runs a file that is still open for writing, and whatever another test starts at that moment
        // would keep it open.
        let made = std::process::Command::new("cp")
            .args([sleep, &program])
            .status()
            .unwrap();
        assert!(made.success());
        let mut running = std::process::Command::new(&program).arg("60").spawn().unwrap();
        let replaced = copy(sleep, &program);
        running.kill().unwrap();
        running.wait().unwrap();
        replaced.unwrap();
    }
}
