//! Writes every wave and some minutes of the game to files, to listen to them or to look at them:
//! `cargo run -p ts_audio --example listen -- [folder]`. It needs neither a sound device nor the engine.

#![expect(
    dead_code,
    reason = "it takes the files of the crate as they are, without the engine"
)]

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;

#[path = "../src/director.rs"]
mod director;
#[path = "../src/forest.rs"]
mod forest;
#[path = "../src/layers.rs"]
mod layers;
#[path = "../src/library.rs"]
mod library;
#[path = "../src/mixer.rs"]
mod mixer;
#[path = "../src/music.rs"]
mod music;
#[path = "../src/reverb.rs"]
mod reverb;
#[path = "../src/synth.rs"]
mod synth;
#[path = "../src/voices.rs"]
mod voices;

use director::{Director, Moment};
use library::Library;
use mixer::{CHUNK, Mixer, RATE};
use voices::Ear;

fn main() {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/B/sound".into());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder.join("waves")).expect("a folder for the waves");
    let library = Library::read().unwrap_or_else(|error| panic!("assets/data/audio.ron: {error}"));
    let mut director = Director::new(library);
    let mut mixer = Mixer::new(&director.library().mix);
    let names: Vec<String> = director
        .library()
        .sounds
        .iter()
        .flat_map(|(name, recipe)| (1..=recipe.takes).map(move |take| format!("{name}-{take}")))
        .collect();
    let mut samples = 0;
    let mut costs = Vec::new();
    let start = Instant::now();
    for name in &names {
        let begin = Instant::now();
        let wave = director.make().expect("one wave for every name");
        costs.push((begin.elapsed().as_secs_f64() * 1e3, name));
        samples += wave.samples.len();
        write(
            &folder.join("waves").join(format!("{name}.wav")),
            wave.rate,
            1,
            &wave.samples,
        );
        mixer.keep(Arc::new(wave));
    }
    println!(
        "{} waves, {:.1} MB, made and written in {:.2} s, made in {:.2} s",
        names.len(),
        samples as f64 * 4.0 / 1e6,
        start.elapsed().as_secs_f64(),
        costs.iter().map(|cost| cost.0 / 1e3).sum::<f64>(),
    );
    costs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let slowest: Vec<String> = costs
        .iter()
        .take(24)
        .map(|(cost, name)| format!("{name} {cost:.0}"))
        .collect();
    println!("milliseconds: {}", slowest.join(", "));
    mixer.volume(1.0);
    for (name, seconds) in [
        ("title", 40),
        ("roam", 90),
        ("fight", 40),
        ("victory", 30),
        ("fallen", 20),
    ] {
        let sides = perform(&mut director, &mut mixer, name, seconds);
        write(&folder.join(format!("{name}.wav")), RATE, 2, &sides);
    }
}

/// Somebody walks through the forest, and in a fight enemies come from all sides.
fn perform(director: &mut Director, mixer: &mut Mixer, mood: &str, seconds: u32) -> Vec<f32> {
    let mut heard = Vec::new();
    let home = |name: &str| match name {
        "luogo-fangaia" => Some((Vec3::new(30.0, 0.0, 10.0), 12.0)),
        "luogo-tana" => Some((Vec3::new(-50.0, 0.0, 10.0), 12.0)),
        _ => None,
    };
    let is_playing = matches!(mood, "roam" | "fight");
    for chunk in 0..seconds as usize * RATE as usize / CHUNK {
        // The game asks about every sixtieth of a second.
        if chunk % 11 == 0 {
            let now = mixer.now();
            let turn = (chunk as f32 * CHUNK as f32 / RATE as f32 * 0.25).sin_cos();
            let ear = Ear {
                at: Vec3::Y * 2.0,
                right: Vec3::new(turn.1, 0.0, turn.0),
                ahead: Vec3::new(turn.0, 0.0, -turn.1),
            };
            let hero = ear.at + ear.ahead * 6.0 - Vec3::Y;
            for (event, sound) in [("victory", "Victory"), ("fallen", "Fallen")] {
                if mood == event && chunk == 0 {
                    let sound = director.find(sound).unwrap_or_else(|| panic!("no sound {sound}"));
                    director.play(now, &ear, sound, None, mixer);
                }
            }
            let mut play = |name: &str, every: usize, at: Vec3| {
                if is_playing && (chunk / 11) % every == every / 2 {
                    let sound = director.find(name).unwrap_or_else(|| panic!("no sound {name}"));
                    director.play(now, &ear, sound, Some(at), mixer);
                }
            };
            play("Step", 21, hero);
            if mood == "roam" {
                play("VineGrab", 700, hero);
                play("Whoosh", 750, hero);
                play("VineRelease", 820, hero);
                play("Land", 860, hero);
            } else {
                play("Blade", 45, hero);
                play("Hit", 45, hero + ear.ahead * 2.0);
                play("TrollRoar", 420, ear.at + Vec3::X * 18.0);
                play("SpiderHiss", 260, ear.at - Vec3::X * 12.0);
                play("DroneSaw", 330, ear.at + Vec3::Z * 15.0);
                play("Shockwave", 900, hero);
                play("HeroHurt", 400, hero);
                play("EnemyDown", 610, hero + ear.right * 3.0);
            }
            let moment = Moment {
                ear,
                mood: Some(mood),
                is_paused: false,
                is_fight: mood == "fight",
                // In the second half of the walk the hero swings from vine to vine.
                speed: if mood == "roam" && chunk * CHUNK > 45 * RATE as usize {
                    14.0 * (now as f32 * 1.5).sin().abs()
                } else {
                    4.0
                },
                home: &home,
            };
            director.go_on(now, &moment, mixer);
        }
        let mut out = [[0.0; 2]; CHUNK];
        mixer.fill(&mut out);
        heard.extend(out.iter().flatten());
    }
    heard
}

/// A WAV file with 16 bits.
fn write(path: &Path, rate: u32, channels: u16, samples: &[f32]) {
    let size = samples.len() as u32 * 2;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(channels.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(channels) * 2).to_le_bytes());
    bytes.extend((channels * 2).to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for sample in samples {
        bytes.extend(((sample.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}
