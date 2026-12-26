//! Whether a finished program starts on a Linux that it has never seen: which libraries has it to provide, and how new a C library?
//! It reads the file itself, so it says the same everywhere.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::proc;

/// The systems for which [`doors`] exist.
pub const TRIPLE: &str = "x86_64-unknown-linux-gnu";
/// The newest C library that a program may ask for. Ubuntu 22.04 has it, Debian 12, Fedora 36 and whatever came later.
const NEWEST: Version = (2, 35);
/// Whatever draws windows and plays sound on Linux needs these as well.
const SYSTEM: [&str; 6] = [
    "ld-linux-x86-64.so.2",
    "libasound.so.2",
    "libc.so.6",
    "libgcc_s.so.1",
    "libm.so.6",
    "libwayland-client.so.0",
];

type Version = (u32, u32);

#[derive(Debug, PartialEq, Eq)]
struct Program {
    libraries: Vec<String>,
    needs: Vec<Need>,
    /// With an older C library it does not start.
    glibc: Version,
}

/// A version of a library in which a program looks for functions.
#[derive(Debug, PartialEq, Eq)]
struct Need {
    /// Where it stands in the file
    at: usize,
    /// Which of the libraries
    library: usize,
    /// The program looks for itself whether the functions are there.
    is_weak: bool,
    /// Of the C library, if it is one of them.
    glibc: Version,
}

/// Builds the file that leads the game to the first version of some functions, and says where it is.
pub fn doors() -> Result<PathBuf> {
    let source = proc::root().join("xtask").join("package").join("glibc.s");
    let text = std::fs::read(&source).with_context(|| source.display().to_string())?;
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    // Cargo only knows the name of the file, so another content gets another name.
    let object = format!("glibc-{:016x}.o", hasher.finish());
    let object = proc::root().join("target").join(object);
    proc::capture(Command::new("cc").arg("-c").arg(&source).arg("-o").arg(&object))?;
    Ok(object)
}

/// Fails if a program needs more than a Linux of the last years has. Says what it needs.
pub fn check(program: &Path) -> Result<String> {
    let bytes = std::fs::read(program).with_context(|| program.display().to_string())?;
    let found = read(&bytes).with_context(|| format!("{} is no program for Linux", program.display()))?;
    let foreign = |name: &&String| !SYSTEM.contains(&name.as_str());
    if let Some(name) = found.libraries.iter().find(foreign) {
        bail!("{} needs {name}, which not every Linux has", program.display());
    }
    let (major, minor) = found.glibc;
    if found.glibc > NEWEST {
        bail!(
            "{} needs the C library {major}.{minor}, and few systems are as new as that. `objdump -T` names the functions; they belong into \
             xtask/package/glibc.s",
            program.display()
        );
    }
    Ok(format!("glibc {major}.{minor} {}", found.libraries.join(" ")))
}

/// Rust uses two functions of the C library 2.39 where they exist, and an older library says at every start that it does not know this version. That
/// looks like a fault and is none. So the program asks for them in the newest version that it needs anyway: they are not there either, and nobody says
/// a word. Gives the number of versions that are named no more.
pub fn silence(program: &Path) -> Result<usize> {
    let place = || program.display().to_string();
    let mut bytes = std::fs::read(program).with_context(place)?;
    let count = hush(&mut bytes).with_context(|| format!("{} is no program for Linux", place()))?;
    if count > 0 {
        std::fs::write(program, bytes).with_context(place)?;
    }
    Ok(count)
}

fn hush(bytes: &mut [u8]) -> Option<usize> {
    let found = read(bytes)?;
    let mut count = 0;
    for weak in found
        .needs
        .iter()
        .filter(|need| need.is_weak && need.glibc > found.glibc)
    {
        let same = |need: &&Need| need.library == weak.library && !need.is_weak && need.glibc > (0, 0);
        if let Some(known) = found.needs.iter().filter(same).max_by_key(|need| need.glibc) {
            // The checksum of the name, and where the name stands
            for part in [0, 8] {
                bytes.copy_within(known.at + part..known.at + part + 4, weak.at + part);
            }
            count += 1;
        }
    }
    Some(count)
}

