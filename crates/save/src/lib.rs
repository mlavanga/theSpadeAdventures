//! `ts_save` (pure, no engine dependency): the one saved game and the settings, as they are written down and as they are kept.
//!
//! - [`Document`]: a version, a checksum and the content as JSON text. The same text is a file, a row of the database and a message to the
//!   server.
//! - [`Schema`]: how content becomes a [`Progress`](ts_core::Progress) or [`Settings`](ts_core::Settings), also if an older game wrote it.
//! - [`Store`]: revisions, the backup copy and what happens to damaged data. Below it lies a [`Medium`]: a database or files.
//!
//! **What a saved game contains has changed:** change the type in `ts_core`, append the step from the old version to the new one to
//! `SAVE_STEPS` in `schema.rs`, and put a sample of the new version into `samples/`. `tests/versions.rs` shows what a step can do.
//! **One more thing to keep:** a value in [`Slot`]. **One more way to keep it:** a [`Medium`] with two functions, and a value in [`Backend`].

mod document;
mod schema;
mod slot;

#[cfg(not(target_arch = "wasm32"))]
mod file;
#[cfg(not(target_arch = "wasm32"))]
mod folder;
#[cfg(not(target_arch = "wasm32"))]
mod json;
#[cfg(not(target_arch = "wasm32"))]
mod memory;
#[cfg(not(target_arch = "wasm32"))]
mod sqlite;
#[cfg(not(target_arch = "wasm32"))]
mod store;

pub use document::{Damage, Document};
pub use schema::{SAVE, SETTINGS, Schema, Step, Unreadable};
pub use slot::{Reading, Slot, Trouble, Written};
#[cfg(not(target_arch = "wasm32"))]
pub use {
    folder::data_folder,
    store::{Backend, Copy, Medium, Store, StoreError},
};

/// More than any saved game needs. The server takes nothing longer.
pub const LONGEST: usize = 256 * 1024;
