//! Looks into a finished program for macOS: from which system on does it start, and does it name functions that Apple keeps for itself? It reads the
//! file itself, so it works on every system and says the same everywhere.

use std::path::Path;

use anyhow::{Context, Result, ensure};

use crate::windows::{u16, u32};

/// The first macOS on which the game starts: the library for the sound (`cpal`) names `AudioHardwareDestroyProcessTap`, which older ones do not have,
/// and a program with a name that nobody knows does not even begin. `package/Info.plist` says it as well, so that an older Mac tells the player why.
pub const OLDEST: &str = "14.2";

#[derive(Debug, Default, PartialEq, Eq)]
struct Program {
    /// The first system for which the linker has made it: 14, 2.
    oldest: [usize; 2],
    /// Functions and values of the system, as the linker calls them: with a stroke in front.
    borrowed: Vec<String>,
}

/// Fails if a program needs a newer system than the players are told, or names something for which the App Store would refuse it.
pub fn check(program: &Path) -> Result<()> {
    let bytes = std::fs::read(program).with_context(|| program.display().to_string())?;
    let found = read(&bytes).with_context(|| format!("{} is no program for macOS", program.display()))?;
    let private = private(&found);
    ensure!(
        private.is_empty(),
        "{} names functions that macOS keeps for itself, and the App Store refuses it for that: {} (bins/thespade/src/blur.rs)",
        program.display(),
        private.join(", ")
    );
    let [first, second] = found.oldest;
    ensure!(
        format!("{first}.{second}") == OLDEST,
        "{} is made for macOS {first}.{second}, and the players are told {OLDEST}",
        program.display()
    );
    Ok(())
}

/// The names of the two libraries that draw the windows of macOS: `CGS` and `SLS`, then a word. `CGShieldingWindowLevel` is for everybody.
fn private(program: &Program) -> Vec<&str> {
    let is_private = |name: &&str| {
        let word = ["_CGS", "_SLS"].iter().find_map(|library| name.strip_prefix(library));
        word.is_some_and(|word| word.starts_with(|first: char| first.is_ascii_uppercase()))
    };
    let names = program.borrowed.iter().map(String::as_str);
    names.filter(is_private).collect()
}

/// The head, the list of commands to the system and the table of names of Apple's format "Mach-O", for processors with 64 bits.
fn read(bytes: &[u8]) -> Option<Program> {
    const MARK: usize = 0xfeed_facf;
    /// `LC_SYMTAB` and `LC_BUILD_VERSION`.
    const NAMES: usize = 0x02;
    const MADE_FOR: usize = 0x32;
    if u32(bytes, 0)? != MARK {
        return None;
    }
    let mut program = Program::default();
    let mut at = 32;
    for _ in 0..u32(bytes, 16)? {
        match u32(bytes, at)? {
            NAMES => {
                program.borrowed = borrowed(bytes, u32(bytes, at + 8)?, u32(bytes, at + 12)?, u32(bytes, at + 16)?)?
            }
            MADE_FOR => program.oldest = [u16(bytes, at + 14)?, (*bytes.get(at + 13)?).into()],
            _ => {}
        }
        at += u32(bytes, at + 4)?;
    }
    Some(program)
}

/// Every entry of the table begins with the place of its name among all names and with what it is. The program has to find elsewhere whatever has
/// neither a place of its own (`N_TYPE`) nor is only there for people who look for faults (`N_STAB`).
fn borrowed(bytes: &[u8], table: usize, count: usize, names: usize) -> Option<Vec<String>> {
    const HAS_PLACE: u8 = 0x0e;
    const FOR_PEOPLE: u8 = 0xe0;
    let mut borrowed = Vec::new();
    for entry in (0..count).map(|index| table + 16 * index) {
        if bytes.get(entry + 4)? & (HAS_PLACE | FOR_PEOPLE) == 0 {
            let name = bytes
                .get(names + u32(bytes, entry)?..)?
                .split(|byte| *byte == 0)
                .next()?;
            borrowed.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    Some(borrowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest file with everything that is read here: two commands and a table of names. The first name belongs to the program itself.
    fn program(oldest: [u8; 2], borrowed: &[&str]) -> Vec<u8> {
        let word = |number: usize| u32::try_from(number).unwrap().to_le_bytes();
        let (mut table, mut names) = (Vec::new(), b"\0".to_vec());
        for (index, name) in ["__mh_execute_header"].iter().chain(borrowed).enumerate() {
            table.extend(word(names.len()));
            table.extend([if index == 0 { 0x0f } else { 0x01 }, 0, 0, 0]);
            table.extend([0; 8]);
            names.extend(name.as_bytes());
            names.push(0);
        }
        let at = 32 + 24 + 24;
        let mut bytes: Vec<u8> = [0xfeed_facf, 0x0100_000c, 0, 2, 2, 48, 0, 0]
            .into_iter()
            .flat_map(word)
            .collect();
        bytes.extend([0x32, 24, 1].into_iter().flat_map(word));
        bytes.extend([0, oldest[1], oldest[0], 0]);
        bytes.extend([0; 8]);
        bytes.extend(
            [2, 24, at, 1 + borrowed.len(), at + table.len(), names.len()]
                .into_iter()
                .flat_map(word),
        );
        bytes.extend(table);
        bytes.extend(names);
        bytes
    }

    #[test]
    fn what_a_program_borrows_and_its_oldest_system_are_found() {
        let found = read(&program([14, 2], &["_CGMainDisplayID", "_objc_msgSend"])).unwrap();
        assert_eq!(found.oldest, [14, 2]);
        assert_eq!(found.borrowed, ["_CGMainDisplayID", "_objc_msgSend"]);
        for broken in [&b"MZ"[..], &program([14, 2], &["_objc_msgSend"])[..90]] {
            assert_eq!(read(broken), None);
        }
    }

    #[test]
    fn a_program_that_the_store_refuses_is_refused_here_with_the_reason() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game");
        let check = |bytes: Vec<u8>| {
            std::fs::write(&file, bytes).unwrap();
            check(&file).map_err(|error| error.to_string())
        };
        let public = ["_CGShieldingWindowLevel", "_CGSizeZero", "_kCGColorSpaceSRGB"];
        check(program([14, 2], &public)).unwrap();
        // With these two names Apple has sent back other programs that use the same library for their window.
        let blur = [
            "_CGSMainConnectionID",
            "_CGShieldingWindowLevel",
            "_CGSSetWindowBackgroundBlurRadius",
        ];
        let refused = check(program([14, 2], &blur)).unwrap_err();
        assert!(
            refused.contains("_CGSMainConnectionID, _CGSSetWindowBackgroundBlurRadius (bins"),
            "{refused}"
        );
        assert!(check(program([14, 2], &["_SLSMainConnectionID"])).is_err());
        let newer = check(program([15, 0], &public)).unwrap_err();
        assert!(
            newer.contains("made for macOS 15.0") && newer.contains(OLDEST),
            "{newer}"
        );
        assert!(check(b"nothing".to_vec()).unwrap_err().contains("no program for macOS"));
    }

    /// Whoever takes one of the two names out of the game, or gets a new library for the window, finds the reason there.
    #[test]
    fn the_game_brings_the_two_names_itself() {
        let game = include_str!("../../bins/thespade/src/blur.rs");
        for name in ["CGSMainConnectionID", "CGSSetWindowBackgroundBlurRadius"] {
            assert!(game.contains(&format!("extern \"C\" fn {name}(")), "{name}");
        }
    }
}
