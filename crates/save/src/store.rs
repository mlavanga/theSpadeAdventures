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
    /// Writes in place of something that nobody can use. That is put aside, and what is still good in the same file stays.
    fn renew(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        self.write(slot, copy, document)
    }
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
        // After a restoration the backup copy has it already. It keeps its number: whoever has to try again finds the same one.
        let is_restored = matches!(current.trouble, Some(Trouble::Restored(_)));
        if let Some(old) = current.document.as_ref().filter(|_| !is_restored) {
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
                // The disk may have come to itself meanwhile. Nothing is given up before it has been asked again.
                match self.medium.read(slot, Copy::Current) {
                    Ok(Some(document)) => return Ok(Reading::intact(document, None)),
                    Ok(None) | Err(StoreError::Damaged(_)) => {}
                    Err(error) => return Err(error),
                }
                // The lost document was one step further, and whoever has seen that one may go on.
                let document = Document {
                    revision: backup.revision + 1,
                    ..backup
                };
                // If nothing can be written, that is no reason to keep it back. The next change says what is wrong.
                let _ = self.medium.renew(slot, Copy::Current, &document);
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// A disk that does not find the current copy for a while.
    struct Moody {
        kept: Memory,
        failures: AtomicU32,
    }

    impl Medium for Moody {
        fn read(&self, slot: Slot, copy: Copy) -> Result<Option<Document>, StoreError> {
            let left = self.failures.load(Ordering::Relaxed);
            if copy == Copy::Current && left > 0 {
                self.failures.store(left - 1, Ordering::Relaxed);
                return Err(StoreError::Damaged("no answer".into()));
            }
            self.kept.read(slot, copy)
        }

        fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
            self.kept.write(slot, copy, document)
        }
    }

    #[test]
    fn a_disk_that_comes_to_itself_costs_nothing() {
        let content = |number: u32| Document::new(1, format!("[{number}]"));
        for failures in 0..=2 {
            let medium = Moody {
                kept: Memory::default(),
                failures: AtomicU32::new(0),
            };
            for (copy, revision) in [(Copy::Backup, 1), (Copy::Current, 2)] {
                let document = Document {
                    revision,
                    ..content(revision as u32)
                };
                medium.write(Slot::Save, copy, &document).expect("it can be written");
            }
            medium.failures.store(failures, Ordering::Relaxed);
            let store = Store {
                medium: Box::new(medium),
                folder: None,
                turn: Mutex::new(()),
            };
            let reading = store.read(Slot::Save).expect("there is something to read");
            let is_back = failures < 2;
            assert_eq!(reading.trouble.is_none(), is_back, "{failures} failures: {reading:?}");
            let expected = content(if is_back { 2 } else { 1 }).content;
            assert_eq!(
                reading.document.map(|document| document.content),
                Some(expected),
                "{failures} failures"
            );
        }
    }
}
