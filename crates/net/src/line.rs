//! Connects the desks with whatever carries their requests.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bevy::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use ts_core::{Progress, Settings};
use ts_save::{SAVE, SETTINGS, Slot};

use crate::carrier::Carrier;
use crate::desk::{Answer, Desk, Rule};

/// Hears the answer to one request, on any thread and between two frames as well: a hidden page draws no frames.
pub type Reply = Box<dyn FnOnce(Answer) + Send>;

type Shared<T> = Arc<Mutex<Desk<T>>>;

#[derive(Resource, Clone)]
pub struct Line {
    save: Shared<Progress>,
    settings: Shared<Settings>,
    carrier: Carrier,
}

impl Line {
    pub fn new(carrier: Carrier) -> Self {
        Self {
            save: Arc::new(Mutex::new(Desk::new(Slot::Save, SAVE, Rule::Ask))),
            settings: Arc::new(Mutex::new(Desk::new(Slot::Settings, SETTINGS, Rule::LastWins))),
            carrier,
        }
    }

    pub fn save(&self) -> MutexGuard<'_, Desk<Progress>> {
        open(&self.save)
    }

    pub fn settings(&self) -> MutexGuard<'_, Desk<Settings>> {
        open(&self.settings)
    }

    /// Sends whatever is due. Nobody may hold a desk meanwhile.
    pub fn send(&self) {
        self.send_from(&self.save);
        self.send_from(&self.settings);
    }

    /// The page or the program may end at any moment.
    pub fn hurry(&self) {
        self.save().hurry();
        self.settings().hurry();
        self.send();
    }

    /// The player comes back to the page.
    #[cfg(target_arch = "wasm32")]
    pub fn look_again(&self) {
        self.save().look_again();
        self.send();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_quiet(&self) -> bool {
        self.save().is_quiet() && self.settings().is_quiet()
    }

    fn send_from<T>(&self, desk: &Shared<T>)
    where
        T: Clone + PartialEq + Serialize + DeserializeOwned + Send + 'static,
    {
        let errand = open(desk).next();
        if let Some(errand) = errand {
            let (line, desk) = (self.clone(), desk.clone());
            let reply = move |answer| {
                open(&desk).answered(answer);
                line.send_from(&desk);
            };
            self.carrier.carry(errand, Box::new(reply));
        }
    }
}

fn open<T>(desk: &Shared<T>) -> MutexGuard<'_, Desk<T>> {
    desk.lock().unwrap_or_else(PoisonError::into_inner)
}
