//! Who may sound: a limited number of voices, placed around the listener. The nearest and newest win, and what has almost faded away
//! makes room before anything else.

use glam::Vec3;
use serde::Deserialize;

use crate::synth::{decibel, smooth};

/// Numbers that count for everything that is heard. Decibels and metres.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mix {
    /// At most so many sounds at the same time, and how many of them the forest and the music may take.
    pub voices: usize,
    pub forest_voices: usize,
    pub music_voices: usize,
    pub master: f32,
    pub effects: f32,
    pub forest: f32,
    pub music: f32,
    /// What is left of the forest and the music during a pause.
    pub paused: f32,
    pub hush: Hush,
    /// Up to this distance a sound keeps its full loudness.
    pub near: f32,
    /// How far to the side a sound can be: 1 is in one ear only.
    pub width: f32,
    /// Distance at which the leaves have swallowed half of the high tones.
    pub dull: f32,
    /// Seconds until an echo has gone, and its loudness.
    pub echo_seconds: f32,
    pub echo: f32,
}

/// How the music steps back while somebody speaks near the hero, or gets ready to strike him.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hush {
    /// Decibels that the music loses.
    pub by: f32,
    /// What the forest loses as well, but only while somebody of the village talks to the hero.
    pub forest: f32,
    /// Farthest voice that counts, in metres.
    pub within: f32,
    /// Seconds in which it steps back and in which it comes again.
    pub down: f32,
    pub up: f32,
    /// Seconds that a line of the story needs.
    pub line: f32,
}

/// Where the player hears from: the camera.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub at: Vec3,
    pub right: Vec3,
    pub ahead: Vec3,
}

impl Default for Ear {
    fn default() -> Self {
        Self {
            at: Vec3::ZERO,
            right: Vec3::X,
            ahead: Vec3::NEG_Z,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// No place in the forest, only a side from −1 to 1: interface and music.
    Side(f32),
    At(Vec3),
    /// Always so far away in this direction of the world, wherever the player goes: wind.
    Beyond(Vec3),
}

/// How a sound arrives at the ear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub gain: f32,
    /// From −1, left, to 1.
    pub pan: f32,
    /// High tones end here, in hertz.
    pub clear: f32,
    /// Loudness that goes into the echo.
    pub echo: f32,
}

const CLEAR: f32 = 18_000.0;

/// Share of its loudest moment below which nobody misses a sound any more: 20 decibels less.
const SPENT: f32 = 0.1;

/// How a wave fades: the loudest that is still to come after each part of it, as a share of its loudest moment.
#[derive(Clone, Copy, Debug)]
pub struct Fade([f32; Self::PARTS]);

impl Fade {
    const PARTS: usize = 24;

    pub fn of(samples: &[f32]) -> Self {
        let mut power = [0.0_f32; Self::PARTS];
        let length = samples.len().div_ceil(Self::PARTS).max(1);
        for (power, part) in power.iter_mut().zip(samples.chunks(length)) {
            *power = part.iter().map(|value| value * value).sum();
        }
        for index in (1..Self::PARTS).rev() {
            power[index - 1] = power[index - 1].max(power[index]);
        }
        let most = power[0].max(1e-9);
        Self(power.map(|power| (power / most).sqrt()))
    }

    /// What is left after this share of the wave.
    pub fn left(&self, share: f32) -> f32 {
        self.0[((share * Self::PARTS as f32) as usize).min(Self::PARTS - 1)]
    }
}

impl Heard {
    /// Whether the difference to another one can be heard, in the order of the fields.
    pub fn differs(&self, other: &Self) -> [bool; 4] {
        [
            (self.gain - other.gain).abs() > 0.02 * other.gain.max(0.002),
            (self.pan - other.pan).abs() > 0.015,
            (self.clear - other.clear).abs() > 0.04 * other.clear,
            (self.echo - other.echo).abs() > 0.03 * other.echo.max(0.002),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Effects,
    Forest,
    Music,
}

/// A sound that wants to be heard.
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub group: Group,
    /// Which recipe it is, and which wave of it.
    pub sound: usize,
    pub wave: usize,
    /// Factor, before place and distance.
    pub gain: f32,
    pub echo: f32,
    pub reach: f32,
    /// Up to this distance it keeps its full loudness, if that is farther than usual.
    pub near: f32,
    /// Somebody says something with it: the music steps back.
    pub speaks: bool,
    pub place: Place,
    /// Speed of the wave: 2 is an octave higher.
    pub speed: f32,
    /// Seconds within the wave at which it begins.
    pub offset: f32,
    /// Seconds from now.
    pub delay: f64,
    /// How long it sounds, or `None` for ever.
    pub seconds: Option<f32>,
    pub fade: Fade,
    /// Seconds after which it is let go, if it still sounds then: a chord makes room for the next one.
    pub holds: Option<f32>,
}

/// What the output has to start.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub slot: usize,
    pub wave: usize,
    pub at: f64,
    pub speed: f32,
    /// Seconds within the wave.
    pub offset: f32,
    pub is_loop: bool,
    pub heard: Heard,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    request: Request,
    begins: f64,
    ends: f64,
    heard: Heard,
    /// It has been told to end and fades.
    is_leaving: bool,
}

impl Voice {
    /// The loudest that is still to come, as a share of its loudest moment.
    fn left(&self, now: f64) -> f32 {
        self.request
            .fade
            .left(((now - self.begins) / (self.ends - self.begins)) as f32)
    }

