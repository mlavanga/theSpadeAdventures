//! One JSON file per slot and copy, for people who want to look at them or copy them by hand.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use crate::file::{is_unreadable, put_aside};
use crate::store::{Copy, Medium, StoreError};
use crate::{Damage, Document, Slot};

pub struct JsonFiles {
    folder: PathBuf,
}

impl JsonFiles {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, slot: Slot, copy: Copy) -> PathBuf {
        let kind = match copy {
            Copy::Current => "",
            Copy::Backup => ".backup",
        };
        self.folder.join(format!("{}{kind}.json", slot.name()))
    }
}

impl Medium for JsonFiles {
    fn read(&self, slot: Slot, copy: Copy) -> Result<Option<Document>, StoreError> {
        let path = self.path(slot, copy);
        let damaged = |cause: String| StoreError::Damaged(format!("{}: {cause}", path.display()));
        match fs::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes).map_err(|error| damaged(error.to_string()))?;
                let document = Document::from_text(&text).map_err(|error: Damage| damaged(error.to_string()))?;
                Ok(Some(document))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) if is_unreadable(&path) => Err(damaged(error.to_string())),
            Err(error) => Err(StoreError::Unavailable(format!("{}: {error}", path.display()))),
        }
    }

    fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        let path = self.path(slot, copy);
        let new = path.with_extension("new");
        let write = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            let mut file = File::create(&new)?;
            file.write_all(document.to_text().as_bytes())?;
            // The new file has to be on the disk before it gets the name of the old one.
            file.sync_all()?;
            drop(file);
            if matches!(self.read(slot, copy), Err(StoreError::Damaged(_))) {
                put_aside(&path);
            }
            fs::rename(&new, &path)?;
            // So does the name. Windows does it by itself and does not open folders.
            if let Ok(folder) = File::open(&self.folder) {
                let _ = folder.sync_all();
            }
            Ok(())
        };
        write().map_err(|error| StoreError::Unavailable(format!("{}: {error}", path.display())))
    }
}
