//! The native side of the spike: the same switches as arguments and the same state as a file (plan section 6.8).
//!
//! `spike-s1-web [--fx <list>] [--size <W>x<H>] [--exit-after <seconds>] [--state <file.json>] [--shot <file.png>]`

use std::path::PathBuf;
use std::process;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::WindowResolution;

use crate::effects::Effects;
use crate::state::SHARED;

const USAGE: &str =
    "spike-s1-web [--fx <effects>] [--size <W>x<H>] [--exit-after <seconds>] [--state <file.json>] [--shot <file.png>]";
/// Temporal effects need some frames to settle before a picture is taken.
const FEWEST_FRAMES: u32 = 90;
/// A run that cannot finish ends with an error instead of keeping a script waiting.
const PATIENCE: f32 = 60.0;

#[derive(Clone, Debug, PartialEq, Resource)]
pub struct Options {
    pub effects: Effects,
    size: (u32, u32),
    exit_after: Option<f32>,
    state: Option<PathBuf>,
    shot: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            effects: Effects::default(),
            size: (1280, 720),
            exit_after: None,
            state: None,
            shot: None,
        }
    }
}

impl Options {
    fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(name) = arguments.next() {
            let value = arguments.next().ok_or_else(|| format!("{name} needs a value"))?;
            match name.as_str() {
                "--fx" => {
                    options.effects = value
                        .parse()
                        .map_err(|error: crate::effects::EffectsError| error.to_string())?;
                }
                "--size" => {
                    options.size = parse_size(&value).ok_or_else(|| format!("{value} is not a size like 1280x720"))?
                }
                "--exit-after" => {
                    let seconds = value.parse().ok().filter(|seconds: &f32| *seconds >= 0.0);
                    options.exit_after = Some(seconds.ok_or_else(|| format!("{value} is not a number of seconds"))?);
                }
                "--state" => options.state = Some(value.into()),
                "--shot" => options.shot = Some(value.into()),
                _ => return Err(format!("unknown argument {name}")),
            }
        }
        Ok(options)
    }
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let side = |text: &str| text.parse().ok().filter(|side| (1..=8192).contains(side));
    Some((side(width)?, side(height)?))
}

pub fn options() -> Options {
    Options::parse(std::env::args().skip(1)).unwrap_or_else(|error| {
        eprintln!("{error}\n{USAGE}");
        process::exit(2)
    })
}

pub fn window(options: &Options) -> Window {
    Window {
        title: "Spike S1".into(),
        // Exact pixels, whatever the desktop scale is, so that runs can be compared.
        resolution: WindowResolution::new(options.size.0, options.size.1).with_scale_factor_override(1.0),
        resizable: false,
        ..default()
    }
}

pub fn prepare(app: &mut App) {
    SHARED.edit(|state| state.bundle = "native");
    app.add_systems(Update, finish);
}

/// The browser's page waits for these two. Here `finish` looks at the shared state instead.
pub fn announce_ready() {}

pub fn announce_failure(_message: &str) {}

fn finish(
    mut commands: Commands,
    options: Res<Options>,
    time: Res<Time<Real>>,
    mut asked: Local<bool>,
    pictures: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(limit) = options.exit_after else {
        return;
    };
    let failed = SHARED.edit(|state| state.error.is_some()) || time.elapsed_secs() > limit + PATIENCE;
    if !failed {
        if !SHARED.is_ready() || SHARED.frames() < FEWEST_FRAMES || time.elapsed_secs() < limit {
            return;
        }
        if !*asked {
            *asked = true;
            if let Some(path) = &options.shot {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                return;
            }
        }
        // The engine removes the request once the picture is on the disk.
        if !pictures.is_empty() {
            return;
        }
    }
    let written = options.state.as_ref().is_none_or(|path| match write_state(path) {
        Ok(()) => true,
        Err(error) => {
            error!("cannot write {}: {error}", path.display());
            false
        }
    });
    exit.write(if failed || !written {
        AppExit::error()
    } else {
        AppExit::Success
    });
}

fn write_state(path: &PathBuf) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&SHARED.snapshot())?;
    std::fs::write(path, text + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options, String> {
        Options::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_program_takes_the_same_list_as_the_address() {
        let options = parse("--fx shadows:4,taa --size 1920x1080 --exit-after 3 --state a.json --shot b.png").unwrap();
        assert_eq!(options.effects, "shadows:4,taa".parse().unwrap());
        assert_eq!(options.size, (1920, 1080));
        assert_eq!(options.exit_after, Some(3.0));
        assert_eq!(options.state, Some("a.json".into()));
        assert_eq!(options.shot, Some("b.png".into()));
        assert_eq!(parse("").unwrap(), Options::default());
    }

    #[test]
    fn a_wrong_argument_is_refused() {
        for line in [
            "--fx",
            "--fx sparkles",
            "--size 1280",
            "--size 0x720",
            "--exit-after soon",
            "--exit-after -1",
            "--fast yes",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