    fn is_spent(&self, now: f64) -> bool {
        self.is_leaving || self.left(now) < SPENT
    }
}

pub struct Voices {
    mix: Mix,
    slots: Vec<Option<Voice>>,
    /// Factor of every [`Group`], in their order: what the game makes of them, and what the player does.
    levels: [f32; 3],
    volumes: [f32; 3],
}

impl Voices {
    pub fn new(mix: Mix) -> Self {
        Self {
            mix,
            slots: vec![None; mix.voices],
            levels: [mix.effects, mix.forest, mix.music].map(decibel),
            volumes: [1.0; 3],
        }
    }

    /// How loud the player wants every [`Group`], in their order: from 0 to 1, as the ear judges it.
    pub fn set_volumes(&mut self, volumes: [f32; 3]) {
        self.volumes = volumes.map(|volume| volume * volume);
    }

    /// Whether anything can be heard of this group.
    pub fn is_on(&self, group: Group) -> bool {
        self.volumes[group as usize] > 0.0
    }

    /// Makes forest and music softer during a pause, and while somebody speaks: how far they step back goes from 0 to 1.
    pub fn balance(&mut self, is_paused: bool, forest: f32, music: f32) {
        let Mix { hush, paused, .. } = self.mix;
        let less = if is_paused { paused } else { 0.0 };
        self.levels[1] = decibel(self.mix.forest + less + hush.forest * forest);
        self.levels[2] = decibel(self.mix.music + less + hush.by * music);
    }

    /// Whether somebody near the ear is speaking, and not only the last breath of it is left.
    pub fn is_somebody_speaking(&self, now: f64, ear: &Ear) -> bool {
        self.slots.iter().flatten().any(|voice| {
            let is_near = match voice.request.place {
                Place::At(at) => at.distance(ear.at) < self.mix.hush.within,
                _ => true,
            };
            voice.request.speaks
                && self.is_on(voice.request.group)
                && !voice.is_leaving
                && is_near
                && (voice.begins..voice.ends).contains(&now)
                && voice.left(now) > 0.25
        })
    }

