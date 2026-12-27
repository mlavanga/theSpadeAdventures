//! Writes every wave and some minutes of the game to files, to listen to them or to look at them:
//! `cargo run -p ts_audio --example listen -- [folder] [seconds]`. It needs neither a sound device nor the engine.
//!
//! - `waves/`: every variant of every sound.
//! - `minute.wav`: one minute of play, from the village over some vines to the mud pit, and a fight. The same with only one group of
//!   sounds says what covers what: `minute-effects.wav`, `minute-forest.wav`, `minute-music.wav`.
//! - `village.wav`: everybody in the village says three pages, and then what the story brings: flask, quests and bell.
//! - `places/`: the forest alone, in every part of it, high up in the trees and near an enemy.
//! - One file for every mood of the music, and with a number of seconds `forest.wav`: the forest alone for as long as that.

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
use library::{Library, Touch, Wave};
use mixer::{CHUNK, Mixer, RATE};
use voices::Ear;

/// The game asks about every sixtieth of a second.
const FRAME: usize = 11;

fn main() {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/B/sound".into());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder.join("waves")).expect("a folder for the waves");
    // From the file and not from what was compiled, so that a change in the data is heard at once.
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/audio.ron");
    let text = std::fs::read_to_string(data).expect("the data of all sounds");
    let library: Library = ron::from_str(&text).unwrap_or_else(|error| panic!("{data}: {error}"));
    let mut director = Director::new(library.clone());
    let mut mixer = Mixer::new(&library.mix);
    // In the order in which they are made.
    let mut sounds: Vec<_> = library.sounds.iter().collect();
    sounds.sort_by_key(|(_, recipe)| recipe.late);
    let names: Vec<String> = sounds
        .iter()
        .flat_map(|(name, recipe)| (1..=recipe.takes).map(move |take| format!("{name}-{take}")))
        .collect();
    let mut samples = 0;
    let mut costs = Vec::new();
    let start = Instant::now();
    for name in &names {
        let begin = Instant::now();
        let wave = make(&mut director).expect("one wave for every name");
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
    for (name, group) in [
        ("", None),
        ("-effects", Some(0)),
        ("-forest", Some(1)),
        ("-music", Some(2)),
    ] {
        let mut library = library.clone();
        let mix = &mut library.mix;
        for (index, level) in [&mut mix.effects, &mut mix.forest, &mut mix.music]
            .into_iter()
            .enumerate()
        {
            if group.is_some_and(|group| group != index) {
                *level = -60.0;
            }
        }
        let (mut director, mut mixer) = again(library);
        let minute = play(&mut director, &mut mixer);
        write(&folder.join(format!("minute{name}.wav")), RATE, 2, &minute);
    }
    let (mut villagers, mut stage) = again(library.clone());
    let sides = village(&mut villagers, &mut stage);
    write(&folder.join("village.wav"), RATE, 2, &sides);
    std::fs::create_dir_all(folder.join("places")).expect("a folder for the places");
    for (name, place, height, is_watched) in [
        ("bosco", None, 2.0, false),
        ("chiome", None, 14.0, false),
        ("nemico", None, 2.0, true),
        ("villaggio", Some("luogo-villaggio"), 2.0, false),
        ("fangaia", Some("luogo-fangaia"), 2.0, false),
        ("cantiere", Some("luogo-cantiere"), 2.0, false),
        ("tana", Some("luogo-tana"), 2.0, false),
    ] {
        let (mut director, mut mixer) = again(library.clone());
        let home = |name: &str| (place == Some(name)).then_some((Vec3::ZERO, 25.0));
        let moment = |_: f32| Moment {
            ear: Ear {
                at: Vec3::new(3.0, height, 6.0),
                ..Ear::default()
            },
            height,
            mood: None,
            is_paused: false,
            is_watched,
            is_told: false,
            is_talking: false,
            speed: 0.0,
            home: &home,
            is_settled: &|quest| quest == "rami",
        };
        go(&mut director, &mut mixer, 6.0, moment, |_, _, _, _| {});
        let sides = go(&mut director, &mut mixer, 30.0, moment, |_, _, _, _| {});
        write(&folder.join("places").join(format!("{name}.wav")), RATE, 2, &sides);
    }
    for (name, seconds) in [
        ("title", 30),
        ("roam", 60),
        ("fight", 30),
        ("victory", 30),
        ("fallen", 20),
        ("boss", 40),
    ] {
        let sides = listen(&mut director, &mut mixer, Some(name), seconds);
        write(&folder.join(format!("{name}.wav")), RATE, 2, &sides);
    }
    if let Some(seconds) = std::env::args().nth(2).and_then(|text| text.parse().ok()) {
        listen(&mut director, &mut mixer, None, 6);
        let sides = listen(&mut director, &mut mixer, None, seconds);
        write(&folder.join("forest.wav"), RATE, 2, &sides);
    }
}

/// The next wave, or `None` when all are finished.
fn make(director: &mut Director) -> Option<Wave> {
    while director.finished() < director.count() {
        if let Some(wave) = director.make_a_little() {
            return Some(wave);
        }
    }
    None
}

/// A new game with the same waves.
fn again(library: Library) -> (Director, Mixer) {
    let mut mixer = Mixer::new(&library.mix);
    let mut director = Director::new(library);
    while let Some(wave) = make(&mut director) {
        mixer.keep(Arc::new(wave));
    }
    mixer.volume(1.0);
    (director, mixer)
}

/// Where the places of this small forest are.
const VILLAGE: Vec3 = Vec3::ZERO;
const PIT: Vec3 = Vec3::new(0.0, 0.0, -110.0);

fn home(name: &str) -> Option<(Vec3, f32)> {
    match name {
        "luogo-villaggio" => Some((VILLAGE, 20.0)),
        "luogo-fangaia" => Some((PIT, 25.0)),
        _ => None,
    }
}

/// Music and forest around somebody who stands still, with the sound that begins the music.
fn listen(director: &mut Director, mixer: &mut Mixer, mood: Option<&str>, seconds: u32) -> Vec<f32> {
    let begins = [("victory", "Victory"), ("fallen", "Fallen")];
    if let Some((_, name)) = begins.iter().find(|(name, _)| mood == Some(*name)) {
        sound(director, mixer, &Ear::default(), name, None, 12.0);
    }
    let moment = |_: f32| Moment {
        ear: Ear {
            // Halfway between the places.
            at: 0.5 * (VILLAGE + PIT) + Vec3::Y * 2.0,
            ..Ear::default()
        },
        height: 2.0,
        mood,
        is_paused: false,
        is_watched: matches!(mood, Some("fight" | "boss")),
        is_told: false,
        is_talking: false,
        speed: 0.0,
        home: &home,
        is_settled: &|quest| quest == "rami",
    };
    go(director, mixer, seconds as f32, moment, |_, _, _, _| {})
}

/// Everybody has eight seconds and talks during six of them. A quest begins after the first talk. The level comes with the end of a quest.
fn village(director: &mut Director, mixer: &mut Mixer) -> Vec<f32> {
    let people = ["mirta", "ambra", "toro", "iara", "zeno"];
    let pages = people
        .iter()
        .enumerate()
        .flat_map(|(index, name)| [1.0, 3.0, 5.0].map(|page| (8.0 * index as f32 + page, format!("{name}-voce"))));
    let news = [
        (7.3, "ErrandNew"),
        (41.0, "Sip"),
        (44.0, "ErrandDone"),
        (48.0, "ErrandDone"),
        (48.0, "LevelUp"),
        (52.0, "Bell"),
    ];
    let score: Vec<(f32, String)> = pages.chain(news.map(|(at, name)| (at, name.into()))).collect();
    let moment = |time: f32| Moment {
        ear: Ear {
            at: VILLAGE + Vec3::new(0.0, 2.6, 5.0),
            ..Ear::default()
        },
        height: 2.6,
        mood: Some("roam"),
        is_paused: false,
        is_watched: false,
        is_told: false,
        is_talking: time < 40.0 && (1.0..7.0).contains(&(time % 8.0)),
        speed: 0.0,
        home: &home,
        is_settled: &|quest| quest == "rami",
    };
    go(director, mixer, 60.0, moment, |director, mixer, ear, time| {
        for (_, name) in score
            .iter()
            .filter(|(at, _)| (*at..*at + (FRAME * CHUNK) as f32 / RATE as f32).contains(&time))
        {
            sound(director, mixer, ear, name, Some(VILLAGE + Vec3::Y * 1.5), 12.0);
        }
    })
}

/// One minute of play. The times are those of the game: a step every third of a second, blows as in `weapons.ron`, and an enemy that is
/// heard half a second to a second before it strikes.
fn play(director: &mut Director, mixer: &mut Mixer) -> Vec<f32> {
    // Second, sound, damage, and place seen from the hero: right, up, ahead.
    let mut score: Vec<(f32, String, f32, Vec3)> = Vec::new();
    let here = Vec3::ZERO;
    let mut walk = |from: f32, to: f32| {
        let count = ((to - from) / 0.36) as usize;
        score.extend((0..count).map(|step| (from + 0.36 * step as f32, "Step".into(), 12.0, here)));
    };
    walk(0.5, 8.5);
    walk(25.0, 32.0);
    walk(57.0, 60.0);
    let near = Vec3::new(0.0, 0.0, 1.8);
    for (at, grab) in [
        (9.0, true),
        (12.2, false),
        (13.1, true),
        (16.2, false),
        (17.2, true),
        (20.4, false),
    ] {
        score.push((at, if grab { "VineGrab" } else { "VineRelease" }.into(), 12.0, Vec3::Y));
    }
    score.push((22.3, "Land".into(), 12.0, here));
    // A spider from the left: two blades, an evasion, two more blows.
    let spider = Vec3::new(-11.0, 0.5, 3.0);
    score.push((31.8, "ragno_tessitore-voce".into(), 12.0, spider));
    let mut blow = |at: f32, weapon: &str, lands: f32, damage: f32, enemy: &str, place: Vec3| {
        score.push((at, weapon.into(), 12.0, here));
        if !enemy.is_empty() {
            score.push((at + lands, enemy.into(), damage, place));
            score.push((at + lands, format!("{weapon}-colpo"), damage, place));
        }
    };
    blow(33.0, "lame_gemelle", 0.10, 7.5, "ragno_tessitore", near);
    blow(33.35, "lame_gemelle", 0.10, 7.5, "ragno_tessitore", near);
    blow(33.7, "lame_gemelle", 0.17, 15.0, "ragno_tessitore", near);
    blow(35.9, "lame_gemelle", 0.10, 7.5, "", near);
    blow(36.3, "lame_gemelle", 0.10, 7.5, "ragno_tessitore", near);
    blow(36.7, "lame_gemelle", 0.17, 26.0, "ragno_tessitore", near);
    // A drone from the right: the bow, the crossbow, and the glove.
    blow(
        40.2,
        "arco_di_ossidiana",
        0.25,
        9.5,
        "drone_segatore",
        Vec3::new(4.0, 2.0, 10.0),
    );
    blow(
        41.0,
        "balestra_a_rampino",
        0.18,
        17.5,
        "drone_segatore",
        Vec3::new(2.0, 1.0, 8.0),
    );
    blow(42.6, "guanto_voltaico", 0.0, 7.2, "drone_segatore", near);
    blow(43.0, "guanto_voltaico", 0.0, 9.0, "drone_segatore", near);
    // A troll: axe, scythe and staff, hammer and powers.
    blow(47.0, "ascia_bipenne", 0.0, 17.0, "troll_di_fango", near);
    blow(47.9, "falce_di_luna", 0.0, 13.5, "troll_di_fango", near);
    blow(
        48.8,
        "bastone_delle_maree",
        0.3,
        12.5,
        "troll_di_fango",
        Vec3::new(0.0, 1.0, 7.0),
    );
    blow(50.6, "martello_sismico", 0.0, 26.0, "troll_di_fango", near);
    let others = [
        (35.0, "ragno_tessitore-voce", 12.0, near),
        (35.6, "Evaded", 12.0, here),
        (36.9, "ragno_tessitore-cade", 12.0, near),
        (39.4, "drone_segatore-voce", 12.0, Vec3::new(13.0, 3.0, -4.0)),
        (43.4, "drone_segatore-cade", 12.0, near),
        (45.2, "troll_di_fango-voce", 12.0, Vec3::new(9.0, 1.5, 9.0)),
        (49.4, "troll_di_fango-voce", 12.0, near),
        (50.2, "HeroHurt", 39.0, here),
        (51.8, "Cast", 12.0, here),
        (52.2, "spirito_dell_anaconda", 12.0, here),
        (52.5, "troll_di_fango", 42.0, Vec3::Z * 3.0),
        (52.8, "troll_di_fango-cade", 12.0, Vec3::Z * 3.0),
        (55.0, "PowerReady", 12.0, here),
    ];
    score.extend(others.map(|(at, name, damage, place)| (at, name.into(), damage, place)));
    // The hero walks, swings over to the pit, falls and lands, walks and fights.
    let way = |time: f32| {
        let swings = ((time - 9.0) / 13.3).clamp(0.0, 1.0);
        let walks = (time.min(9.0) + (time - 25.0).clamp(0.0, 7.0)) * 1.2;
        let up = 9.0 * (4.0 * swings * (1.0 - swings)).min(1.0);
        (Vec3::new(0.0, up, 8.0 - walks - 92.0 * swings), up)
    };
    let speed = |time: f32| match time {
        9.0..12.2 | 13.1..16.2 | 17.2..20.4 => {
            let swing = [9.0, 13.1, 17.2].into_iter().rfind(|from| time >= *from).unwrap_or(9.0);
            4.5 + 4.5 * ((time - swing) / 3.2 * std::f32::consts::PI).sin()
        }
        12.2..13.1 | 16.2..17.2 => 8.0,
        // A long fall
        20.4..22.3 => 7.0 + 5.5 * (time - 20.4),
        _ => 0.0,
    };
    let moment = |time: f32| {
        let (hero, up) = way(time);
        Moment {
            ear: Ear {
                at: hero + Vec3::new(0.0, 2.6, 5.0),
                ..Ear::default()
            },
            height: up + 2.6,
            mood: Some(if (31.8..57.0).contains(&time) { "fight" } else { "roam" }),
            is_paused: false,
            is_watched: (31.0..58.0).contains(&time),
            is_told: false,
            is_talking: false,
            speed: speed(time),
            home: &home,
            is_settled: &|quest| quest == "rami",
        }
    };
    go(director, mixer, 60.0, moment, |director, mixer, ear, time| {
        for (_, name, damage, place) in score
            .iter()
            .filter(|(at, ..)| (*at..*at + (FRAME * CHUNK) as f32 / RATE as f32).contains(&time))
        {
            let hero = way(time).0;
            let at = hero + Vec3::new(place.x, 1.0 + place.y, -place.z);
            sound(director, mixer, ear, name, Some(at), *damage);
        }
    })
}

/// Runs the game for some seconds. `happens` is asked in every frame what happens in it.
fn go<'a>(
    director: &mut Director,
    mixer: &mut Mixer,
    seconds: f32,
    moment: impl Fn(f32) -> Moment<'a>,
    happens: impl Fn(&mut Director, &mut Mixer, &Ear, f32),
) -> Vec<f32> {
    let mut heard = Vec::new();
    let mut costs = Vec::new();
    for chunk in 0..(seconds * RATE as f32) as usize / CHUNK {
        if chunk % FRAME == 0 {
            let time = (chunk * CHUNK) as f32 / RATE as f32;
            let moment = moment(time);
            let begin = Instant::now();
            happens(director, mixer, &moment.ear, time);
            let now = mixer.now();
            director.go_on(now, &moment, mixer);
            costs.push(begin.elapsed().as_secs_f64() * 1e6);
        }
        let mut out = [[0.0; 2]; CHUNK];
        mixer.fill(&mut out);
        heard.extend(out.iter().flatten());
    }
    costs.sort_by(f64::total_cmp);
    println!(
        "{seconds} s: to decide what is heard takes {:.0} microseconds a frame, 99 % take less than {:.0}",
        costs.iter().sum::<f64>() / costs.len() as f64,
        costs[costs.len() * 99 / 100],
    );
    heard
}

fn sound(director: &mut Director, mixer: &mut Mixer, ear: &Ear, name: &str, at: Option<Vec3>, damage: f32) {
    let sound = director.find(name).unwrap_or_else(|| panic!("no sound {name}"));
    let touch: Touch = director.library().blows.touch(damage, false);
    director.play(mixer.now(), ear, sound, at, touch, mixer);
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
