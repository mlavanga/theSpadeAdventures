//! Decides what is heard: the sounds of the game, the forest around the listener and the music of the moment. It knows neither the
//! engine nor the machine that plays, so tests and `examples/listen.rs` can listen to it as well.

use std::ops::Range;

use glam::Vec3;
use ts_core::Rng;

use crate::forest::Life;
use crate::library::{Library, Recipe, Wave};
use crate::music::Composer;
use crate::synth::decibel;
use crate::voices::{Ear, Group, Heard, Place, Request, Start, Voices};

/// Seconds in which the music of one mood gives way to the next, and the pause between them.
const CHANGE: f32 = 1.6;
const BREATH: f64 = 0.35;
/// Seconds in which the rush of air follows the speed. A landing ends it quickly, but not with a click.
const CATCH_UP: f32 = 0.1;

/// Whatever makes sounds audible: the mixer of the desktop program or the browser.
pub trait Output {
    fn start(&mut self, start: Start);
    fn steer(&mut self, slot: usize, heard: &Heard);
    /// Lets a voice fade away within so many seconds.
    fn stop(&mut self, slot: usize, seconds: f32);
}

/// What the game looks like at this moment.
pub struct Moment<'a> {
    pub ear: Ear,
    /// Name of the music, or `None` for silence.
    pub mood: Option<&'a str>,
    pub is_paused: bool,
    /// Animals are shy.
    pub is_fight: bool,
    /// How fast the hero moves, in metres per second.
    pub speed: f32,
    /// Finds a part of the forest: its middle and its radius.
    pub home: &'a dyn Fn(&str) -> Option<(Vec3, f32)>,
}

pub struct Director {
    library: Library,
    stock: Stock,
    life: Life,
    composer: Composer,
    /// Place of the music that is played among the scores.
    mood: Option<usize>,
    /// Voices of the beds and of the rush of air.
    beds: Vec<Option<usize>>,
    rush: Vec<Option<usize>>,
    /// The speed as it is heard, and when that was.
    speed: (f32, f64),
}