/// The headers, segments and needs of the "executable and linkable format", for 64 bits.
fn read(bytes: &[u8]) -> Option<Program> {
    const LOADED: usize = 1;
    const DYNAMIC: usize = 2;
    // Entries of the dynamic segment
    const LIBRARY: usize = 1;
    const NAMES: usize = 5;
    const VERSIONS: usize = 0x6fff_fffe;
    const WEAK: usize = 2;

    if bytes.get(..6)? != b"\x7fELF\x02\x01" {
        return None;
    }
    let (table, size, count) = (u64(bytes, 0x20)?, u16(bytes, 0x36)?, u16(bytes, 0x38)?);
    let segments = |kind: usize| {
        let all = (0..count).map(move |index| table + size * index);
        all.filter(move |segment| u32(bytes, *segment) == Some(kind))
    };
    let in_file = |address: usize| {
        segments(LOADED).find_map(|segment| {
            let inside = address.checked_sub(u64(bytes, segment + 0x10)?)?;
            (inside < u64(bytes, segment + 0x20)?).then_some(u64(bytes, segment + 8)? + inside)
        })
    };
    let dynamic = u64(bytes, segments(DYNAMIC).next()? + 8)?;
    let entries = |kind: usize| {
        let all = (0..)
            .map_while(move |index| Some((u64(bytes, dynamic + 16 * index)?, u64(bytes, dynamic + 16 * index + 8)?)));
        let all = all.take_while(|(kind, _)| *kind != 0);
        all.filter(move |entry| entry.0 == kind).map(|entry| entry.1)
    };
    let names = in_file(entries(NAMES).next()?)?;
    let text = |at: usize| {
        let name = bytes.get(names + at..)?.split(|byte| *byte == 0).next()?;
        Some(String::from_utf8_lossy(name).into_owned())
    };

    let mut libraries = entries(LIBRARY).map(text).collect::<Option<Vec<_>>>()?;
    libraries.sort();
    let mut needs = Vec::new();
    let mut count = 0;
    let mut library = entries(VERSIONS)
        .next()
        .map_or(Some(None), |at| in_file(at).map(Some))?;
    while let Some(at) = library {
        let mut version = at + u32(bytes, at + 8)?;
        for _ in 0..u16(bytes, at + 2)? {
            needs.push(Need {
                at: version,
                library: count,
                is_weak: u16(bytes, version + 4)? & WEAK != 0,
                glibc: number(&text(u32(bytes, version + 8)?)?).unwrap_or_default(),
            });
            version += u32(bytes, version + 12)?;
        }
        count += 1;
        let next = u32(bytes, at + 12)?;
        library = (next > 0).then_some(at + next);
    }
    let strong = needs.iter().filter(|need| !need.is_weak).map(|need| need.glibc);
    let glibc = strong.max().unwrap_or_default();
    Some(Program {
        libraries,
        needs,
        glibc,
    })
}

/// `GLIBC_2.3.4` is 2.3.
fn number(name: &str) -> Option<Version> {
    let mut parts = name.strip_prefix("GLIBC_")?.split('.').map(str::parse);
    Some((parts.next()?.ok()?, parts.next()?.ok()?))
}

fn u16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?).into())
}

fn u32(bytes: &[u8], at: usize) -> Option<usize> {
    u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?)
        .try_into()
        .ok()
}

