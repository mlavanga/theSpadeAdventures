//! An SQLite database with one table per slot and one row per table. The backup copy is a database of its own, so that a damaged file never
//! takes both.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, Error, ErrorCode, OptionalExtension, params};

use crate::store::{Copy, Medium, StoreError};
use crate::{Document, Slot};

/// Opened for every access. That happens rarely, and a database that somebody replaces meanwhile does no harm.
pub struct Database {
    folder: PathBuf,
}

impl Database {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, copy: Copy) -> PathBuf {
        self.folder.join(match copy {
            Copy::Current => "thespade.db",
            Copy::Backup => "thespade.backup.db",
        })
    }
}

impl Medium for Database {
    fn read(&self, slot: Slot, copy: Copy) -> Result<Option<Document>, StoreError> {
        let path = self.path(copy);
        if !path.exists() {
            return Ok(None);
        }
        let row = open(&path).and_then(|connection| {
            let question = format!(
                "SELECT revision, schema_version, updated_at, payload, checksum FROM {}_slot WHERE id = 1",
                slot.name()
            );
            let row = connection.query_row(&question, [], |row| {
                Ok(Document {
                    revision: row.get::<_, i64>(0)?.unsigned_abs(),
                    version: row.get(1)?,
                    saved_at: row.get::<_, i64>(2)?.unsigned_abs(),
                    content: row.get(3)?,
                    checksum: row.get(4)?,
                })
            });
            row.optional()
        });
        let document = row.map_err(|error| explain(&path, &error))?;
        let checked = document.map(Document::check).transpose();
        checked.map_err(|error| StoreError::Damaged(format!("{}: {error}", path.display())))
    }

    fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        let path = self.path(copy);
        std::fs::create_dir_all(&self.folder)
            .map_err(|error| StoreError::Unavailable(format!("{}: {error}", self.folder.display())))?;
        let write = || {
            let order = format!(
                "INSERT OR REPLACE INTO {}_slot (id, revision, schema_version, updated_at, payload, checksum) \
                 VALUES (1, ?, ?, ?, ?, ?)",
                slot.name()
            );
            open(&path)?.execute(
                &order,
                params![
                    whole(document.revision),
                    document.version,
                    whole(document.saved_at),
                    document.content,
                    document.checksum
                ],
            )
        };
        let mut result = write();
        if result.as_ref().is_err_and(is_damage) {
            // Nothing can be written into a damaged database. It is kept beside the new one, in case somebody wants to look at it.
            let _ = std::fs::rename(&path, path.with_extension("damaged"));
            result = write();
        }
        result.map(|_| ()).map_err(|error| explain(&path, &error))
    }
}

/// Every write is a transaction of its own, and SQLite waits until it is on the disk.
fn open(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    for slot in Slot::ALL {
        connection.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {}_slot (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                revision INTEGER NOT NULL,
                schema_version INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                payload TEXT NOT NULL,
                checksum TEXT NOT NULL
            )",
            slot.name()
        ))?;
    }
    Ok(connection)
}

/// SQLite counts with a sign.
fn whole(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn is_damage(error: &Error) -> bool {
    match error {
        Error::SqliteFailure(failure, _) => {
            matches!(failure.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        }
        // A row that this crate has not written.
        Error::InvalidColumnType(..) | Error::IntegralValueOutOfRange(..) | Error::FromSqlConversionFailure(..) => true,
        _ => false,
    }
}

fn explain(path: &Path, error: &Error) -> StoreError {
    let text = format!("{}: {error}", path.display());
    if is_damage(error) {
        StoreError::Damaged(text)
    } else {
        StoreError::Unavailable(text)
    }
}