impl Director {
    pub fn new(library: Library) -> Self {
        Self {
            stock: Stock::new(&library),
            life: Life::new(&library.forest, library.seed),
            composer: Composer::new(library.seed),
            mood: None,
            beds: vec![None; library.forest.beds.len()],
            rush: vec![None; library.forest.rush.len()],
            speed: (0.0, 0.0),
            library,
        }
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    /// How many waves there will be, and how many are finished.
    pub fn count(&self) -> usize {
        self.stock.shelves.last().map_or(0, |shelf| shelf.waves.end)
    }

    pub fn finished(&self) -> usize {
        self.stock.lengths.len()
    }

    /// Makes the next wave, or `None` when all are finished.
    pub fn make(&mut self) -> Option<Wave> {
        let next = self.finished();
        let shelf = self.stock.shelves.iter().find(|shelf| shelf.waves.contains(&next))?;
        let take = (next - shelf.waves.start) as u32;
        let wave = shelf.recipe.make(&shelf.name, take, self.library.seed);
        self.stock.lengths.push(wave.seconds());
        Some(wave)
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.stock.find(name)
    }

    /// Plays a sound of the game, at a place or for the interface.
    pub fn play(&mut self, now: f64, ear: &Ear, sound: usize, at: Option<Vec3>, out: &mut impl Output) {
        let place = at.map_or(Place::Side(0.0), Place::At);
        self.stock.begin(
            now,
            ear,
            sound,
            Asked {
                place,
                ..Asked::default()
            },
            out,
        );
    }

    /// Goes on: everything follows the listener, the forest lives, and the music plays.
    pub fn go_on(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        self.stock.voices.pause(moment.is_paused);
        self.stock
            .voices
            .follow(now, &moment.ear, |slot, heard| out.steer(slot, heard));
        self.blow(now, &moment.ear, out);
        self.rush_by(now, moment, out);
        self.call(now, moment, out);
        self.make_music(now, moment, out);
    }

    /// Wind and insects never end.
    fn blow(&mut self, now: f64, ear: &Ear, out: &mut impl Output) {
        let (stock, beds) = (&mut self.stock, &mut self.beds);
        let forest = &self.library.forest;
        self.life.sway(now, forest, |index, gain, place| {
            let bed = &forest.beds[index];
            let Some(sound) = stock.find(&bed.sound) else { return };
            match beds[index] {
                Some(slot) => stock
                    .voices
                    .change(slot, gain * decibel(stock.shelves[sound].recipe.gain), place),
                None => {
                    let asked = Asked {
                        group: Group::Forest,
                        place,
                        gain,
                        take: Some(index),
                        ..Asked::default()
                    };
                    beds[index] = stock.begin(now, ear, sound, asked, out);
                }
            }
        });
    }

    /// The faster the hero, the louder the air. It begins with the first swing and then stays, silent or not.
    fn rush_by(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let (speed, before) = self.speed;
        let share = ((now - before) as f32 / CATCH_UP).clamp(0.0, 1.0);
        let speed = speed + share * (moment.speed - speed);
        self.speed = (speed, now);
        for (rush, slot) in self.library.forest.rush.iter().zip(&mut self.rush) {
            let gain = rush.gain(speed);
            let Some(sound) = self.stock.find(&rush.sound) else {
                continue;
            };
            if let Some(slot) = slot {
                let gain = gain * decibel(self.stock.shelves[sound].recipe.gain);
                self.stock.voices.change(*slot, gain, Place::Side(0.0));
            } else if gain > 0.01 {
                let asked = Asked {
                    group: Group::Forest,
                    gain,
                    ..Asked::default()
                };
                *slot = self.stock.begin(now, &moment.ear, sound, asked, out);
            }
        }
    }

    fn call(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let stock = &mut self.stock;
        let Moment {
            ear, is_fight, home, ..
        } = moment;
        self.life.call(
            now,
            &self.library.forest,
            ear.at,
            *is_fight,
            home,
            |call, place, delay| {
                if let Some(sound) = stock.find(&call.sound) {
                    let asked = Asked {
                        group: Group::Forest,
                        place,
                        delay,
                        ..Asked::default()
                    };
                    stock.begin(now, ear, sound, asked, out);
                }
            },
        );
    }

    fn make_music(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let stock = &mut self.stock;
        let mood = moment
            .mood
            .and_then(|mood| self.library.music.keys().position(|name| name == mood));
        let score = mood.and_then(|mood| self.library.music.values().nth(mood));
        if mood != self.mood {
            self.mood = mood;
            stock
                .voices
                .end(now, Group::Music, CHANGE, |slot| out.stop(slot, CHANGE));
            let wait = score.map_or(0.0, |score| f64::from(score.wait));
            self.composer.change(now, BREATH + wait);
        }
        let Some(score) = score else { return };
        self.composer.play(now, score, |note| {
            let Some(sound) = stock.find(note.sound) else { return };
            let own = stock.shelves[sound].recipe.note;
            let asked = Asked {
                group: Group::Music,
                place: Place::Side(note.side),
                gain: note.gain,
                speed: libm::exp2f((note.pitch as f32 - own) / 12.0),
                delay: note.delay,
                take: None,
            };
            stock.begin(now, &moment.ear, sound, asked, out);
        });
    }
}

/// One kind of sound with its finished waves.
struct Shelf {
    name: String,
    recipe: Recipe,
    waves: Range<usize>,
    last: usize,
}

struct Stock {
    /// In the order of their names.
    shelves: Vec<Shelf>,
    /// Seconds of every wave that is finished.
    lengths: Vec<f32>,
    voices: Voices,
    rng: Rng,
}

impl Stock {
    fn new(library: &Library) -> Self {
        let mut count = 0;
        let shelves = library.sounds.iter().map(|(name, recipe)| {
            let first = count;
            count += recipe.takes.max(1) as usize;
            Shelf {
                name: name.clone(),
                recipe: recipe.clone(),
                waves: first..count,
                last: first,
            }
        });
        let shelves = shelves.collect();
        Self {
            shelves,
            lengths: Vec::with_capacity(count),
            voices: Voices::new(library.mix),
            rng: Rng::new(library.seed, "takes"),
        }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.shelves
            .binary_search_by(|shelf| shelf.name.as_str().cmp(name))
            .ok()
    }

