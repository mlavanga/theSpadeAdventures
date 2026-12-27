//! Build script of the game and of the server: on Windows both carry their icon inside. Folders show it, and the window of the game takes it
//! from there. For every other system it does nothing.
//!
//! `tools/icons.py` draws the icon. It needs no further tool: Microsoft's linker reads the file that is written here, and beside that of mingw
//! lies `windres`, which translates it.

use std::path::{Path, PathBuf};
use std::process::Command;

const ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../xtask/package/icon.ico");

fn main() {
    println!("cargo::rerun-if-changed={ICON}");
    let target = |part: &str| std::env::var(format!("CARGO_CFG_TARGET_{part}")).unwrap_or_default();
    if target("OS") != "windows" {
        return;
    }
    let folder = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo names a folder"));
    let list = folder.join("icon.res");
    let icon = std::fs::read(ICON).expect("the icon is part of the project");
    std::fs::write(&list, resources(&icon)).expect("the folder of a build script can be written");
    let linked = if target("ENV") == "gnu" {
        translated(&list)
    } else {
        list
    };
    println!("cargo::rustc-link-arg-bins={}", linked.display());
}

/// The list as the linker of mingw reads it.
fn translated(list: &Path) -> PathBuf {
    let object = list.with_extension("o");
    // Under its longer name wherever mingw builds for another system than its own.
    let translate = |windres: &str| {
        let mut command = Command::new(windres);
        command.args(["--input-format=res", "--output-format=coff"]);
        command
            .arg(list)
            .arg(&object)
            .status()
            .is_ok_and(|status| status.success())
    };
    assert!(
        ["x86_64-w64-mingw32-windres", "windres"].into_iter().any(translate),
        "`windres` of mingw is missing or fails: it belongs to the linker (binutils)"
    );
    object
}

/// What `rc.exe` would make of the line `1 ICON "icon.ico"`: every picture of the file as a resource of its own, and the list of them, under which
/// Windows finds the icon.
fn resources(icon: &[u8]) -> Vec<u8> {
    const PICTURE: u16 = 3;
    const LIST: u16 = 14;
    let number = |at: usize| u32::from_le_bytes(icon[at..at + 4].try_into().expect("four bytes")) as usize;
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    // An empty resource in front says that this is a file of today's Windows.
    let mut file = resource(0, 0, &[]);
    let mut list = icon[..6].to_vec();
    for name in 1..=count {
        let entry = 6 + 16 * (usize::from(name) - 1);
        let (size, begin) = (number(entry + 8), number(entry + 12));
        file.extend(resource(PICTURE, name, &icon[begin..begin + size]));
        // The same description, with the name of the resource instead of the place in the file.
        list.extend(&icon[entry..entry + 12]);
        list.extend(name.to_le_bytes());
    }
    file.extend(resource(LIST, 1, &list));
    file
}

/// One resource with its head. A number as type or name stands behind 0xFFFF.
fn resource(kind: u16, name: u16, content: &[u8]) -> Vec<u8> {
    const HEAD: u32 = 32;
    let size = u32::try_from(content.len()).expect("an icon is small");
    let mut bytes = [size, HEAD].map(u32::to_le_bytes).concat();
    bytes.extend([0xffff, kind, 0xffff, name].map(u16::to_le_bytes).concat());
    // Versions, flags and language: none of them counts for an icon.
    bytes.resize(HEAD as usize, 0);
    bytes.extend(content);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}
