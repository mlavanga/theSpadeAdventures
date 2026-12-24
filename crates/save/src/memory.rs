//! Keeps documents only as long as the program runs.

use std::sync::{Mutex, PoisonError};

use crate::store::{Copy, Medium, StoreError};
use crate::{Document, Slot};

#[derive(Default)]
pub struct Memory(Mutex<Vec<(Slot, Copy, Document)>>);

impl Medium for Memory {
    fn read(&self, slot: Slot, copy: Copy) -> Result<Option<Document>, StoreError> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = kept.iter().find(|entry| (entry.0, entry.1) == (slot, copy));
        Ok(entry.map(|entry| entry.2.clone()))
    }

    fn write(&self, slot: Slot, copy: Copy, document: &Document) -> Result<(), StoreError> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|entry| (entry.0, entry.1) != (slot, copy));
        kept.push((slot, copy, document.clone()));
        Ok(())
    }
}
