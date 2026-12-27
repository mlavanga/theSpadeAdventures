//! The rules for keeping things, the same for every medium: each slot holds one document and one backup copy, a revision says who has seen
//! what, and damaged data is replaced by the backup copy and reported.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::json::JsonFiles;
use crate::memory::Memory;
use crate::sqlite::Database;
use crate::{Document, Reading, Slot, Trouble, Written};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copy {
    Current,
    /// What was there before the last change. It lies in a file of its own.
    Backup,
}

/// Where documents are written down. Each write happens completely or not at all, also if the computer loses its power meanwhile.
pub trait Medium: Send + Sync {
    /// `None` if nothing has been written there yet.
    fn read(&self, slot: Slot, copy: Copy) -> Result<Option<Document>, StoreError>;
    fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Sqlite,
    Json,
}

#[derive(Debug, Error)]
pub enum StoreError {
    /// Something is there, but it cannot be used.
    #[error("damaged data: {0}")]
    Damaged(String),
    /// The medium does not work: no permission, no space, no such drive.
    #[error("{0}")]
    Unavailable(String),
}

pub struct Store {
    medium: Box<dyn Medium>,
    /// `None` if it keeps nothing on a disk.
    folder: Option<PathBuf>,
    turn: Mutex<()>,
}

impl Store {
    /// The folder is created with the first write.
    pub fn new(backend: Backend, folder: &Path) -> Self {
        let folder = folder.to_owned();
        let medium: Box<dyn Medium> = match backend {
            Backend::Sqlite => Box::new(Database::new(folder.clone())),
            Backend::Json => Box::new(JsonFiles::new(folder.clone())),
        };
        Self {
            medium,
            folder: Some(folder),
            turn: Mutex::new(()),
        }
    }

    /// Forgets everything when the program ends. For a game that nobody plays, such as the one that takes pictures of itself.
    pub fn in_memory() -> Self {
        Self {
            medium: Box::new(Memory::default()),
            folder: None,
            turn: Mutex::new(()),
        }
    }

    pub fn read(&self, slot: Slot) -> Result<Reading, StoreError> {
        let _turn = self.turn();
        self.current(slot)
    }

    /// Replaces what is in the slot. With `based_on` this only happens if that is still the revision of the slot.
    pub fn replace(&self, slot: Slot, based_on: Option<u64>, document: &Document) -> Result<Written, StoreError> {
        let _turn = self.turn();
        let current = self.current(slot)?;
        // The answer to an earlier attempt may have been lost on the way. A second copy would only push out the backup.
        if let Some(same) = current
            .document
            .as_ref()
            .filter(|old| old.checksum == document.checksum)
        {
            let revision = same.revision;
            return Ok(Written::Stored { revision });
        }
        if based_on.is_some_and(|seen| seen != current.revision) {
            return Ok(Written::Stale(current));
        }
        if let Some(old) = &current.document {
            self.medium.write(slot, Copy::Backup, old)?;
        }
        let revision = current.revision + 1;
        let document = Document {
            revision,
            saved_at: now(),
            ..document.clone()
        };
        self.medium.write(slot, Copy::Current, &document)?;
        Ok(Written::Stored { revision })
    }

    /// Empties the slot. The backup copy keeps what was in it.
    pub fn clear(&self, slot: Slot, based_on: Option<u64>) -> Result<Written, StoreError> {
        self.replace(slot, based_on, &Document::emptied())
    }

    /// One after the other: the threads of this program, and the programs that use the same folder, such as a second server. On a drive that
    /// knows no locks the programs have to do without.
    fn turn(&self) -> (MutexGuard<'_, ()>, Option<File>) {
        let thread = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let file = self.folder.as_ref().and_then(|folder| {
            let _ = std::fs::create_dir_all(folder);
            let file = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(folder.join("thespade.lock"));
            file.ok().filter(|file| file.lock().is_ok())
        });
        (thread, file)
    }

    fn current(&self, slot: Slot) -> Result<Reading, StoreError> {
        let cause = match self.medium.read(slot, Copy::Current) {
            Ok(Some(document)) => return Ok(Reading::intact(document, None)),
            Ok(None) => None,
            Err(StoreError::Damaged(cause)) => Some(cause),
            Err(error) => return Err(error),
        };
        match self.medium.read(slot, Copy::Backup) {
            Ok(Some(backup)) => {
                // The lost document was one step further, and whoever has seen that one may go on.
                let document = Document {
                    revision: backup.revision + 1,
                    ..backup
                };
                // If nothing can be written, that is no reason to keep it back. The next change says what is wrong.
                let _ = self.medium.write(slot, Copy::Current, &document);
                let cause = cause.unwrap_or_else(|| "the current copy is missing".into());
                Ok(Reading::intact(document, Some(Trouble::Restored(cause))))
            }
            Ok(None) => Ok(lost(cause)),
            // There was a game, also if nothing is left of the current copy.
            Err(StoreError::Damaged(backup)) => Ok(lost(cause.or(Some(backup)))),
            Err(error) => Err(error),
        }
    }
}

fn lost(cause: Option<String>) -> Reading {
    Reading {
        document: None,
        revision: 0,
        trouble: cause.map(Trouble::Lost),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}
