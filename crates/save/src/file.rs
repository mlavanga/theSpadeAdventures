//! What a database and a JSON file have in common: how they break, and how a new one takes the place of an old one.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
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
    let code = |error: io::Error| error.raw_os_error();
    fs::read(path)
        .err()
        .and_then(code)
        .is_some_and(|code| WORN_OUT.contains(&code))
}

/// Nothing is there, or nothing but the name. That is what remains if the disk has no room for the content.
pub fn is_empty(path: &Path) -> bool {
    match File::open(path) {
        Ok(mut file) => file.read(&mut [0]).is_ok_and(|length| length == 0),
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
}

/// A file that nobody can use is about to give way to a new one. It is kept beside it, in case somebody wants to look at it.
pub fn put_aside(path: &Path) {
    if is_empty(path) {
        return;
    }
    let aside = path.with_extension("damaged");
    let _ = fs::remove_file(&aside);
    // The old name stays until the new file takes it. Where a file can have only one name, as on Android, it is missing for a moment.
    if fs::hard_link(path, &aside).is_err() {
        let _ = fs::rename(path, &aside);
    }
    // Here SQLite writes down what it has begun. Otherwise it would bring that to an end in the new file.
    let _ = fs::rename(journal(path), journal(&aside));
}

/// In one step: whoever looks finds the old file or the new one.
pub fn take_name(new: &Path, path: &Path) -> io::Result<()> {
    fs::rename(new, path)?;
    // The name has to be on the disk, too. Windows does it by itself and does not open folders.
    if let Some(Ok(folder)) = path.parent().map(File::open) {
        let _ = folder.sync_all();
    }
    Ok(())
}

fn journal(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-journal");
    name.into()
}
