//! Adds the voices up for a desktop program. A browser does the same with its own machinery (`browser.rs`).

use std::f32::consts::{FRAC_PI_4, PI};
use std::sync::Arc;

use crate::director::Output;
use crate::library::Wave;
use crate::reverb::Reverb;
use crate::synth::decibel;
use crate::voices::{Heard, Mix, Start};

/// Samples a second, for left and right each.
pub const RATE: u32 = 44_100;
/// Samples that are made at once.
pub const CHUNK: usize = 64;
/// Share of the way that loudness and side go in each chunk towards where they belong: about a hundredth of a second.
const EASE: f32 = 0.16;
/// Seconds in which a voice fades that has to give way to another one at once.
const GIVE_WAY: f32 = 0.02;
/// Nothing can be heard of a voice that is no louder.
const SILENT: f32 = 3e-4;
/// From here on loud passages are pressed together, and nothing gets above the sum of both.
const KNEE: f32 = 0.55;
const ROOM: f32 = 0.42;

struct Play {
    wave: Arc<Wave>,
    is_loop: bool,
    begins: u64,
    place: f64,
    speed: f64,
    now: Gains,
    goal: Gains,
    /// Memory of the filter that takes away the high tones.
    dull: [f32; 2],
    /// Share of the way to silence in each chunk, once it has to end.
    ending: Option<f32>,
}

#[derive(Clone, Copy, Default)]
struct Gains {
    left: f32,
    right: f32,
    echo: f32,
    /// How far the filter follows in one sample.
    clear: f32,
}

impl Gains {
    fn new(heard: &Heard) -> Self {
        let side = (heard.pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
        Self {
            left: heard.gain * libm::cosf(side),
            right: heard.gain * libm::sinf(side),
            echo: heard.echo,
            clear: 1.0 - libm::expf(-2.0 * PI * heard.clear.min(20_000.0) / RATE as f32),
        }
    }

    fn loudest(&self) -> f32 {
        self.left.max(self.right).max(self.echo)
    }

    fn closer(&self, goal: &Self, share: f32) -> Self {
        let ease = |now: f32, goal: f32| now + share * (goal - now);
        Self {
            left: ease(self.left, goal.left),
            right: ease(self.right, goal.right),
            echo: ease(self.echo, goal.echo),
            clear: ease(self.clear, goal.clear),
        }
    }
}

#[derive(Default)]
struct Slot {
    play: Option<Play>,
    /// Waits until the voice that it replaces has faded.
    next: Option<Start>,
}

pub struct Mixer {
    waves: Vec<Arc<Wave>>,
    slots: Vec<Slot>,
    reverb: Reverb,
    echo: f32,
    master: f32,
    volume: f32,
    goal: f32,
    /// How loud it was lately.
    held: f32,
    done: u64,
}

impl Mixer {
    pub fn new(mix: &Mix) -> Self {
        Self {
            waves: Vec::new(),
            slots: (0..mix.voices).map(|_| Slot::default()).collect(),
            reverb: Reverb::new(mix.echo_seconds, RATE as f32),
            echo: decibel(mix.echo),
            master: decibel(mix.master),
            volume: 0.0,
            goal: 0.0,
            held: 0.0,
            done: 0,
        }
    }

    pub fn keep(&mut self, wave: Arc<Wave>) {
        self.waves.push(wave);
    }

    /// Seconds that have been played.
    pub fn now(&self) -> f64 {
        self.done as f64 / f64::from(RATE)
    }

    /// From 0 to 1, as the ear judges it.
    pub fn volume(&mut self, volume: f32) {
        self.goal = volume * volume;
    }

