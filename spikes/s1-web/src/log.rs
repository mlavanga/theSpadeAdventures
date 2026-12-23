//! Keeps what the engine says about the graphics device, so that `state()` can explain a missing effect in the engine's own
//! words. The messages still go to the console as usual.

use std::fmt::{self, Write as _};

use bevy::log::tracing::field::{Field, Visit};
use bevy::log::tracing::{Event, Level, Subscriber};
use bevy::log::tracing_subscriber::layer::{Context, Layer};
use bevy::log::{BoxedLayer, LogPlugin};
use bevy::prelude::*;

use crate::state::SHARED;

/// Enough for every start-up message; an error repeated on each frame must not fill the memory.
const MOST_MESSAGES: usize = 60;
const LONGEST_MESSAGE: usize = 1500;

pub fn plugin() -> LogPlugin {
    LogPlugin {
        custom_layer: |_: &mut App| -> Option<BoxedLayer> { Some(Box::new(Recorder)) },
        ..default()
    }
}

struct Recorder;

impl<S: Subscriber> Layer<S> for Recorder {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let (level, target) = (*event.metadata().level(), event.metadata().target());
        if !worth_keeping(level, target) {
            return;
        }
        let mut message = Message::default();
        event.record(&mut message);
        let line = line(level, message.target.as_deref().unwrap_or(target), message.text);
        SHARED.edit(|state| {
            if state.log.len() < MOST_MESSAGES && !state.log.contains(&line) {
                state.log.push(line);
            }
        });
    }
}

/// Every warning and error, and the renderer's remarks about the device (adapter, batching mode, missing features).
fn worth_keeping(level: Level, target: &str) -> bool {
    level <= Level::WARN || (level == Level::INFO && target.starts_with("bevy_render"))
}

fn line(level: Level, target: &str, mut message: String) -> String {
    if message.len() > LONGEST_MESSAGE {
        let end = (0..=LONGEST_MESSAGE).rev().find(|&end| message.is_char_boundary(end));
        message.truncate(end.unwrap_or(0));
        message.push('…');
    }
    format!("{level} {target}: {message}")
}

/// wgpu writes with the `log` crate. Its records arrive with the target `log` and the real one in a field.
#[derive(Default)]
struct Message {
    text: String,
    target: Option<String>,
}

impl Visit for Message {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "log.target" {
            self.target = Some(value.to_owned());
        } else {
            self.record_debug(field, &value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        // Writing to a string cannot fail.
        let _ = match field.name() {
            "message" => write!(self.text, "{value:?}"),
            name if name.starts_with("log.") => Ok(()),
            name => write!(self.text, " {name}={value:?}"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_errors_and_remarks_about_the_device_are_kept() {
        assert!(worth_keeping(Level::ERROR, "wgpu_hal"));
        assert!(worth_keeping(Level::WARN, "bevy_pbr::ssao"));
        assert!(worth_keeping(Level::INFO, "bevy_render::batching::gpu_preprocessing"));
        assert!(!worth_keeping(Level::INFO, "bevy_winit"));
        assert!(!worth_keeping(Level::DEBUG, "bevy_render::renderer"));
    }

    #[test]
    fn a_long_message_is_cut_between_characters() {
        let line = line(Level::ERROR, "x", "è".repeat(LONGEST_MESSAGE));
        assert!(line.starts_with("ERROR x: è") && line.ends_with('…'));
        assert!(line.len() <= LONGEST_MESSAGE + 20);
    }
}
