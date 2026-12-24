//! Quiet music that never repeats: scores in the data say what may be played, and chance plays it, note by note.

use serde::Deserialize;
use ts_core::Rng;

use crate::synth::decibel;

/// Seconds that notes are ordered ahead of time. A game that stops for a moment does not make the music stumble.
const AHEAD: f64 = 0.35;
/// Nobody plays like a machine: at most so many seconds late.
const LATE: f32 = 0.018;

/// One mood.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    /// Seconds of silence before it begins, for example because a fanfare comes first.
    #[serde(default)]
    pub wait: f32,
    /// Seconds of one step, usually an eighth.
    pub step: f32,
    /// MIDI number of the key, and the steps of its scale in semitones.
    pub key: i32,
    pub scale: Vec<i32>,
    /// Steps that each chord lasts, and the chords in semitones above the key.
    pub bar: usize,
    pub chords: Vec<Vec<i32>>,
    /// Bars of silence after the last chord.
    #[serde(default)]
    pub rest: usize,
    pub parts: Vec<Part>,
}

/// One instrument.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub sound: String,
    /// What happens on each step of the bar: `x` a note, `o` perhaps a softer one, `.` nothing. A short one goes round.
    pub beat: String,
    /// How likely an `o` is, and that the instrument is silent for a whole bar.
    #[serde(default)]
    pub chance: f32,
    #[serde(default)]
    pub silent: f32,
    pub plays: Notes,
    /// Octaves above the key.
    #[serde(default)]
    pub octave: i32,
    /// Decibels.
    pub gain: f32,
    /// From −1, left, to 1.
    #[serde(default)]
    pub side: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum Notes {
    /// All notes of the chord at once.
    Chord,
    /// Its lowest note.
    Root,
    /// A tune that wanders over so many steps of the scale and rests on notes of the chord.
    Tune(i32),
    /// The key, whatever the chord is: drums.
    Key,
}

/// A note that has to be played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note<'a> {
    pub sound: &'a str,
    /// MIDI number.
    pub pitch: i32,
    pub gain: f32,
    pub side: f32,
    /// Seconds from now.
    pub delay: f64,
    /// Seconds until the player lets go of it, or `None` if it rings as long as it can.
    pub holds: Option<f32>,
}

/// Plays one mood at a time.
pub struct Composer {
    rng: Rng,
    step: usize,
    /// When the next step is due, or `None` before the first one.
    next: Option<f64>,
    /// Where each tune is, in steps of the scale, and which instruments are silent in this bar.
    tunes: Vec<i32>,
    silent: Vec<bool>,
}

impl Composer {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed, "music"),
            step: 0,
            next: None,
            tunes: Vec::with_capacity(16),
            silent: Vec::with_capacity(16),
        }
    }

    /// Begins another score after so many seconds.
    pub fn change(&mut self, now: f64, pause: f64) {
        self.next = Some(now + pause);
        self.step = 0;
        self.tunes.clear();
    }

    /// Orders every note that is due soon.
    pub fn play<'a>(&mut self, now: f64, score: &'a Score, mut order: impl FnMut(Note<'a>)) {
        let mut next = self.next.unwrap_or(now + 0.1);
        // After a long stop, such as a hidden page, the music goes on from here and does not catch up.
        if next < now - 0.1 {
            next = now + 0.05;
        }
        while next < now + AHEAD {
            self.step(score, next - now, &mut order);
            next += f64::from(score.step);
        }
        self.next = Some(next);
    }

    fn step<'a>(&mut self, score: &'a Score, delay: f64, order: &mut impl FnMut(Note<'a>)) {
        let bars = score.chords.len() + score.rest;
        let (bar, step) = ((self.step / score.bar) % bars, self.step % score.bar);
        self.step += 1;
        let Some(chord) = score.chords.get(bar) else { return };
        let rng = &mut self.rng;
        self.tunes.resize(score.parts.len(), 0);
        if step == 0 {
            self.silent.clear();
            self.silent
                .extend(score.parts.iter().map(|part| rng.chance(part.silent)));
        }
        for (index, part) in score.parts.iter().enumerate() {
            let beat = part.beat.as_bytes();
            let sign = beat[step % beat.len()];
            let is_played = sign == b'x' || (sign == b'o' && rng.chance(part.chance));
            if self.silent[index] || !is_played {
                continue;
            }
            let late = f64::from(rng.range(0.0, LATE));
            let softer = if sign == b'o' { -4.0 } else { 0.0 };
            // A chord ends with its bar, or it would sound into the next one, where it does not belong. The players let go when that one is
            // ordered.
            let bar = (score.bar - step) as f32 * score.step - AHEAD as f32 - LATE;
            let holds = matches!(part.plays, Notes::Chord).then_some(bar.max(0.0));
            let mut play = |semitones: i32, side: f32, rng: &mut Rng| {
                order(Note {
                    sound: &part.sound,
                    pitch: score.key + 12 * part.octave + semitones,
                    gain: decibel(part.gain + softer + rng.range(-2.0, 1.0)),
                    side,
                    delay: (delay + late).max(0.0),
                    holds,
                });
            };
            match part.plays {
                Notes::Key => play(0, part.side, rng),
                Notes::Root => play(chord[0], part.side, rng),
                Notes::Chord => {
                    let last = (chord.len() - 1).max(1) as f32;
                    for (place, semitones) in chord.iter().enumerate() {
                        play(*semitones, part.side + 0.6 * (place as f32 / last - 0.5), rng);
                    }
                }
                Notes::Tune(range) => {
                    let tune = &mut self.tunes[index];
                    *tune = wander(*tune, range, &score.scale, chord, step == 0, rng);
                    play(semitones(*tune, &score.scale), part.side, rng);
                }
            }
        }
    }
}

