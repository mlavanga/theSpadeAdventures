//! Decides what is heard: the sounds of the game, the forest around the listener and the music of the moment. It knows neither the
//! engine nor the machine that plays, so tests and `examples/listen.rs` can listen to it as well.

use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

use glam::Vec3;
use ts_core::Rng;

use crate::forest::{Life, Listener, Stretch};
use crate::library::{Library, Recipe, Touch, Wave};
use crate::music::Composer;
use crate::synth::{decibel, smooth};
use crate::voices::{Ear, Fade, Group, Heard, Place, Request, Start, Voices};

/// Seconds in which the music of one mood gives way to the next, and the pause between them.
const CHANGE: f32 = 1.6;
const BREATH: f64 = 0.35;
/// Seconds in which a chord fades while the next one comes up.
const LET_GO: f32 = 4.0;
/// Seconds in which the rush of air follows the speed. A landing ends it quickly, but not with a click.
const CATCH_UP: f32 = 0.1;
/// Seconds in which one stretch of the rush of air turns into the next, and in which it begins: a swing is short.
const QUICK: f32 = 0.2;
/// Nobody hears a bed that is softer, as a share of its loudness: it gives its voice back.
const SILENT: f32 = 0.004;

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
    /// Metres from the ear down to the ground.
    pub height: f32,
    /// Name of the music, or `None` for silence.
    pub mood: Option<&'a str>,
    pub is_paused: bool,
    /// An enemy is near, and animals are shy.
    pub is_watched: bool,
    /// The storyteller says something: a line of the story has just appeared.
    pub is_told: bool,
    /// How fast the hero flies or swings, in metres per second. 0 on his feet: the wind of a runner would only be in the way.
    pub speed: f32,
    /// Finds a part of the forest: its middle and its radius.
    pub home: &'a dyn Fn(&str) -> Option<(Vec3, f32)>,
}

impl Moment<'_> {
    fn listener(&self) -> Listener<'_> {
        Listener {
            at: self.ear.at,
            height: self.height,
            is_watched: self.is_watched,
            home: self.home,
        }
    }
}

pub struct Director {
    library: Library,
    stock: Stock,
    life: Life,
    composer: Composer,
    /// Place of the music that is played among the scores.
    mood: Option<usize>,
    beds: Vec<Bedding>,
    /// The rush of air.
    rush: Vec<Bedding>,
    /// When it went on last.
    last: f64,
    /// The speed as it is heard.
    speed: f32,
    /// How far the music has stepped back, from 0 to 1.
    hushed: f32,
}

/// A sound that never ends, as it has to be at this moment.
struct Endless {
    sound: usize,
    level: f32,
    place: Place,
    stretch: Stretch,
}

/// One bed as it is heard: the stretch that plays, and the one before it while that fades.
#[derive(Clone, Copy, Default)]
struct Bedding {
    now: Option<Piece>,
    before: Option<Piece>,
}

#[derive(Clone, Copy)]
struct Piece {
    slot: usize,
    wave: usize,
    begins: f64,
    ends: f64,
}

impl Piece {
    /// Its share of the loudness. Two that overlap are together as loud as one.
    fn level(&self, now: f64, seam: f32) -> f32 {
        let (rise, fall) = ((now - self.begins) as f32 / seam, (self.ends - now) as f32 / seam);
        libm::sinf(FRAC_PI_2 * rise.min(fall).clamp(0.0, 1.0))
    }
}