    /// The next samples: left, right, left ...
    pub fn fill(&mut self, out: &mut [[f32; 2]; CHUNK]) {
        let mut echo = [0.0; CHUNK];
        *out = [[0.0; 2]; CHUNK];
        for slot in &mut self.slots {
            let Some(play) = &mut slot.play else { continue };
            if play.sound(self.done, out, &mut echo) {
                slot.play = slot.next.take().and_then(|start| begin(&self.waves, &start));
            }
        }
        let volume = self.volume + EASE * (self.goal - self.volume);
        let step = (volume - self.volume) / CHUNK as f32;
        for (both, echo) in out.iter_mut().zip(echo) {
            let [left, right] = self.reverb.run(echo);
            self.volume += step;
            for (value, echo) in both.iter_mut().zip([left, right]) {
                *value = self.master * (*value + self.echo * echo);
            }
            let loud = both[0].abs().max(both[1].abs());
            self.held = loud.max(self.held * 0.999_85);
            let press = if self.held > KNEE {
                (KNEE + ROOM * libm::tanhf((self.held - KNEE) / ROOM)) / self.held
            } else {
                1.0
            };
            both.iter_mut().for_each(|value| *value *= press * self.volume);
        }
        // Tiny leftovers would never quite reach zero.
        self.volume = if (volume - self.goal).abs() < 1e-5 {
            self.goal
        } else {
            volume
        };
        self.done += CHUNK as u64;
    }
}

impl Output for Mixer {
    fn start(&mut self, start: Start) {
        let time = (start.at - self.now()) as f32;
        let Some(slot) = self.slots.get_mut(start.slot) else {
            return;
        };
        match &mut slot.play {
            Some(old) => {
                old.end(time.max(GIVE_WAY));
                slot.next = Some(start);
            }
            None => slot.play = begin(&self.waves, &start),
        }
    }

    fn steer(&mut self, slot: usize, heard: &Heard) {
        let Some(slot) = self.slots.get_mut(slot) else { return };
        if let Some(next) = &mut slot.next {
            next.heard = *heard;
        } else if let Some(play) = &mut slot.play
            && play.ending.is_none()
        {
            play.goal = Gains::new(heard);
        }
    }

    fn stop(&mut self, slot: usize, seconds: f32) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.next = None;
            if let Some(play) = &mut slot.play {
                play.end(seconds);
            }
        }
    }
}

fn begin(waves: &[Arc<Wave>], start: &Start) -> Option<Play> {
    let wave = waves.get(start.wave)?.clone();
    let gains = Gains::new(&start.heard);
    Some(Play {
        is_loop: start.is_loop,
        begins: (start.at.max(0.0) * f64::from(RATE)) as u64,
        place: f64::from(start.offset) * f64::from(wave.rate) % wave.samples.len().max(1) as f64,
        speed: f64::from(start.speed) * f64::from(wave.rate) / f64::from(RATE),
        // A loop fades in, everything else has its own beginning.
        now: if start.is_loop {
            Gains {
                clear: gains.clear,
                ..Gains::default()
            }
        } else {
            gains
        },
        goal: gains,
        dull: [0.0; 2],
        ending: None,
        wave,
    })
}

impl Play {
    /// Fades and is over after so many seconds.
    fn end(&mut self, seconds: f32) {
        let chunks = seconds * RATE as f32 / CHUNK as f32;
        let depth = SILENT / self.now.loudest().max(SILENT);
        self.ending = Some(1.0 - libm::powf(depth, 1.0 / chunks.max(1.0)));
        self.goal = Gains {
            clear: self.goal.clear,
            ..Gains::default()
        };
    }

    /// Adds its next samples. True when it is over.
    fn sound(&mut self, done: u64, out: &mut [[f32; 2]; CHUNK], echo: &mut [f32; CHUNK]) -> bool {
        let first = self.begins.saturating_sub(done);
        if first >= CHUNK as u64 {
            return self.ending.is_some();
        }
        let next = self.now.closer(&self.goal, self.ending.unwrap_or(EASE));
        let share = 1.0 / CHUNK as f32;
        let step = Gains {
            left: (next.left - self.now.left) * share,
            right: (next.right - self.now.right) * share,
            echo: (next.echo - self.now.echo) * share,
            clear: 0.0,
        };
        let samples = &self.wave.samples;
        let length = samples.len();
        for (both, echo) in out.iter_mut().zip(echo).skip(first as usize) {
            let index = self.place as usize;
            if index >= length {
                return true;
            }
            let after = match samples.get(index + 1) {
                Some(value) => *value,
                None if self.is_loop => samples[0],
                None => 0.0,
            };
            let raw = samples[index] + (after - samples[index]) * (self.place - index as f64) as f32;
            self.dull[0] += self.now.clear * (raw - self.dull[0]);
            self.dull[1] += self.now.clear * (self.dull[0] - self.dull[1]);
            let value = self.dull[1];
            self.now.left += step.left;
            self.now.right += step.right;
            self.now.echo += step.echo;
            both[0] += value * self.now.left;
            both[1] += value * self.now.right;
            *echo += value * self.now.echo;
            self.place += self.speed;
            if self.is_loop && self.place >= length as f64 {
                self.place -= length as f64;
            }
        }
        self.now.clear = next.clear;
        self.ending.is_some() && self.now.loudest() <= SILENT
    }
}