/// Semitones of a step of the scale, which goes on in the next octave.
fn semitones(step: i32, scale: &[i32]) -> i32 {
    let count = scale.len() as i32;
    12 * step.div_euclid(count) + scale[step.rem_euclid(count) as usize]
}

/// The next step of a tune: mostly a neighbour, sometimes a small leap, never out of its range.
fn wander(step: i32, range: i32, scale: &[i32], chord: &[i32], is_strong: bool, rng: &mut Rng) -> i32 {
    let leap = [-2, -1, -1, 1, 1, 2, 3, -3][rng.below(8)];
    let mut next = step + leap;
    if !(0..=range).contains(&next) {
        next = step - leap;
    }
    let next = next.clamp(0, range);
    let fits = |step: i32| {
        chord
            .iter()
            .any(|note| (note - semitones(step, scale)).rem_euclid(12) == 0)
    };
    if !is_strong || fits(next) {
        return next;
    }
    // The nearest note of the chord.
    (1..=range)
        .flat_map(|far| [next - far, next + far])
        .find(|step| (0..=range).contains(step) && fits(*step))
        .unwrap_or(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score() -> Score {
        let part = |sound: &str, beat: &str, plays| Part {
            sound: sound.into(),
            beat: beat.into(),
            chance: 0.5,
            silent: 0.0,
            plays,
            octave: 0,
            gain: 0.0,
            side: 0.0,
        };
        Score {
            wait: 0.0,
            step: 0.25,
            key: 50,
            scale: vec![0, 2, 3, 5, 7, 9, 10],
            bar: 8,
            chords: vec![vec![0, 7, 15], vec![5, 12, 21]],
            rest: 1,
            parts: vec![
                part("pad", "x.......", Notes::Chord),
                part("kalimba", "xoxo", Notes::Tune(9)),
            ],
        }
    }

    /// Everything that is played in so many seconds, with its time.
    fn listen(seconds: f64, frame: f64) -> Vec<(f64, i32, String)> {
        let score = score();
        let mut composer = Composer::new(1);
        let mut heard = Vec::new();
        let mut now = 0.0;
        while now < seconds {
            composer.play(now, &score, |note| {
                heard.push((now + note.delay, note.pitch, note.sound.to_owned()))
            });
            now += frame;
        }
        heard
    }

    #[test]
    fn notes_keep_their_time_whatever_the_frames_do() {
        let (even, slow) = (listen(12.0, 1.0 / 60.0), listen(12.0, 0.3));
        assert!(even.len() > 40);
        for (a, b) in even.iter().zip(&slow) {
            assert!((a.0 - b.0).abs() < 1e-6 && a.1 == b.1, "{a:?} {b:?}");
        }
        let gap = even.windows(2).map(|pair| pair[1].0 - pair[0].0).fold(0.0, f64::max);
        assert!(
            (2.0..2.6).contains(&gap),
            "one bar of silence after the chords, not {gap} s"
        );
    }

    #[test]
    fn a_chord_is_held_until_the_next_one_is_ordered() {
        let score = score();
        let mut composer = Composer::new(1);
        // When each note of a chord was ordered, when it begins, and until when it is held.
        let mut chords = Vec::new();
        for frame in 0..60 * 30 {
            let now = f64::from(frame) / 60.0;
            composer.play(now, &score, |note| {
                assert_eq!(note.holds.is_some(), note.sound == "pad");
                let begins = now + note.delay;
                chords.extend(note.holds.map(|holds| (now, begins, begins + f64::from(holds))));
            });
        }
        assert!(chords.len() > 15);
        // Three notes each, and every third bar is silent.
        for (index, pair) in chords.as_chunks::<3>().0.windows(2).enumerate() {
            for (last, next) in pair[0].iter().zip(pair[1]) {
                assert!(last.2 <= next.0, "{last:?} is in the way of {next:?}");
                assert!(
                    index % 2 == 1 || next.1 - last.2 < 0.4,
                    "{last:?} is too short for {next:?}"
                );
            }
        }
    }

    #[test]
    fn tunes_stay_in_the_scale_and_in_their_range() {
        let score = score();
        for (_, pitch, sound) in listen(120.0, 0.1) {
            assert!(score.scale.contains(&(pitch - score.key).rem_euclid(12)), "{pitch}");
            if sound == "kalimba" {
                assert!((0..=semitones(9, &score.scale)).contains(&(pitch - score.key)));
            }
        }
    }

    #[test]
    fn after_a_long_stop_the_music_does_not_catch_up() {
        let score = score();
        let mut composer = Composer::new(1);
        composer.play(0.0, &score, |_| ());
        let mut count = 0;
        composer.play(600.0, &score, |_| count += 1);
        assert!(count <= 8, "{count} notes at once");
    }
}