impl Director {
    pub fn new(library: Library) -> Self {
        Self {
            stock: Stock::new(&library),
            life: Life::new(&library.forest, library.seed),
            composer: Composer::new(library.seed),
            mood: None,
            beds: vec![Bedding::default(); library.forest.beds.len()],
            rush: vec![Bedding::default(); library.forest.rush.len()],
            last: 0.0,
            speed: 0.0,
            hushed: 0.0,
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
        self.stock.lengths.push((wave.seconds(), Fade::of(&wave.samples)));
        Some(wave)
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.stock.find(name)
    }

    /// Plays a sound of the game, at a place or for the interface.
    pub fn play(&mut self, now: f64, ear: &Ear, sound: usize, at: Option<Vec3>, touch: Touch, out: &mut impl Output) {
        let asked = Asked {
            place: at.map_or(Place::Side(0.0), Place::At),
            gain: decibel(touch.gain),
            speed: touch.speed,
            ..Asked::default()
        };
        self.stock.begin(now, ear, sound, asked, out);
    }

    /// Goes on: everything follows the listener, the forest lives, and the music plays.
    pub fn go_on(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let passed = ((now - self.last) as f32).clamp(0.0, 0.1);
        self.last = now;
        self.step_back(now, passed, moment);
        self.stock
            .voices
            .follow(now, &moment.ear, |slot, heard| out.steer(slot, heard));
        self.blow(now, passed, moment, out);
        self.rush_by(now, passed, moment, out);
        self.call(now, moment, out);
        self.make_music(now, moment, out);
    }

    /// The music makes room for the storyteller, and for whoever cries or gets ready to strike near the hero.
    fn step_back(&mut self, now: f64, passed: f32, moment: &Moment) {
        let hush = &self.library.mix.hush;
        let voices = &mut self.stock.voices;
        self.hushed = if moment.is_told || voices.is_somebody_speaking(now, &moment.ear) {
            (self.hushed + passed / hush.down).min(1.0)
        } else {
            (self.hushed - passed / hush.up).max(0.0)
        };
        voices.balance(moment.is_paused, smooth(self.hushed));
    }

    /// Wind, water and insects never end, and never come round again.
    fn blow(&mut self, now: f64, passed: f32, moment: &Moment, out: &mut impl Output) {
        let (stock, beds, forest) = (&mut self.stock, &mut self.beds, &self.library.forest);
        self.life
            .sway(now, passed, forest, &moment.listener(), |index, level, place| {
                if let Some(sound) = stock.find(&forest.beds[index].sound) {
                    let endless = Endless {
                        sound,
                        level,
                        place,
                        stretch: forest.stretch,
                    };
                    stock.keep_on(now, &moment.ear, (&mut *beds, index), endless, out);
                }
            });
    }

    /// The faster the hero flies, the louder the air. No swing sounds like the one before.
    fn rush_by(&mut self, now: f64, passed: f32, moment: &Moment, out: &mut impl Output) {
        self.speed += (passed / CATCH_UP).min(1.0) * (moment.speed - self.speed);
        let forest = &self.library.forest;
        for (index, rush) in forest.rush.iter().enumerate() {
            if let Some(sound) = self.stock.find(&rush.sound) {
                let endless = Endless {
                    sound,
                    level: rush.gain(self.speed),
                    place: Place::Side(0.0),
                    stretch: Stretch {
                        seam: QUICK,
                        ..forest.stretch
                    },
                };
                self.stock
                    .keep_on(now, &moment.ear, (&mut self.rush, index), endless, out);
            }
        }
    }

    fn call(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let stock = &mut self.stock;
        let forest = &self.library.forest;
        self.life.call(now, forest, &moment.listener(), |call, place, delay| {
            if let Some(sound) = stock.find(&call.sound) {
                let asked = Asked {
                    group: Group::Forest,
                    place,
                    delay,
                    ..Asked::default()
                };
                stock.begin(now, &moment.ear, sound, asked, out);
            }
        });
    }

    fn make_music(&mut self, now: f64, moment: &Moment, out: &mut impl Output) {
        let stock = &mut self.stock;
        stock.voices.let_go(now, LET_GO, |slot| out.stop(slot, LET_GO));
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
                holds: note.holds,
                ..Asked::default()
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
    /// Seconds of every wave that is finished, and how it fades.
    lengths: Vec<(f32, Fade)>,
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

    /// The first wave of a sound, and one of its waves by chance: not the last one, and if possible none that is heard already.
    fn other_take(&mut self, sound: usize, is_heard: impl Fn(usize) -> bool) -> (usize, usize) {
        let Shelf { waves, last, .. } = &self.shelves[sound];
        let count = waves.len();
        let from = self.rng.below(count);
        let all = (0..count).map(|index| waves.start + (from + index) % count);
        let best = all.min_by_key(|wave| u32::from(is_heard(*wave)) * 2 + u32::from(wave == last));
        (waves.start, best.unwrap_or(waves.start))
    }

    /// Keeps a sound going that never ends: one stretch after the other, each from anywhere in its waves. It gives its voices back while
    /// nobody can hear it.
    fn keep_on(
        &mut self,
        now: f64,
        ear: &Ear,
        (beds, index): (&mut [Bedding], usize),
        endless: Endless,
        out: &mut impl Output,
    ) {
        let Endless {
            sound,
            level,
            place,
            stretch,
        } = endless;
        let Stretch { lasts, seam, pitch } = stretch;
        let mut stop = |voices: &mut Voices, piece: Piece, seconds: f32| {
            voices.dismiss_one(now, piece.slot, seconds);
            out.stop(piece.slot, seconds);
        };
        if let Some(old) = beds[index].before.take_if(|piece| piece.ends <= now) {
            stop(&mut self.voices, old, 0.05);
        }
        if level < SILENT {
            let Bedding { now: one, before } = std::mem::take(&mut beds[index]);
            for piece in [one, before].into_iter().flatten() {
                stop(&mut self.voices, piece, 0.4);
            }
            return;
        }
        let is_over = beds[index].now.is_none_or(|piece| piece.ends - f64::from(seam) <= now);
        if is_over && beds[index].before.is_none() {
            let is_heard = |wave: usize| beds.iter().any(|bed| bed.now.is_some_and(|piece| piece.wave == wave));
            let (first, wave) = self.other_take(sound, is_heard);
            let Some((length, _)) = self.lengths.get(wave).copied() else {
                return;
            };
            let speed = libm::exp2f(pitch * self.rng.range(-1.0, 1.0));
            let seconds = self.rng.range(lasts.0, lasts.1).min(0.97 * length / speed);
            let asked = Asked {
                group: Group::Forest,
                place,
                gain: 0.0,
                speed,
                offset: self.rng.unit() * length,
                take: Some(wave - first),
                ..Asked::default()
            };
            match self.begin(now, ear, sound, asked, out) {
                Some(slot) => {
                    let next = Piece {
                        slot,
                        wave,
                        begins: now,
                        ends: now + f64::from(seconds),
                    };
                    // After a long frame the old one is still there, because its wave goes round until somebody stops it.
                    let until = now + f64::from(seam);
                    beds[index].before = beds[index].now.replace(next).map(|old| Piece { ends: until, ..old });
                }
                // Every voice is taken. The old one goes on until there is room.
                None => {
                    if let Some(piece) = &mut beds[index].now {
                        piece.ends = now + f64::from(seam);
                    }
                }
            }
        }
        let gain = level * decibel(self.shelves[sound].recipe.gain);
        let Bedding { now: one, before } = beds[index];
        for piece in [one, before].into_iter().flatten() {
            self.voices.change(piece.slot, gain * piece.level(now, seam), place);
        }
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
        let (length, fade) = *self.lengths.get(wave)?;
        let request = Request {
            group: asked.group,
            sound,
            wave,
            gain: asked.gain * decibel(recipe.gain),
            echo: recipe.echo,
            reach: recipe.reach,
            near: recipe.near,
            speaks: recipe.speaks,
            place: asked.place,
            speed,
            offset: asked.offset,
            delay: asked.delay,
            seconds: (recipe.repeats == 0.0).then_some(length / speed),
            fade,
            holds: asked.holds,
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
    offset: f32,
    delay: f64,
    holds: Option<f32>,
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
            offset: 0.0,
            delay: 0.0,
            holds: None,
            take: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who stands still in a forest without places.
    const STILL: Moment = Moment {
        ear: Ear {
            at: Vec3::ZERO,
            right: Vec3::X,
            ahead: Vec3::NEG_Z,
        },
        height: 2.0,
        mood: None,
        is_paused: false,
        is_watched: false,
        is_told: false,
        speed: 0.0,
        home: &|_| None,
    };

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
                mood: Some("victory"),
                ..STILL
            };
            director.go_on(10.0 + f64::from(frame) / 60.0, &moment, &mut paper);
        }
        let first = paper.started.iter().find(|start| waves.contains(&start.wave));
        let first = first.expect("it plays").at - 10.0;
        assert!(wait > 1.0 && (wait..wait + 1.0).contains(&first), "after {first} s");
    }

    /// How loud all beds together are, frame by frame. They are looked at with the music off and nobody around.
    fn beds(director: &mut Director, frames: impl Iterator<Item = f64>) -> Vec<f32> {
        let mut paper = Paper::default();
        let mut loud = Vec::new();
        let mut slots = std::collections::BTreeMap::new();
        for now in frames {
            director.go_on(now, &STILL, &mut paper);
            slots.extend(paper.gains.drain(..));
            // Whatever begins in this frame has not been steered yet.
            slots.extend(paper.started.drain(..).map(|start| (start.slot, start.heard.gain)));
            let pieces = director.beds.iter().flat_map(|bed| [bed.now, bed.before]).flatten();
            let power = pieces
                .map(|piece| slots.get(&piece.slot).copied().unwrap_or(0.0))
                .map(|x: f32| x * x);
            loud.push(power.sum::<f32>().sqrt());
        }
        loud
    }

    /// S5: two beds of the same wind played the same wave, so there were only two winds, and each of them came back every seven seconds.
    #[test]
    fn a_bed_goes_on_with_another_stretch_and_shares_no_wave_with_its_neighbour() {
        let mut library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        library.forest.calls.clear();
        library.forest.gusts = 1e9;
        let stretch = library.forest.stretch;
        let mut director = Director::new(library);
        while director.make().is_some() {}
        let (mut last, mut stretches) = (vec![None::<Piece>; director.beds.len()], Vec::new());
        let mut paper = Paper::default();
        for frame in 0..60 * 600 {
            let now = f64::from(frame) / 60.0;
            director.go_on(now, &STILL, &mut paper);
            for (index, bed) in director.beds.iter().enumerate() {
                let Some(piece) = bed.now else { continue };
                if last[index].is_none_or(|last| last.begins != piece.begins) {
                    let others = director.beds.iter().enumerate().filter(|(other, _)| *other != index);
                    let shared = others
                        .filter_map(|(_, bed)| bed.now)
                        .filter(|other| other.wave == piece.wave);
                    assert_eq!(shared.count(), 0, "two winds are one after {now} s");
                    let length = director.stock.lengths[piece.wave].0;
                    let start = paper
                        .started
                        .iter()
                        .rfind(|start| start.slot == piece.slot)
                        .expect("it plays");
                    let seconds = (piece.ends - piece.begins) as f32 * start.speed;
                    assert!(seconds < length, "bed {index} meets its own beginning again");
                    stretches.push((index, piece.wave, start.offset, start.speed));
                    last[index] = Some(piece);
                }
            }
        }
        let count = |bed| stretches.iter().filter(|stretch| stretch.0 == bed).count();
        assert!(count(0) as f32 > 600.0 / stretch.lasts.1, "{} stretches", count(0));
        // Nobody plays the same place of the same wave at the same speed again.
        stretches.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)));
        let same = |a: &(usize, usize, f32, f32), b: &(usize, usize, f32, f32)| {
            a.1 == b.1 && (a.2 - b.2).abs() < 0.02 && (a.3 - b.3).abs() < 0.001
        };
        let again = stretches.windows(2).filter(|pair| same(&pair[0], &pair[1])).count();
        assert!(
            again <= stretches.len() / 50,
            "{again} of {} are heard again",
            stretches.len()
        );
    }

    #[test]
    fn the_wind_has_no_holes_between_its_stretches_or_after_a_long_frame() {
        let mut library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        library.forest.calls.clear();
        library.forest.gusts = 1e9;
        let mut director = Director::new(library);
        while director.make().is_some() {}
        // Between two frames the game was busy for seven seconds, and the wave of the wind went on alone.
        let frames = (0..60 * 60).map(|frame| f64::from(frame) / 60.0 + if frame > 1800 { 7.0 } else { 0.0 });
        let loud = beds(&mut director, frames);
        // It has come up by then.
        let steady = loud[60 * 8..].windows(6).map(|tenth| tenth.iter().sum::<f32>() / 6.0);
        let (low, high) = steady.fold((f32::MAX, 0.0_f32), |(low, high), x| (low.min(x), high.max(x)));
        assert!(low > 0.8 * high, "between {low} and {high}");
    }

    #[test]
    fn every_note_of_a_score_is_heard() {
        let library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        let mut finished = Director::new(library.clone());
        while finished.make().is_some() {}
        let mut lost = Vec::new();
        for (mood, score) in &library.music {
            let mut director = Director::new(library.clone());
            director.stock.lengths.clone_from(&finished.stock.lengths);
            // The same composer once more writes down what it wants to hear.
            let mut composer = Composer::new(library.seed);
            composer.change(0.0, BREATH + f64::from(score.wait));
            let (mut wanted, mut paper) = (Vec::new(), Paper::default());
            for frame in 0..60 * 60 {
                let now = f64::from(frame) / 60.0;
                composer.play(now, score, |note| wanted.push(note.sound));
                let moment = Moment {
                    mood: Some(mood),
                    ..STILL
                };
                director.go_on(now, &moment, &mut paper);
            }
            for shelf in &director.stock.shelves {
                let wanted = wanted.iter().filter(|sound| **sound == shelf.name).count();
                let heard = paper.started.iter().filter(|start| shelf.waves.contains(&start.wave));
                let heard = heard.count();
                if heard < wanted {
                    lost.push(format!("{mood}: {} {heard} of {wanted}", shelf.name));
                }
            }
        }
        assert!(lost.is_empty(), "notes are lost: {}", lost.join(", "));
    }

    /// Listens to every slot and notices what is cut off although it can still be heard.
    struct Critic {
        now: f64,
        lengths: Vec<(f32, Fade)>,
        slots: Vec<Option<Start>>,
        started: Vec<Start>,
        cut: Vec<(Start, f32)>,
    }

    impl Output for Critic {
        fn start(&mut self, start: Start) {
            if let Some(old) = self.slots[start.slot].replace(start) {
                let (length, fade) = self.lengths[old.wave];
                let left = fade.left((self.now - old.at) as f32 * old.speed / length);
                if left > 0.1 {
                    self.cut.push((old, left));
                }
            }
            self.started.push(start);
        }

        fn steer(&mut self, _: usize, _: &Heard) {}

        fn stop(&mut self, slot: usize, _: f32) {
            self.slots[slot] = None;
        }
    }

    #[test]
    fn no_note_is_lost_or_cut_off_by_another_mood_or_a_wild_fight() {
        let library = Library::read().unwrap_or_else(|error| panic!("{error}"));
        let mut director = Director::new(library.clone());
        while director.make().is_some() {}
        let mut critic = Critic {
            now: 0.0,
            lengths: director.stock.lengths.clone(),
            slots: vec![None; library.mix.voices],
            started: Vec::new(),
            cut: Vec::new(),
        };
        // The same composer once more writes down what it wants to hear, and when.
        let mut composer = Composer::new(library.seed);
        let mut wanted = Vec::new();
        let noises = [
            "Step",
            "lame_gemelle",
            "lame_gemelle-colpo",
            "ragno_tessitore",
            "drone_segatore-voce",
            "troll_di_fango-voce",
            "troll_di_fango-cade",
        ];
        let noises = noises.map(|name| director.find(name).expect("it exists"));
        let mut rng = Rng::new(1, "fight");
        let moods = [
            "title", "roam", "fight", "roam", "fight", "fallen", "roam", "fight", "victory", "title",
        ];
        for (index, mood) in moods.into_iter().enumerate() {
            let score = &library.music[mood];
            for frame in 0..60 * 10 {
                let now = index as f64 * 10.0 + f64::from(frame) / 60.0;
                if frame == 0 {
                    composer.change(now, BREATH + f64::from(score.wait));
                }
                composer.play(now, score, |note| {
                    // What the next mood interrupts before it begins is not heard.
                    wanted.push((now + note.delay, director.stock.find(note.sound)));
                });
                critic.now = now;
                let ear = Ear::default();
                for sound in noises {
                    if rng.chance(1.7 / 60.0) {
                        let place = rng.heading() * rng.range(2.0, 20.0);
                        director.play(now, &ear, sound, Some(place), Touch::PLAIN, &mut critic);
                    }
                }
                let moment = Moment {
                    mood: Some(mood),
                    is_watched: mood == "fight",
                    speed: 12.0,
                    ..STILL
                };
                director.go_on(now, &moment, &mut critic);
            }
        }
        let shelves = &director.stock.shelves;
        let shelf_of = |start: &Start| shelves.iter().position(|shelf| shelf.waves.contains(&start.wave));
        let is_note = |start: &Start| {
            let name = shelf_of(start).map(|shelf| &shelves[shelf].name);
            let mut parts = library.music.values().flat_map(|score| &score.parts);
            parts.any(|part| Some(&part.sound) == name)
        };
        let notes: Vec<_> = critic.started.iter().filter(|start| is_note(start)).collect();
        assert_eq!(notes.len(), wanted.len(), "notes are lost");
        for (note, wanted) in notes.into_iter().zip(wanted) {
            assert_eq!((note.at, shelf_of(note)), wanted);
        }
        let cut: Vec<_> = critic.cut.iter().filter(|(start, _)| is_note(start)).collect();
        assert!(cut.is_empty(), "notes are cut off: {cut:?}");
    }
}