#[cfg(test)]
mod tests {
    use ts_core::Rng;

    use super::*;
    use crate::library::peak;
    use crate::synth::Noise;
    use crate::voices::{Hush, Mix};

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
            echo: -3.0,
        }
    }

    /// A voice without an echo.
    fn start(slot: usize, at: f64, gain: f32, pan: f32) -> Start {
        Start {
            slot,
            wave: 0,
            at,
            speed: 1.0,
            offset: 0.0,
            is_loop: true,
            heard: Heard {
                gain,
                pan,
                clear: 18_000.0,
                echo: 0.0,
            },
        }
    }

    /// A mixer with two waves: a second of a 200 Hz tone at full loudness, and a tenth of a second of noise.
    fn mixer() -> Mixer {
        let tone = (0..RATE)
            .map(|i| libm::sinf(2.0 * PI * 200.0 * i as f32 / RATE as f32))
            .collect();
        let mut noise = Noise::new(&mut Rng::new(7, "noise"));
        let noise = (0..RATE / 10).map(|_| noise.next()).collect();
        let mut mixer = Mixer::new(&mix());
        for samples in [tone, noise] {
            mixer.keep(Arc::new(Wave { samples, rate: RATE }));
        }
        mixer.volume(1.0);
        mixer
    }

    fn play(mixer: &mut Mixer, seconds: f32) -> [Vec<f32>; 2] {
        let mut sides = [Vec::new(), Vec::new()];
        for _ in 0..(seconds * RATE as f32) as usize / CHUNK {
            let mut chunk = [[0.0; 2]; CHUNK];
            mixer.fill(&mut chunk);
            for both in chunk {
                sides[0].push(both[0]);
                sides[1].push(both[1]);
            }
        }
        sides
    }

    #[test]
    fn many_loud_voices_are_pressed_together_and_never_clip() {
        let mut mixer = mixer();
        (0..24).for_each(|slot| mixer.start(start(slot, 0.0, 1.0, 0.0)));
        let [left, right] = play(&mut mixer, 1.0);
        let loudest = peak(&left).max(peak(&right));
        assert!((0.8..=0.98).contains(&loudest), "{loudest}");
    }

    #[test]
    fn volume_0_is_silent_and_comes_without_a_click() {
        let mut mixer = mixer();
        mixer.start(start(0, 0.0, 0.4, 0.0));
        play(&mut mixer, 0.5);
        mixer.volume(0.0);
        let [left, _] = play(&mut mixer, 0.5);
        let step = left
            .windows(2)
            .map(|pair| (pair[0] - pair[1]).abs())
            .fold(0.0, f32::max);
        assert!(step < 0.03, "{step}");
        assert_eq!(peak(&left[left.len() / 2..]), 0.0);
    }

    #[test]
    fn a_voice_begins_at_its_time_on_its_side() {
        let mut mixer = mixer();
        mixer.start(Start {
            is_loop: false,
            ..start(0, 0.5, 0.5, -0.8)
        });
        let [left, right] = play(&mut mixer, 2.5);
        let begin = left.iter().position(|value| value.abs() > 1e-3).expect("it is heard");
        assert!((begin as f32 / RATE as f32 - 0.5).abs() < 0.002, "{begin}");
        assert!(peak(&left) > 4.0 * peak(&right), "it is on the left");
        assert_eq!(peak(&left[left.len() - 2000..]), 0.0, "it has ended");
    }

    #[test]
    fn a_stretch_begins_anywhere_in_its_wave_and_goes_round_without_a_gap() {
        let mut mixer = mixer();
        // The tone turns 200 times in its second. A tenth of a second later it is over and begins again.
        let begin = Start {
            offset: 0.9 + 0.25 / 200.0,
            ..start(0, 0.0, 0.5, 0.0)
        };
        mixer.start(begin);
        let [left, _] = play(&mut mixer, 0.2);
        let late = &left[2205..];
        assert!((0.028..0.033).contains(&tone(late)), "{}", tone(late));
        let steps = late.windows(2).map(|pair| (pair[0] - pair[1]).abs());
        assert!(
            steps.fold(0.0, f32::max) < 0.012,
            "it clicks where the wave begins again"
        );
        // Half a turn further on everything is the other way round.
        let [one, other] = [0.0, 0.5 / 200.0].map(|offset| {
            let mut mixer = self::mixer();
            mixer.start(Start { offset, ..begin });
            play(&mut mixer, 0.2)[0].clone()
        });
        assert!(peak(&one) > 0.2);
        assert!(one.iter().zip(&other).all(|(a, b)| (a + b).abs() < 0.01));
    }

    #[test]
    fn an_echo_comes_from_both_sides_softer_than_the_voice_and_dies_away() {
        let mut mixer = mixer();
        let mut voice = start(0, 0.0, 0.5, -0.8);
        voice.wave = 1;
        voice.is_loop = false;
        // More than any sound of the game has.
        voice.heard.echo = 0.6 * voice.heard.gain;
        mixer.start(voice);
        let power = |samples: &[f32]| samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32;
        let tenth = RATE as usize / 10;
        let [left, right] = play(&mut mixer, 2.0);
        let voice = power(&left[..tenth]);
        let echo = [&left, &right].map(|side| power(&side[tenth + CHUNK..2 * tenth]));
        assert!(
            echo[0] < 2.0 * echo[1] && echo[1] < 2.0 * echo[0],
            "it has no side: {echo:?}"
        );
        assert!(
            echo[0] < 0.25 * voice && echo[0] > 1e-4 * voice,
            "{echo:?} after {voice}"
        );
        assert!(
            power(&left[15 * tenth..]) < 1e-5 * voice,
            "it has gone after its 1.3 seconds"
        );
    }

    /// Power of a tone in some samples: 200 Hz are 220.5 samples a turn.
    fn tone(samples: &[f32]) -> f32 {
        let (mut a, mut b) = (0.0, 0.0);
        for (index, value) in samples.iter().enumerate() {
            let turn = 2.0 * PI * 200.0 * index as f32 / RATE as f32;
            a += value * libm::cosf(turn);
            b += value * libm::sinf(turn);
        }
        (a * a + b * b) / (samples.len() as f32).powi(2)
    }

    #[test]
    fn a_voice_fades_until_the_one_that_takes_its_place_begins_and_never_comes_back() {
        for is_leaving in [false, true] {
            let mut mixer = mixer();
            mixer.start(start(0, 0.0, 0.5, 0.0));
            play(&mut mixer, 0.5);
            if is_leaving {
                mixer.stop(0, 1.6);
                play(&mut mixer, 0.1);
            }
            let [before, _] = play(&mut mixer, 0.01);
            let next = Start {
                wave: 1,
                is_loop: false,
                ..start(0, mixer.now() + 0.3, 0.5, 0.0)
            };
            mixer.start(next);
            let [left, _] = play(&mut mixer, 0.6);
            let at = |seconds: f32| (seconds * RATE as f32) as usize;
            let early = tone(&left[..at(0.01)]) / tone(&before);
            assert!(early > 0.3, "it is not cut off, but has {early} of its power");
            assert!(peak(&left[at(0.29)..at(0.298)]) < 2e-3, "it is over in time");
            let begin = left.iter().skip(at(0.298)).position(|value| value.abs() > 0.02);
            assert!(
                begin.is_some_and(|late| late < at(0.004)),
                "the next one is late: {begin:?}"
            );
            assert!(peak(&left[at(0.299)..at(0.4)]) > 0.2, "and as loud as it should be");
            assert_eq!(peak(&left[at(0.41)..]), 0.0, "nothing of the old one comes back");
        }
    }

    #[test]
    fn a_voice_that_loses_its_place_fades_quickly_but_does_not_click() {
        let mut mixer = mixer();
        mixer.start(start(0, 0.0, 0.5, 0.0));
        play(&mut mixer, 0.303);
        mixer.start(start(0, 0.3, 0.1, 0.0));
        let [left, _] = play(&mut mixer, 0.4);
        let step = left
            .windows(2)
            .map(|pair| (pair[0] - pair[1]).abs())
            .fold(0.0, f32::max);
        assert!(step < 0.03, "{step}");
        assert!(peak(&left[8000..]) < 0.2, "only the new one is left");
        mixer.stop(0, 0.5);
        play(&mut mixer, 2.5);
        assert!(peak(&play(&mut mixer, 0.2)[0]) < 1e-3);
    }
}