    #[cfg(test)]
    pub fn count(&self, group: Group) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|voice| voice.request.group == group)
            .count()
    }

    /// Finds room for a sound. `None` if everything that sounds already is nearer or louder.
    pub fn begin(&mut self, now: f64, ear: &Ear, request: Request) -> Option<Start> {
        for slot in &mut self.slots {
            if slot.is_some_and(|voice| voice.ends <= now) {
                *slot = None;
            }
        }
        let heard = self.hear(&request, ear);
        // What goes on for ever may begin silently.
        if heard.gain < 1e-4 && request.seconds.is_some() {
            return None;
        }
        let begins = now + request.delay;
        let is_doubled = |voice: &Voice| {
            voice.request.sound == request.sound
                && request.group == Group::Effects
                && (begins - voice.begins).abs() < 0.03
                && voice.heard.gain > 0.7 * heard.gain
        };
        if self.slots.iter().flatten().any(is_doubled) {
            return None;
        }
        let slot = self.room(now, &request, heard.gain)?;
        self.slots[slot] = Some(Voice {
            request,
            begins,
            ends: request
                .seconds
                .map_or(f64::INFINITY, |seconds| begins + f64::from(seconds)),
            heard,
            is_leaving: false,
        });
        Some(Start {
            slot,
            wave: request.wave,
            at: begins,
            speed: request.speed,
            offset: request.offset,
            is_loop: request.seconds.is_none(),
            heard,
        })
    }

    /// A free slot, or the one of the voice that matters least.
    fn room(&self, now: f64, request: &Request, gain: f32) -> Option<usize> {
        let most = match request.group {
            Group::Effects => self.mix.voices,
            Group::Forest => self.mix.forest_voices,
            Group::Music => self.mix.music_voices,
        };
        let is_music = |voice: &Voice| voice.request.group == Group::Music;
        // What is spent takes up no share any more.
        let counts = |voice: &Voice| voice.request.group == request.group && !voice.is_spent(now);
        let is_full = self.slots.iter().flatten().filter(|voice| counts(voice)).count() >= most;
        if !is_full && let Some(free) = self.slots.iter().position(Option::is_none) {
            return Some(free);
        }
        // What is spent goes first, then what is far, soft and old: every second that a sound is old halves its weight. The music gives
        // way to nobody else, and to a new note it gives the one of which the least is left.
        let weigh = |voice: &Voice| {
            if voice.is_spent(now) {
                0.0
            } else if is_music(voice) {
                voice.left(now)
            } else {
                voice.heard.gain * libm::exp2f(-(now - voice.begins) as f32)
            }
        };
        // The wind never goes, and nobody who has not begun yet: until then the voice before it fades in the same slot.
        let may_go = |voice: &Voice| {
            let is_asked = if is_full {
                counts(voice)
            } else {
                !is_music(voice) || voice.is_spent(now)
            };
            is_asked && voice.ends.is_finite() && voice.begins <= now
        };
        let (slot, weight, _) = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, voice)| voice.as_ref().map(|voice| (slot, voice)))
            .filter(|(_, voice)| may_go(voice))
            .map(|(slot, voice)| (slot, weigh(voice), voice.begins))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))?;
        // The music gets its share, however loud the others are.
        (weight <= gain || request.group == Group::Music).then_some(slot)
    }

    /// Follows the listener. Calls `change` for every voice that now arrives differently.
    pub fn follow(&mut self, now: f64, ear: &Ear, mut change: impl FnMut(usize, &Heard)) {
        for index in 0..self.slots.len() {
            let Some(voice) = self.slots[index] else { continue };
            if voice.ends <= now {
                self.slots[index] = None;
                continue;
            }
            let heard = self.hear(&voice.request, ear);
            if heard.differs(&voice.heard).contains(&true) {
                change(index, &heard);
                self.slots[index] = Some(Voice { heard, ..voice });
            }
        }
    }

    /// Lets one voice fade away within so many seconds, whatever it plays.
    pub fn dismiss_one(&mut self, now: f64, slot: usize, seconds: f32) {
        if let Some(Some(voice)) = self.slots.get_mut(slot) {
            voice.is_leaving = true;
            voice.ends = voice.ends.min(now + f64::from(seconds));
        }
    }

    /// Changes the loudness or the place of a voice that sounds for ever.
    pub fn change(&mut self, slot: usize, gain: f32, place: Place) {
        if let Some(Some(voice)) = self.slots.get_mut(slot) {
            voice.request.gain = gain;
            voice.request.place = place;
        }
    }

    /// Lets every voice of a group fade away within so many seconds. Calls `stop` for each of them.
    pub fn end(&mut self, now: f64, group: Group, seconds: f32, stop: impl FnMut(usize)) {
        self.dismiss(now, seconds, |voice| voice.request.group == group, stop);
    }

    /// The same for every voice of one sound that is still heard.
    pub fn break_off(&mut self, now: f64, sound: usize, seconds: f32, stop: impl FnMut(usize)) {
        let is_heard = |voice: &Voice| voice.request.sound == sound && voice.ends > now;
        self.dismiss(now, seconds, is_heard, stop);
    }

    /// The same for every voice that has been held long enough.
    pub fn let_go(&mut self, now: f64, seconds: f32, stop: impl FnMut(usize)) {
        let is_over = |voice: &Voice| {
            let holds = voice.request.holds;
            holds.is_some_and(|holds| voice.begins + f64::from(holds) <= now)
        };
        self.dismiss(now, seconds, is_over, stop);
    }

    fn dismiss(&mut self, now: f64, seconds: f32, goes: impl Fn(&Voice) -> bool, mut stop: impl FnMut(usize)) {
        let end = now + f64::from(seconds);
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(voice) = slot
                && goes(voice)
                && (voice.ends > end || !voice.is_leaving)
            {
                voice.is_leaving = true;
                voice.ends = voice.ends.min(end);
                stop(index);
            }
        }
    }

    fn hear(&self, request: &Request, ear: &Ear) -> Heard {
        let mix = &self.mix;
        let group = request.group as usize;
        let gain = request.gain * self.levels[group] * self.volumes[group];
        let echo = request.echo * gain;
        let arrives = |way: Vec3, close: f32| {
            let far = way.length();
            let direction = way / far.max(0.01);
            // What is close is in the middle, otherwise it would jump from ear to ear.
            let pan = direction.dot(ear.right) * mix.width * smooth(far / 4.0);
            let behind = (-direction.dot(ear.ahead)).max(0.0) * smooth(far / 4.0);
            Heard {
                gain: gain * close * (1.0 - 0.15 * behind),
                pan,
                clear: CLEAR / (1.0 + far / mix.dull) * (1.0 - 0.4 * behind),
                // An echo comes from everywhere, so it grows weaker more slowly than the sound itself.
                echo: echo * close.sqrt(),
            }
        };
        match request.place {
            Place::Side(pan) => Heard {
                gain,
                pan,
                clear: CLEAR,
                echo,
            },
            Place::At(at) => {
                let way = at - ear.at;
                let far = way.length();
                let edge = 1.0 - smooth((far / request.reach.max(1.0) - 0.5) / 0.5);
                let near = mix.near.max(request.near);
                arrives(way, near / far.max(near) * edge)
            }
            Place::Beyond(way) => arrives(way, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix() -> Mix {
        Mix {
            voices: 24,
            forest_voices: 8,
            music_voices: 8,
            master: 0.0,
            effects: 0.0,
            forest: 0.0,
            music: 0.0,
            paused: -6.0,
            hush: Hush {
                by: -6.0,
                forest: -3.0,
                within: 20.0,
                down: 0.1,
                up: 1.0,
                line: 4.0,
            },
            near: 6.0,
            width: 0.8,
            dull: 25.0,
            echo_seconds: 1.3,
            echo: 0.0,
        }
    }

    fn request(group: Group, sound: usize, at: Vec3) -> Request {
        Request {
            group,
            sound,
            wave: sound,
            gain: 1.0,
            echo: 0.2,
            reach: 100.0,
            near: 0.0,
            speaks: false,
            place: Place::At(at),
            speed: 1.0,
            offset: 0.0,
            delay: 0.0,
            seconds: Some(1.0),
            fade: Fade([1.0; Fade::PARTS]),
            holds: None,
        }
    }

    #[test]
    fn there_are_never_more_voices_than_allowed_and_the_nearest_and_newest_win() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let begin = |voices: &mut Voices, now, sound, far| {
            voices.begin(now, &ear, request(Group::Effects, sound, Vec3::Z * far))
        };
        for sound in 0..24 {
            assert!(begin(&mut voices, 0.0, sound, 20.0 + sound as f32).is_some());
        }
        assert!(
            begin(&mut voices, 0.0, 90, 60.0).is_none(),
            "farther than everybody else"
        );
        let near = begin(&mut voices, 0.0, 91, 10.0).expect("near sounds are heard");
        assert_eq!(near.slot, 23, "takes the place of the farthest");
        assert!(
            begin(&mut voices, 0.5, 92, 24.0).is_some(),
            "a new sound beats an old one that is as far"
        );
        assert_eq!(voices.count(Group::Effects), 24);
        assert!(begin(&mut voices, 1.6, 93, 60.0).is_some(), "the others have ended");
        assert_eq!(voices.count(Group::Effects), 1);
    }

    /// K8: one slider for each group, and none of them touches what belongs to the others.
    #[test]
    fn the_volume_of_a_group_counts_as_its_square_and_leaves_the_others_as_they_were() {
        let ear = Ear::default();
        let loud = |volumes: [f32; 3]| {
            let mut voices = Voices::new(mix());
            voices.set_volumes(volumes);
            [Group::Effects, Group::Forest, Group::Music].map(|group| {
                let start = voices.begin(0.0, &ear, request(group, group as usize, Vec3::Z * 12.0));
                start.map_or(0.0, |start| start.heard.gain)
            })
        };
        let full = loud([1.0; 3]);
        assert!(full.iter().all(|gain| *gain > 0.0), "{full:?}");
        for index in 0..3 {
            for (volume, share) in [(0.0, 0.0), (0.5, 0.25)] {
                let (mut volumes, mut wanted) = ([1.0; 3], full);
                volumes[index] = volume;
                wanted[index] *= share;
                assert_eq!(loud(volumes), wanted, "group {index} at {volume}");
            }
        }
    }

    #[test]
    fn forest_and_music_keep_to_their_share_and_the_music_is_never_cut_off() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let mut begin = |group, sound, far: f32| voices.begin(0.0, &ear, request(group, sound, Vec3::Z * far));
        for sound in 0..20 {
            begin(Group::Music, sound, 30.0);
            begin(Group::Forest, 100 + sound, 40.0);
        }
        for sound in 200..260 {
            begin(Group::Effects, sound, 6.0);
        }
        assert_eq!(voices.count(Group::Music), 8);
        assert_eq!(voices.count(Group::Forest), 0, "the forest gives way");
        assert_eq!(voices.count(Group::Effects), 16);
    }

    /// A note that fades evenly, by 60 decibels within so many seconds.
    fn note(sound: usize, seconds: f32) -> Request {
        let samples: Vec<f32> = (0..2400)
            .map(|index| libm::expf(-6.9 * index as f32 / 2400.0))
            .collect();
        Request {
            place: Place::Side(0.0),
            seconds: Some(seconds),
            fade: Fade::of(&samples),
            ..request(Group::Music, sound, Vec3::ZERO)
        }
    }

    #[test]
    fn what_is_still_to_come_counts() {
        let mut samples = vec![0.5; 2400];
        samples[300..1500].fill(0.001);
        samples[2000..].fill(0.001);
        let fade = Fade::of(&samples);
        assert_eq!(
            [fade.left(-1.0), fade.left(0.0), fade.left(0.5)],
            [1.0; 3],
            "the best comes last"
        );
        assert!(fade.left(0.9) < 0.01 && fade.left(7.0) < 0.01);
    }

    #[test]
    fn a_new_note_takes_the_place_of_the_one_of_which_the_least_is_left() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let lengths = [6.0, 5.0, 4.0, 2.0, 3.0, 5.0, 6.0, 4.0];
        let slots = lengths.map(|seconds| voices.begin(0.0, &ear, note(1, seconds)).map(|start| start.slot));
        // A soft note as well, which only begins a little later. Nobody takes its place before it has been heard.
        let soft = Request {
            gain: 0.1,
            delay: 0.3,
            ..note(2, 1.0)
        };
        let soft = voices.begin(0.4, &ear, soft).expect("every note is heard").slot;
        assert_eq!(Some(soft), slots[3], "the shortest has faded most");
        let next = voices.begin(0.5, &ear, note(3, 1.0)).map(|start| start.slot);
        assert_eq!(next, slots[4]);
        assert_eq!(voices.count(Group::Music), 8);
        // Later the six others have almost faded away. They do not count any more, and as long as there is room nobody cuts them off.
        for sound in 0..8 {
            assert!(voices.begin(3.0, &ear, note(sound, 6.0)).is_some());
        }
        assert_eq!(voices.count(Group::Music), 6 + 8);
    }

    #[test]
    fn the_music_gets_its_share_in_the_wildest_fight() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        for sound in 0..24 {
            voices.begin(0.0, &ear, request(Group::Effects, sound, Vec3::Z));
        }
        for sound in 0..12 {
            let soft = Request {
                gain: 0.01,
                ..note(sound, 2.0)
            };
            assert!(voices.begin(0.1, &ear, soft).is_some());
            assert!(voices.count(Group::Music) <= 8);
        }
        // The notes that have almost faded away leave their place to the fight again.
        let begin =
            |voices: &mut Voices, now, sound| voices.begin(now, &ear, request(Group::Effects, sound, Vec3::Z * 60.0));
        assert!(
            begin(&mut voices, 0.5, 90).is_none(),
            "far away, and nobody has faded yet"
        );
        assert!((90..98).all(|sound| begin(&mut voices, 0.9, sound).is_some()));
        assert_eq!(voices.count(Group::Music), 0);
    }

    #[test]
    fn nobody_takes_the_place_of_a_voice_that_has_not_begun_yet() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let answer = Request {
            delay: 2.0,
            ..request(Group::Forest, 1, Vec3::Z * 60.0)
        };
        let slot = voices.begin(0.0, &ear, answer).map(|start| start.slot);
        let mut takes_it = |now, sound| {
            let start = voices.begin(now, &ear, request(Group::Effects, sound, Vec3::Z));
            start.expect("it is louder").slot == slot.expect("there is room")
        };
        assert!(
            !(0..60).any(|sound| takes_it(1.0, sound)),
            "it is soft and far away, but still to come"
        );
        assert!((0..60).any(|sound| takes_it(2.1, sound)));
    }

    #[test]
    fn the_next_mood_does_not_wait_until_the_last_one_has_faded() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        for sound in 0..8 {
            voices.begin(0.0, &ear, note(sound, 9.0));
        }
        let mut stopped = Vec::new();
        voices.end(1.0, Group::Music, 1.6, |slot| stopped.push(slot));
        voices.end(1.1, Group::Music, 1.6, |slot| stopped.push(slot));
        assert_eq!(stopped, [0, 1, 2, 3, 4, 5, 6, 7], "each of them once");
        let mut begin = |sound| voices.begin(1.1, &ear, note(sound, 9.0)).map(|start| start.slot);
        let slots: Vec<_> = (0..8).filter_map(&mut begin).collect();
        assert_eq!(
            slots,
            [8, 9, 10, 11, 12, 13, 14, 15],
            "nobody is in the way, and nobody is cut off"
        );
        for sound in 0..20 {
            voices.begin(1.2, &ear, request(Group::Effects, sound, Vec3::Z));
        }
        assert_eq!(voices.count(Group::Effects), 16);
        assert_eq!(voices.count(Group::Music), 8, "what fades makes room first");
        assert!(voices.slots[8..16].iter().flatten().all(|voice| !voice.is_leaving));
    }

    #[test]
    fn a_chord_is_let_go_once_when_its_time_is_over() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let chord = Request {
            delay: 0.3,
            holds: Some(2.0),
            ..note(1, 9.0)
        };
        voices.begin(0.0, &ear, chord);
        voices.begin(0.0, &ear, note(2, 9.0));
        let mut stopped = Vec::new();
        for now in [1.0, 2.25, 2.35, 3.0] {
            voices.let_go(now, 4.0, |slot| stopped.push((now, slot)));
        }
        assert_eq!(stopped, [(2.35, 0)]);
        // The next mood is in more of a hurry.
        voices.end(3.0, Group::Music, 1.6, |slot| stopped.push((3.0, slot)));
        assert_eq!(stopped[1..], [(3.0, 0), (3.0, 1)]);
        voices.follow(4.7, &ear, |_, _| ());
        assert_eq!(voices.count(Group::Music), 0);
    }

    #[test]
    fn the_same_blow_is_not_heard_twice_at_the_same_moment() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        let blow = request(Group::Effects, 1, Vec3::Z);
        assert!(voices.begin(0.0, &ear, blow).is_some());
        assert!(voices.begin(0.0, &ear, blow).is_none());
        assert!(voices.begin(0.1, &ear, blow).is_some());
    }

    #[test]
    fn a_sound_comes_from_where_it_is() {
        let voices = Voices::new(mix());
        let ear = Ear::default();
        let hear = |at| voices.hear(&request(Group::Effects, 1, at), &ear);
        let (left, right) = (hear(Vec3::X * -20.0), hear(Vec3::X * 20.0));
        assert!(left.pan < -0.7 && right.pan > 0.7);
        let (near, far) = (hear(Vec3::Z * -8.0), hear(Vec3::Z * -40.0));
        assert!(near.pan.abs() < 0.01);
        assert!(near.gain > 3.0 * far.gain && far.gain > 0.0);
        assert!(near.clear > 1.5 * far.clear, "leaves swallow the high tones");
        assert!(far.echo / far.gain > near.echo / near.gain, "far sounds echo more");
        assert!(hear(Vec3::Z * 40.0).clear < far.clear, "duller from behind");
        assert_eq!(hear(Vec3::Z * 100.0).gain, 0.0, "nothing is left at its reach");
        assert!(hear(Vec3::ZERO).gain.is_finite());
    }

    #[test]
    fn a_voice_follows_the_camera() {
        let mut voices = Voices::new(mix());
        let ear = Ear::default();
        voices.begin(0.0, &ear, request(Group::Effects, 1, Vec3::X * 20.0));
        let mut changes = Vec::new();
        voices.follow(0.1, &ear, |slot, heard| changes.push((slot, heard.pan)));
        assert!(changes.is_empty(), "nothing has moved");
        let turned = Ear {
            right: Vec3::NEG_X,
            ahead: Vec3::Z,
            ..ear
        };
        voices.follow(0.1, &turned, |slot, heard| changes.push((slot, heard.pan)));
        assert!(matches!(changes[..], [(0, pan)] if pan < -0.7), "{changes:?}");
    }
}
