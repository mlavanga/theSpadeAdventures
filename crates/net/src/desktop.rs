//! The desktop program: a thread of its own works with the data folder, because a disk can be slow.

use std::sync::mpsc::{SendError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use ts_save::{Store, StoreError};

use crate::desk::{Answer, Errand};
use crate::line::{Line, Reply};

/// A program that ends waits at most so long for its disk.
const LONGEST_FAREWELL: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct Carrier(Sender<(Errand, Reply)>);

impl Carrier {
    /// Without a store every request fails, and the game tells that it cannot save.
    pub fn new(store: Option<Store>) -> Self {
        let (sender, requests) = channel::<(Errand, Reply)>();
        let work = move || {
            for (errand, reply) in requests {
                reply(match &store {
                    Some(store) => answer(store, &errand).unwrap_or_else(|cause| Answer::Nothing(cause.to_string())),
                    None => Answer::Nothing("this system names no folder for the data of programs".into()),
                });
            }
        };
        if let Err(cause) = thread::Builder::new().name("save".into()).spawn(work) {
            error!("nothing can be saved: {cause}");
        }
        Self(sender)
    }

    pub fn carry(&self, errand: Errand, reply: Reply) {
        if let Err(SendError((_, reply))) = self.0.send((errand, reply)) {
            reply(Answer::Nothing("nobody is there to save".into()));
        }
    }
}

fn answer(store: &Store, errand: &Errand) -> Result<Answer, StoreError> {
    Ok(match errand {
        Errand::Read(slot) => Answer::Read(store.read(*slot)?),
        Errand::Write {
            slot,
            based_on,
            document,
        } => Answer::Written(store.replace(*slot, *based_on, document)?),
    })
}

/// Stores the last state when it is dropped. Not every end is announced: after Cmd+Q on a Mac the engine only clears the world, without
/// [`AppExit`] and without another frame.
#[derive(Resource)]
pub struct Farewell(pub Line);

impl Drop for Farewell {
    fn drop(&mut self) {
        self.0.hurry();
        let start = Instant::now();
        while !self.0.is_quiet() && start.elapsed() < LONGEST_FAREWELL {
            thread::sleep(Duration::from_millis(2));
        }
    }
}

/// An end that is announced: everything is stored before the engine takes anything apart.
pub fn finish(mut commands: Commands, mut exits: MessageReader<AppExit>) {
    if exits.read().last().is_some() {
        commands.remove_resource::<Farewell>();
    }
}
