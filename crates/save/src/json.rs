//! One JSON file per slot and copy, for people who want to look at them or copy them by hand.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::file::{is_unreadable, put_aside, take_name};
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

    /// A new file, which takes the name of the old one.
    fn put(&self, path: &Path, document: &Document) -> io::Result<()> {
        let new = path.with_extension("new");
        fs::create_dir_all(&self.folder)?;
        let mut file = File::create(&new)?;
        file.write_all(document.to_text().as_bytes())?;
        // It has to be on the disk before.
        file.sync_all()?;
        drop(file);
        take_name(&new, path)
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
            Err(error) => Err(explain(&path, &error)),
        }
    }

    fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        if matches!(self.read(slot, copy), Err(StoreError::Damaged(_))) {
            return self.renew(slot, copy, document);
        }
        let path = self.path(slot, copy);
        self.put(&path, document).map_err(|error| explain(&path, &error))
    }

    fn renew(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        let path = self.path(slot, copy);
        put_aside(&path);
        self.put(&path, document).map_err(|error| explain(&path, &error))
    }
}

fn explain(path: &Path, error: &io::Error) -> StoreError {
    StoreError::Unavailable(format!("{}: {error}", path.display()))
}
