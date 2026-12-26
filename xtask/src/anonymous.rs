//! The compiler writes the folder of every source file into a program, for the messages of a crash. The libraries lie below the home folder of
//! whoever builds, so these paths name their account. Nobody who gets the game needs to know it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use walkdir::WalkDir;

/// Makes the account unreadable wherever a program names the home folder of this computer, and says how often it did.
pub fn hide_account(program: &Path) -> Result<usize> {
    let Some(home) = std::env::home_dir() else {
        return Ok(0);
    };
    let place = || program.display().to_string();
    let mut bytes = std::fs::read(program).with_context(place)?;
    let count = hide(&mut bytes, home.as_os_str().as_encoded_bytes());
    if count > 0 {
        std::fs::write(program, bytes).with_context(place)?;
    }
    Ok(count)
}

/// Every file in `folder` that still names the home folder of whoever builds, or the folder of the project.
pub fn whatever_names(folder: &Path, project: &Path) -> Result<Vec<PathBuf>> {
    let home = std::env::home_dir().unwrap_or_default();
    // `/` is everywhere, and names nobody.
    let places = [home.as_path(), project].map(|place| place.as_os_str().as_encoded_bytes());
    let places = places.into_iter().filter(|place| place.len() > 1);
    let places: Vec<_> = places.collect();
    let mut found = Vec::new();
    for file in WalkDir::new(folder) {
        let file = file.with_context(|| folder.display().to_string())?;
        if !file.file_type().is_file() {
            continue;
        }
        let bytes = std::fs::read(file.path()).with_context(|| file.path().display().to_string())?;
        if places.iter().any(|place| find(&bytes, place).is_some()) {
            found.push(file.path().strip_prefix(folder)?.to_owned());
        }
    }
    Ok(found)
}

/// Where `part` begins. A program has so many bytes that only the places with the right first byte are compared.
fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    let first = part.first()?;
    let mut from = 0;
    while let Some(at) = bytes[from..].iter().position(|byte| byte == first) {
        from += at;
        if bytes[from..].starts_with(part) {
            return Some(from);
        }
        from += 1;
    }
    None
}

/// The last folder of `home` becomes a row of crosses. The length stays, so nothing in the program moves.
fn hide(bytes: &mut [u8], home: &[u8]) -> usize {
    let is_border = |byte: &u8| matches!(byte, b'/' | b'\\');
    let account = home.iter().rposition(is_border).map_or(0, |at| at + 1);
    // Nobody's: `/`, `/root`
    if account < 2 || account == home.len() {
        return 0;
    }
    let mut count = 0;
    let mut from = 0;
    while let Some(at) = find(&bytes[from..], home) {
        from += at + home.len();
        bytes[from - (home.len() - account)..from].fill(b'x');
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_does_not_name_who_has_built_it() {
        let hidden = |text: &str, home: &str| {
            let mut bytes = text.as_bytes().to_vec();
            let count = hide(&mut bytes, home.as_bytes());
            (String::from_utf8(bytes).unwrap(), count)
        };
        let text = "at /home/anna/.cargo/a.rs\0/home/anna/b.rs /home/otto/c.rs anna";
        let expected = "at /home/xxxx/.cargo/a.rs\0/home/xxxx/b.rs /home/otto/c.rs anna";
        assert_eq!(hidden(text, "/home/anna"), (expected.into(), 2));
        assert_eq!(
            hidden(r"at C:\Users\Anna\a.rs", r"C:\Users\Anna"),
            (r"at C:\Users\xxxx\a.rs".into(), 1)
        );
        for nobody in ["/", "/root", ""] {
            assert_eq!(hidden("/root/a.rs", nobody), ("/root/a.rs".into(), 0), "{nobody}");
        }
    }

    #[test]
    fn a_program_that_names_nobody_stays_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("program");
        std::fs::write(&program, "nothing").unwrap();
        assert_eq!(hide_account(&program).unwrap(), 0);
        let home = std::env::home_dir().unwrap();
        std::fs::write(&program, format!("{}/a.rs", home.display())).unwrap();
        assert_eq!(hide_account(&program).unwrap(), 1);
        assert!(
            !std::fs::read_to_string(&program)
                .unwrap()
                .contains(&home.display().to_string())
        );
    }
}
