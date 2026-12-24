//! Looks into a finished program for Windows: which libraries has the computer to provide, and does a console window open?
//! It reads the file itself, so it works on every system and says the same everywhere.

use std::path::Path;

use anyhow::{Context, Result, bail};

/// Libraries that belong to every Windows 10 and 11. Whatever else a program asks for stops it on a computer that never had it.
const SYSTEM: [&str; 44] = [
    "advapi32",
    "avrt",
    "bcrypt",
    "bcryptprimitives",
    "cfgmgr32",
    "combase",
    "comctl32",
    "comdlg32",
    "crypt32",
    "d3d11",
    "d3d12",
    "d3dcompiler_47",
    "dcomp",
    "dwmapi",
    "dwrite",
    "dxgi",
    "gdi32",
    "hid",
    "imm32",
    "iphlpapi",
    "kernel32",
    "mmdevapi",
    "msvcrt",
    "ncrypt",
    "netapi32",
    "ntdll",
    "ole32",
    "oleaut32",
    "opengl32",
    "powrprof",
    "propsys",
    "psapi",
    "rpcrt4",
    "secur32",
    "setupapi",
    "shell32",
    "shlwapi",
    "ucrtbase",
    "uiautomationcore",
    "user32",
    "userenv",
    "uxtheme",
    "winmm",
    "ws2_32",
];

#[derive(Debug, PartialEq, Eq)]
struct Program {
    has_console: bool,
    /// In lower case, without `.dll`.
    libraries: Vec<String>,
}

/// Fails if a program needs more than Windows has, or opens a console window although it should not. Says what it needs.
pub fn check(program: &Path, may_have_console: bool) -> Result<String> {
    let bytes = std::fs::read(program).with_context(|| program.display().to_string())?;
    let found = read(&bytes).with_context(|| format!("{} is no program for Windows", program.display()))?;
    let foreign = foreign(&found);
    if !foreign.is_empty() {
        bail!(
            "{} needs {}, which not every Windows has",
            program.display(),
            foreign.join(", ")
        );
    }
    if found.has_console && !may_have_console {
        bail!("{} opens a console window", program.display());
    }
    Ok(found.libraries.join(" "))
}

fn foreign(program: &Program) -> Vec<&str> {
    let is_known = |name: &str| SYSTEM.contains(&name) || name.starts_with("api-ms-win-");
    let names = program.libraries.iter().map(String::as_str);
    names.filter(|name| !is_known(name)).collect()
}

/// The headers, sections and imports of the "portable executable" format.
fn read(bytes: &[u8]) -> Option<Program> {
    /// `IMAGE_SUBSYSTEM_WINDOWS_CUI`.
    const CONSOLE: usize = 3;
    let header = u32(bytes, 0x3c)?;
    if bytes.get(header..header + 4)? != b"PE\0\0" {
        return None;
    }
    let (sections, optional) = (u16(bytes, header + 6)?, header + 24);
    let table = optional + u16(bytes, header + 20)?;
    // 64-bit programs have longer addresses in front of the list of directories. The second directory lists the imports.
    let directories = optional + if u16(bytes, optional)? == 0x20b { 112 } else { 96 };
    let in_file = |address: usize| {
        (0..sections).map(|section| table + 40 * section).find_map(|section| {
            let start = u32(bytes, section + 12)?;
            let inside = address.checked_sub(start)?;
            (inside < u32(bytes, section + 16)?).then_some(u32(bytes, section + 20)? + inside)
        })
    };
    let mut libraries = Vec::new();
    let mut entry = in_file(u32(bytes, directories + 8)?)?;
    loop {
        let name = u32(bytes, entry + 12)?;
        if name == 0 {
            break;
        }
        let name = bytes.get(in_file(name)?..)?.split(|byte| *byte == 0).next()?;
        let name = String::from_utf8_lossy(name).to_lowercase();
        libraries.push(name.trim_end_matches(".dll").to_owned());
        entry += 20;
    }
    libraries.sort();
    // mingw imports some of them in several parts.
    libraries.dedup();
    Some(Program {
        has_console: u16(bytes, optional + 68)? == CONSOLE,
        libraries,
    })
}

fn u16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?).into())
}

fn u32(bytes: &[u8], at: usize) -> Option<usize> {
    u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?)
        .try_into()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest file with everything that is read here. Its only section begins at 0x200 in the file and at 0x1000 in memory.
    fn program(subsystem: u8, libraries: &[&str]) -> Vec<u8> {
        let mut bytes = vec![0; 0x400];
        let mut put = |at: usize, value: &[u8]| bytes[at..at + value.len()].copy_from_slice(value);
        put(0x3c, &[0x80]);
        put(0x80, b"PE\0\0");
        put(0x86, &[1]);
        put(0x94, &[0xf0]);
        put(0x98, &[0x0b, 0x02]);
        put(0x98 + 68, &[subsystem]);
        put(0x98 + 120, &0x1000_u32.to_le_bytes());
        let section = 0x98 + 0xf0;
        put(section + 12, &0x1000_u32.to_le_bytes());
        put(section + 16, &0x200_u32.to_le_bytes());
        put(section + 20, &0x200_u32.to_le_bytes());
        for (index, name) in libraries.iter().enumerate() {
            let place = 0x100 + 0x20 * index;
            put(0x200 + 20 * index + 12, &(0x1000 + place as u32).to_le_bytes());
            put(0x200 + place, name.as_bytes());
        }
        bytes
    }

    #[test]
    fn imports_and_the_console_are_found() {
        let game = read(&program(2, &["USER32.dll", "KERNEL32.dll"])).unwrap();
        assert_eq!(game.libraries, ["kernel32", "user32"]);
        assert!(!game.has_console && foreign(&game).is_empty());
        let server = read(&program(3, &["api-ms-win-crt-heap-l1-1-0.dll", "libgcc_s_seh-1.dll"])).unwrap();
        assert!(server.has_console);
        assert_eq!(foreign(&server), ["libgcc_s_seh-1"]);
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read(b"\x7fELF"), None);
        assert_eq!(read(&[0; 200]), None);
        let whole = program(2, &["KERNEL32.dll"]);
        assert_eq!(read(&whole[..0x208]), None, "cut off");
    }

    #[test]
    fn a_program_that_fails_the_check_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("game.exe");
        let check = |bytes: Vec<u8>, may_have_console| {
            std::fs::write(&file, bytes).unwrap();
            check(&file, may_have_console).map_err(|error| error.to_string())
        };
        assert_eq!(check(program(3, &["KERNEL32.dll"]), true).unwrap(), "kernel32");
        assert!(
            check(program(3, &["KERNEL32.dll"]), false)
                .unwrap_err()
                .ends_with("opens a console window")
        );
        let error = check(program(2, &["VCRUNTIME140.dll"]), false).unwrap_err();
        assert!(error.contains("game.exe needs vcruntime140,"), "{error}");
    }
}
