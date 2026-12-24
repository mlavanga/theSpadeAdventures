//! Who may sound: a limited number of voices, placed around the listener. The nearest and newest win.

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
    pub place: Place,
    /// Speed of the wave: 2 is an octave higher.
    pub speed: f32,
    /// Seconds from now.
    pub delay: f64,
    /// How long it sounds, or `None` for ever.
    pub seconds: Option<f32>,
}

/// What the output has to start.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub slot: usize,
    pub wave: usize,
    pub at: f64,
    pub speed: f32,
    pub is_loop: bool,
    pub heard: Heard,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    request: Request,
    begins: f64,
    ends: f64,
    heard: Heard,
}

pub struct Voices {
    mix: Mix,
    slots: Vec<Option<Voice>>,
    levels: [f32; 3],
}

impl Voices {
    pub fn new(mix: Mix) -> Self {
        Self {
            mix,
            slots: vec![None; mix.voices],
            levels: [mix.effects, mix.forest, mix.music].map(decibel),
        }
    }

    /// Makes forest and music softer during a pause.
    pub fn pause(&mut self, is_paused: bool) {
        let less = if is_paused { self.mix.paused } else { 0.0 };
        self.levels[1] = decibel(self.mix.forest + less);
        self.levels[2] = decibel(self.mix.music + less);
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
        if heard.gain < 1e-4 && !matches!(request.place, Place::Beyond(_)) {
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
        });
        Some(Start {
            slot,
            wave: request.wave,
            at: begins,
            speed: request.speed,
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
        let is_own = |voice: &Voice| voice.request.group == request.group;
        let is_full = self.slots.iter().flatten().filter(|voice| is_own(voice)).count() >= most;
        if !is_full && let Some(free) = self.slots.iter().position(Option::is_none) {
            return Some(free);
        }
        // Loud or near and new: every second that a sound is old halves its weight. The music and the wind are never cut off.
        let weigh = |voice: &Voice| {
            let age = (now - voice.begins).max(0.0) as f32;
            voice.heard.gain * libm::exp2f(-age)
        };
        let may_go = |voice: &Voice| {
            voice.request.group != Group::Music && voice.ends.is_finite() && (!is_full || is_own(voice))
        };
        let (slot, weight) = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, voice)| voice.as_ref().map(|voice| (slot, voice)))
            .filter(|(_, voice)| may_go(voice))
            .map(|(slot, voice)| (slot, weigh(voice)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        (weight <= gain).then_some(slot)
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

    /// Changes the loudness or the place of a voice that sounds for ever.
    pub fn change(&mut self, slot: usize, gain: f32, place: Place) {
        if let Some(Some(voice)) = self.slots.get_mut(slot) {
            voice.request.gain = gain;
            voice.request.place = place;
        }
    }

    /// Lets every voice of a group end. Calls `stop` for each of them.
    pub fn end(&mut self, now: f64, group: Group, seconds: f32, mut stop: impl FnMut(usize)) {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(voice) = slot
                && voice.request.group == group
            {
                voice.ends = voice.ends.min(now + f64::from(seconds));
                stop(index);
            }
        }
    }

    fn hear(&self, request: &Request, ear: &Ear) -> Heard {
        let mix = &self.mix;
        let gain = request.gain * self.levels[request.group as usize];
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
                arrives(way, mix.near / far.max(mix.near) * edge)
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
            place: Place::At(at),
            speed: 1.0,
            delay: 0.0,
            seconds: Some(1.0),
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