fn u64(bytes: &[u8], at: usize) -> Option<usize> {
    u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?)
        .try_into()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest file with everything that is read here. In memory all of it lies 0x1000 further on.
    fn program(libraries: &[&str], versions: &[(&str, bool)]) -> Vec<u8> {
        const DYNAMIC: usize = 0x100;
        const NEEDS: usize = 0x200;
        const NAMES: usize = 0x300;
        let mut bytes = vec![0; 0x400];
        let mut names = vec![0];
        let mut name = |text: &str| {
            names.extend(text.bytes().chain([0]));
            (names.len() - text.len() - 1) as u32
        };
        let mut put = |at: usize, value: &[u8]| bytes[at..at + value.len()].copy_from_slice(value);
        let long = |value: usize| (value as u64).to_le_bytes();
        put(0, b"\x7fELF\x02\x01");
        put(0x20, &long(0x40));
        put(0x36, &[0x38, 0, 2]);
        put(0x40, &[1]);
        put(0x50, &long(0x1000));
        put(0x60, &long(0x400));
        put(0x78, &[2]);
        put(0x80, &long(DYNAMIC));
        let known = [(5, 0x1000 + NAMES), (0x6fff_fffe, 0x1000 + NEEDS)];
        let needed = libraries.iter().map(|library| (1, name(library) as usize));
        for (index, (kind, value)) in known.into_iter().chain(needed).enumerate() {
            put(DYNAMIC + 16 * index, &long(kind));
            put(DYNAMIC + 16 * index + 8, &long(value));
        }
        put(NEEDS, &[1, 0, versions.len() as u8]);
        put(NEEDS + 8, &[16]);
        for (index, (version, is_weak)) in versions.iter().enumerate() {
            let at = NEEDS + 16 * (index + 1);
            put(at, &[index as u8 + 1]);
            put(at + 4, &[u8::from(*is_weak) * 2]);
            put(at + 8, &name(version).to_le_bytes());
            put(at + 12, &[16]);
        }
        put(NAMES, &names);
        bytes
    }

    #[test]
    fn libraries_and_the_newest_version_are_found() {
        let versions = [
            ("GLIBC_2.3.4", false),
            ("GLIBC_2.34", false),
            ("GLIBC_2.39", true),
            ("GCC_3.0", false),
        ];
        let game = read(&program(&["libm.so.6", "libc.so.6"], &versions)).unwrap();
        assert_eq!(game.libraries, ["libc.so.6", "libm.so.6"]);
        assert_eq!(game.glibc, (2, 34), "what is weak may be missing");
    }

    #[test]
    fn an_older_system_is_not_told_of_what_it_lacks() {
        let versions = [
            ("GLIBC_2.18", true),
            ("GLIBC_2.39", true),
            ("GLIBC_2.34", false),
            ("GLIBC_2.41", true),
            ("GLIBC_2.3.4", false),
            ("GCC_3.0", false),
        ];
        let mut game = program(&["libc.so.6"], &versions);
        let before = read(&game).unwrap();
        assert_eq!(hush(&mut game), Some(2));
        let after = read(&game).unwrap();
        let all: Vec<_> = after.needs.iter().map(|need| need.glibc).collect();
        assert_eq!(all, [(2, 18), (2, 34), (2, 34), (2, 34), (2, 3), (0, 0)]);
        let sums: Vec<_> = after.needs.iter().map(|need| game[need.at]).collect();
        assert_eq!(sums, [1, 3, 3, 3, 5, 6], "the checksum belongs to the name");
        let is_same = |old: &Need, new: &Need| old.at == new.at && old.is_weak == new.is_weak;
        assert!(
            before
                .needs
                .iter()
                .zip(&after.needs)
                .all(|(old, new)| is_same(old, new))
        );
        assert_eq!(hush(&mut game), Some(0), "once is enough");
        let mut lonely = program(&["libc.so.6"], &[("GLIBC_2.39", true)]);
        assert_eq!(hush(&mut lonely), Some(0), "there is no other version to name");
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read(b"MZ"), None);
        assert_eq!(read(&[0; 200]), None);
        let whole = program(&["libc.so.6"], &[("GLIBC_2.34", false)]);
        assert_eq!(read(&whole[..0x208]), None, "cut off");
    }

    #[test]
    fn a_program_that_fails_the_check_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game");
        let check = |bytes: Vec<u8>| {
            std::fs::write(&file, bytes).unwrap();
            check(&file).map_err(|error| error.to_string())
        };
        assert_eq!(
            check(program(&["libc.so.6"], &[("GLIBC_2.35", false)])).unwrap(),
            "glibc 2.35 libc.so.6"
        );
        let error = check(program(&["libc.so.6"], &[("GLIBC_2.43", false)])).unwrap_err();
        assert!(error.contains("game needs the C library 2.43,"), "{error}");
        let error = check(program(&["libssl.so.3"], &[])).unwrap_err();
        assert!(error.contains("game needs libssl.so.3,"), "{error}");
    }

    /// Whether all of this fits the programs that Rust really makes.
    #[cfg(target_os = "linux")]
    #[test]
    fn this_test_can_read_itself() {
        let this = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let this = read(&this).unwrap();
        assert!(this.libraries.iter().any(|name| name == "libc.so.6"), "{this:?}");
        assert!(this.glibc > (2, 16), "{this:?}");
    }
}