    /// Chooses a wave and a voice for a sound. Returns the voice.
    fn begin(&mut self, now: f64, ear: &Ear, sound: usize, asked: Asked, out: &mut impl Output) -> Option<usize> {
        let shelf = self.shelves.get_mut(sound)?;
        let (first, count) = (shelf.waves.start, shelf.waves.len());
        let wave = match asked.take {
            Some(take) => first + take % count,
            // Never the same one twice in a row.
            None if count > 1 => first + (shelf.last - first + 1 + self.rng.below(count - 1)) % count,
            None => first,
        };
        shelf.last = wave;
        let recipe = &shelf.recipe;
        let speed = asked.speed * libm::exp2f(recipe.pitch * self.rng.range(-1.0, 1.0));
        let length = *self.lengths.get(wave)?;
        let request = Request {
            group: asked.group,
            sound,
            wave,
            gain: asked.gain * decibel(recipe.gain),
            echo: recipe.echo,
            reach: recipe.reach,
            place: asked.place,
            speed,
            delay: asked.delay,
            seconds: (recipe.repeats == 0.0).then_some(length / speed),
        };
        let start = self.voices.begin(now, ear, request)?;
        out.start(start);
        Some(start.slot)
    }
}

/// What a sound is played with, beside its own entry in the data.
struct Asked {
    group: Group,
    place: Place,
    gain: f32,
    speed: f32,
    delay: f64,
    /// A certain wave instead of one by chance.
    take: Option<usize>,
}

impl Default for Asked {
    fn default() -> Self {
        Self {
            group: Group::Effects,
            place: Place::Side(0.0),
            gain: 1.0,
            speed: 1.0,
            delay: 0.0,
            take: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Remembers what it should have played.
    #[derive(Default)]
    struct Paper {
        started: Vec<Start>,
        gains: Vec<(usize, f32)>,
    }

    impl Output for Paper {
        fn start(&mut self, start: Start) {
            self.started.push(start);
        }

        fn steer(&mut self, slot: usize, heard: &Heard) {
            self.gains.push((slot, heard.gain));
        }

        fn stop(&mut self, _: usize, _: f32) {}
    }

    #[test]
    fn the_music_lets_the_fanfare_come_first() {
        let library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        let score = &library.music["victory"];
        let (wait, choir) = (f64::from(score.wait), score.parts[0].sound.clone());
        let mut director = Director::new(library);
        while director.make().is_some() {}
        let choir = director.find(&choir).expect("it exists");
        let waves = director.stock.shelves[choir].waves.clone();
        let mut paper = Paper::default();
        for frame in 0..60 * 8 {
            let moment = Moment {
                ear: Ear::default(),
                mood: Some("victory"),
                is_paused: false,
                is_fight: false,
                speed: 0.0,
                home: &|_| None,
            };
            director.go_on(10.0 + f64::from(frame) / 60.0, &moment, &mut paper);
        }
        let first = paper.started.iter().find(|start| waves.contains(&start.wave));
        let first = first.expect("it plays").at - 10.0;
        assert!(wait > 1.0 && (wait..wait + 1.0).contains(&first), "after {first} s");
    }

    #[test]
    fn the_air_rushes_past_a_fast_hero_and_calms_down_with_it() {
        let library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        let mut director = Director::new(library);
        while director.make().is_some() {}
        let sound = director.library().forest.rush[0].sound.clone();
        let sound = director.find(&sound).expect("it exists");
        let waves = director.stock.shelves[sound].waves.clone();
        let mut paper = Paper::default();
        let mut play = |from: f64, speed: f32| {
            for frame in 0..60 {
                let moment = Moment {
                    ear: Ear::default(),
                    mood: None,
                    is_paused: false,
                    is_fight: true,
                    speed,
                    home: &|_| None,
                };
                director.go_on(from + f64::from(frame) / 60.0, &moment, &mut paper);
            }
            let start = paper.started.iter().find(|start| waves.contains(&start.wave))?;
            let steered = paper.gains.iter().rev().find(|(slot, _)| *slot == start.slot);
            Some(steered.map_or(start.heard.gain, |(_, gain)| *gain))
        };
        assert_eq!(play(0.0, 4.0), None, "nobody hears the air while walking");
        let slow = play(1.0, 9.0).expect("it is heard in a swing");
        let fast = play(2.0, 15.0).expect("it is still there");
        assert!(fast > 2.0 * slow, "{slow}, then {fast}");
        assert!(
            play(3.0, 0.0).expect("it is still there") < 0.01 * fast,
            "it stays after the landing"
        );
    }
}
