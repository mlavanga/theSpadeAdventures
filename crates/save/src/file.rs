//! What a database and a JSON file have in common when they break.

use std::fs;
use std::path::{Path, PathBuf};

/// What the system says about a file of which the disk has lost a part: EIO, and the wrong checksums of some file systems, EBADMSG and EUCLEAN.
#[cfg(not(windows))]
const WORN_OUT: [i32; 3] = [5, 74, 117];
/// ERROR_CRC, ERROR_SECTOR_NOT_FOUND, ERROR_READ_FAULT, ERROR_IO_DEVICE, ERROR_FILE_CORRUPT and ERROR_DISK_CORRUPT.
#[cfg(windows)]
const WORN_OUT: [i32; 6] = [23, 27, 30, 1117, 1392, 1393];

/// Whether the disk cannot give back what this file holds, however often somebody asks: it has just happened, and now it is tried once more.
/// A missing permission, or another program that holds the file for a moment, is something else.
pub fn is_unreadable(path: &Path) -> bool {
    let code = |error: std::io::Error| error.raw_os_error();
    fs::read(path)
        .err()
        .and_then(code)
        .is_some_and(|code| WORN_OUT.contains(&code))
}

/// A file that nobody can use makes room for a new one. It is kept beside it, in case somebody wants to look at it.
pub fn put_aside(path: &Path) {
    let aside = path.with_extension("damaged");
    let _ = fs::rename(path, &aside);
    // Here SQLite writes down what it has begun. Otherwise it would bring that to an end in the new file.
    let _ = fs::rename(journal(path), journal(&aside));
}

fn journal(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-journal");
    name.into()
}
