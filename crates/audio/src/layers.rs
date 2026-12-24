//! Kinds of layers that a sound is made of. `assets/data/audio.ron` puts them together.
//!
//! Every layer adds to what is there already. Frequencies are in hertz, times in seconds. A list of frequencies is a way: the sound
//! moves along its points, evenly spread over its length. `at` says when the layer begins, `gain` how loud it is beside the others.

use std::f32::consts::PI;

use serde::Deserialize;
use ts_core::Rng;

use crate::synth::{BLOCK, Drift, Filter, Noise, Phase, Pink, Ramp, Shape, Turn, along, smooth};

#[derive(Clone, Debug, Deserialize)]
pub enum Layer {
    /// Wind, breath, cloth, blows, water: noise through a filter.
    Air(Air),
    /// Something struck: wood, metal, stone, strings, bells.
    Strike(Strike),
    /// A lasting note with overtones: drums, pads, flutes, deep booms.
    Tone(Tone),
    /// Many small noises at random times: leaves, gravel, crackling.
    Grains(Grains),
    /// Many small bubbles at random times: water.
    Drops(Drops),
    /// Pulses through a mouth: roars, growls, frogs, motors, creaking wood.
    Throat(Throat),
    /// Whistled syllables: birds, insects.
    Song(Song),
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub enum Pass {
    Low,
    #[default]
    Band,
    High,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Air {
    pub at: f32,
    pub gain: f32,
    pub shape: Shape,
    pub hz: Vec<f32>,
    /// Frequency divided by the width of the band.
    pub q: f32,
    pub pass: Pass,
    /// Softer than white noise.
    pub is_soft: bool,
    /// How much of the loudness comes and goes by chance, and how often in a second.
    pub flutter: (f32, f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Strike {
    pub at: f32,
    pub gain: f32,
    pub hz: f32,
    /// What rings: factor of the frequency, loudness, and seconds until it is gone.
    pub rings: Vec<(f32, f32, f32)>,
    /// Seconds of contact. A hard blow is short and bright, a soft one long and dull.
    pub contact: f32,
    /// Struck so many times, so many seconds apart.
    pub times: (u32, f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tone {
    pub at: f32,
    pub gain: f32,
    pub shape: Shape,
    pub hz: Vec<f32>,
    /// Loudness of the overtones, beginning with the note itself.
    pub overtones: Vec<f32>,
    /// Depth as a share of the frequency, and how often in a second.
    pub vibrato: (f32, f32),
    /// So many players, and how far apart they are tuned, as a share of the frequency.
    pub choir: (u32, f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grains {
    pub at: f32,
    pub gain: f32,
    pub count: u32,
    /// Seconds in which they begin. More than 1 for `early` lets most of them begin at the start.
    pub over: f32,
    pub early: f32,
    /// Shortest and longest, lowest and highest.
    pub each: (f32, f32),
    pub hz: (f32, f32),
    pub q: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Drops {
    pub at: f32,
    pub gain: f32,
    pub count: u32,
    pub over: f32,
    pub early: f32,
    pub each: (f32, f32),
    pub hz: (f32, f32),
    /// How far the pitch of a bubble climbs, as a share of its frequency.
    pub climb: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Throat {
    pub at: f32,
    pub gain: f32,
    pub shape: Shape,
    pub hz: Vec<f32>,
    /// Resonances: way of the frequency, sharpness, loudness.
    pub mouth: Vec<(Vec<f32>, f32, f32)>,
    /// From 0, a clear voice, to 1, a growl.
    pub rough: f32,
    /// Share of breath in it.
    pub breath: f32,
    pub flutter: (f32, f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Song {
    pub at: f32,
    pub gain: f32,
    /// Way of the pitch, seconds, silence afterwards, loudness.
    pub notes: Vec<(Vec<f32>, f32, f32, f32)>,
    /// The notes are sung so many times, and how much longer they take each time, as a factor.
    pub times: (u32, f32),
    /// Loudness of the second and third overtone.
    pub overtones: (f32, f32),
    /// A fast tremble: depth as a share of the loudness, and how often in a second.
    pub tremble: (f32, f32),
    /// How much every note differs from what is written, as a share.
    pub free: f32,
}

const SHORT: Shape = Shape(0.004, 0.0, 0.15);

impl Default for Air {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            shape: SHORT,
            hz: vec![1000.0],
            q: 0.8,
            pass: Pass::Band,
            is_soft: false,
            flutter: (0.0, 10.0),
        }
    }
}

impl Default for Strike {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            hz: 400.0,
            rings: vec![(1.0, 1.0, 0.2)],
            contact: 0.001,
            times: (1, 0.1),
        }
    }
}

impl Default for Tone {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            shape: SHORT,
            hz: vec![220.0],
            overtones: vec![1.0],
            vibrato: (0.0, 5.0),
            choir: (1, 0.0),
        }
    }
}

impl Default for Grains {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            count: 12,
            over: 0.2,
            early: 1.5,
            each: (0.003, 0.01),
            hz: (1500.0, 6000.0),
            q: 1.0,
        }
    }
}

impl Default for Drops {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            count: 8,
            over: 0.3,
            early: 1.5,
            each: (0.02, 0.08),
            hz: (500.0, 2200.0),
            climb: 0.4,
        }
    }
}

impl Default for Throat {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            shape: SHORT,
            hz: vec![110.0],
            mouth: vec![(vec![600.0], 5.0, 1.0)],
            rough: 0.2,
            breath: 0.2,
            flutter: (0.0, 10.0),
        }
    }
}

impl Default for Song {
    fn default() -> Self {
        Self {
            at: 0.0,
            gain: 1.0,
            notes: vec![(vec![2500.0], 0.2, 0.1, 1.0)],
            times: (1, 1.0),
            overtones: (0.05, 0.015),
            tremble: (0.0, 30.0),
            free: 0.04,
        }
    }
}

impl Layer {
    /// Adds the layer to a sound with `rate` samples a second. Whatever does not fit into `out` is left away. `loose` is how much
    /// this performance may differ from the others in pitch, length and loudness, as a share.
    pub fn play(&self, out: &mut [f32], rate: f32, loose: f32, rng: &mut Rng) {
        let mut vary = |much: f32| libm::exp2f(rng.range(-1.0, 1.0) * loose * much);
        let hand = Hand {
            rate,
            pitch: vary(1.0),
            length: vary(1.5),
            gain: vary(2.5),
        };
        match self {
            Self::Air(layer) => layer.play(out, &hand, rng),
            Self::Strike(layer) => layer.play(out, &hand, loose, rng),
            Self::Tone(layer) => layer.play(out, &hand, rng),
            Self::Grains(layer) => layer.play(out, &hand, rng),
            Self::Drops(layer) => layer.play(out, &hand, rng),
            Self::Throat(layer) => layer.play(out, &hand, rng),
            Self::Song(layer) => layer.play(out, &hand, rng),
        }
    }

    /// Seconds from the start of the sound to the end of this layer, at its longest.
    pub fn end(&self) -> f32 {
        match self {
            Self::Air(layer) => layer.at + layer.shape.seconds(),
            Self::Strike(layer) => {
                let longest = layer.rings.iter().map(|ring| ring.2).fold(0.0, f32::max);
                layer.at + layer.times.0.saturating_sub(1) as f32 * layer.times.1 + longest
            }
            Self::Tone(layer) => layer.at + layer.shape.seconds(),
            Self::Grains(layer) => layer.at + layer.over + layer.each.1,
            Self::Drops(layer) => layer.at + layer.over + layer.each.1,
            Self::Throat(layer) => layer.at + layer.shape.seconds(),
            Self::Song(layer) => {
                let once: f32 = layer.notes.iter().map(|note| note.1 + note.2).sum();
                let rounds = (0..layer.times.0).map(|round| libm::powf(layer.times.1, round as f32));
                layer.at + once * rounds.sum::<f32>() * (1.0 + layer.free)
            }
        }
    }
}

/// How one performance differs from what is written.
struct Hand {
    rate: f32,
    pitch: f32,
    length: f32,
    gain: f32,
}

impl Hand {
    /// The part of the sound that begins at `at` and lasts `seconds`.
    fn part<'a>(&self, out: &'a mut [f32], at: f32, seconds: f32) -> &'a mut [f32] {
        let from = ((at * self.rate) as usize).min(out.len());
        let count = (seconds * self.rate) as usize;
        let to = (from + count).min(out.len());
        &mut out[from..to]
    }
}

/// Loudness by chance: `flutter` in seconds and shares.
struct Flutter {
    drift: Drift,
    depth: f32,
    step: f32,
}

impl Flutter {
    fn new((depth, often): (f32, f32), rate: f32, rng: &mut Rng) -> Self {
        Self {
            drift: Drift::new(rng),
            depth,
            step: often * BLOCK as f32 / rate,
        }
    }

    fn next(&mut self) -> f32 {
        if self.depth > 0.0 {
            1.0 - self.depth * self.drift.next(self.step)
        } else {
            1.0
        }
    }
}

impl Air {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        let Shape(rise, stay, fade) = self.shape;
        let shape = Shape(rise, stay * hand.length, fade * hand.length);
        let out = hand.part(out, self.at, shape.seconds());
        let length = out.len() as f32;
        let mut noise = Noise::new(rng);
        let mut pink = Pink::default();
        let mut filter = Filter::default();
        let mut flutter = Flutter::new(self.flutter, hand.rate, rng);
        let mut ramp = Ramp::default();
        for (index, part) in out.chunks_mut(BLOCK).enumerate() {
            let done = (index * BLOCK) as f32;
            let hz = along(&self.hz, done / length) * hand.pitch;
            filter.tune(hz, self.q, hand.rate);
            // A narrow band lets less through. This makes all of them about as loud as a note of the same gain.
            let width = match self.pass {
                Pass::Band => 1.6 * hz / self.q.max(0.1),
                Pass::Low => 1.1 * hz,
                Pass::High => 0.5 * hand.rate - hz,
            };
            let even = if self.is_soft {
                1.0
            } else {
                (0.5 * hand.rate / width).clamp(1.0, 400.0).sqrt()
            };
            let level = shape.level((done + BLOCK as f32) / hand.rate);
            ramp.aim(self.gain * hand.gain * level * flutter.next() * even);
            for value in part {
                let white = noise.next();
                let raw = if self.is_soft { pink.run(white) } else { white };
                let split = filter.run(raw);
                let heard = match self.pass {
                    Pass::Low => split.low,
                    Pass::Band => split.band,
                    Pass::High => split.high,
                };
                *value += ramp.next() * heard;
            }
        }
    }
}

impl Strike {
    fn play(&self, out: &mut [f32], hand: &Hand, loose: f32, rng: &mut Rng) {
        for time in 0..self.times.0 {
            let is_first = time == 0;
            let late = time as f32 * self.times.1 * if is_first { 1.0 } else { 1.0 + 0.1 * (rng.unit() - 0.5) };
            let force = hand.gain * self.gain * if is_first { 1.0 } else { rng.range(0.75, 1.0) };
            let contact = ((self.contact * hand.rate) as usize).max(1);
            for &(factor, gain, seconds) in &self.rings {
                // Every place that is hit sounds a little different: some rings are stronger than others.
                let gain = gain * force * (1.0 + 4.0 * loose * rng.range(-1.0, 1.0)).max(0.1);
                let hz = self.hz * hand.pitch * factor * (1.0 + 0.1 * loose * rng.range(-1.0, 1.0));
                if hz > 0.45 * hand.rate {
                    continue;
                }
                let turn = 2.0 * PI * hz / hand.rate;
                let fade = libm::expf(-6.9 / (seconds * hand.length * hand.rate));
                let (first, second) = (2.0 * fade * libm::cosf(turn), -fade * fade);
                let push = gain * libm::sinf(turn) / contact as f32;
                let (mut one, mut two) = (0.0, 0.0);
                let part = hand.part(out, self.at + late, seconds * hand.length);
                for (index, value) in part.iter_mut().enumerate() {
                    let blow = if index < contact {
                        push * (1.0 - libm::cosf(2.0 * PI * (index as f32 + 0.5) / contact as f32))
                    } else {
                        0.0
                    };
                    let next = first * one + second * two + blow;
                    two = one;
                    one = next;
                    *value += next;
                }
            }
        }
    }
}

impl Tone {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        let Shape(rise, stay, fade) = self.shape;
        let shape = Shape(rise, stay * hand.length, fade * hand.length);
        let out = hand.part(out, self.at, shape.seconds());
        let length = out.len() as f32;
        let players = self.choir.0.max(1);
        // What is higher than the wave can hold would come back as a wrong note.
        let highest = self.hz.iter().fold(0.0, |a: f32, b| a.max(*b)) * hand.pitch * 1.1 / hand.rate;
        let fits = |(index, _): &(usize, &f32)| highest * (*index + 1) as f32 <= 0.5;
        // A single note begins at rest, without a jump. Many players never begin together.
        let overtones = self.overtones.iter().enumerate().take_while(fits);
        let turn = Turn::new(overtones.map(|(_, gain)| (*gain, if players > 1 { rng.unit() } else { 0.0 })));
        for player in 0..players {
            // Spread evenly around the note, then a little by chance.
            let place = (player as f32 + 0.5) / players as f32 * 2.0 - 1.0;
            let tuned = hand.pitch * (1.0 + self.choir.1 * (place + 0.3 * rng.range(-1.0, 1.0)));
            let mut drift = Drift::new(rng);
            let mut wave = Phase::at(rng.unit());
            let mut phase = Phase::at(if players > 1 { rng.unit() } else { 0.0 });
            let mut ramp = Ramp::default();
            for (index, part) in out.chunks_mut(BLOCK).enumerate() {
                let done = (index * BLOCK) as f32;
                let seconds = done / hand.rate;
                wave.go(self.vibrato.1 * BLOCK as f32 / hand.rate);
                let bend = 1.0 + self.vibrato.0 * wave.sine() * smooth(seconds / 0.4);
                let sway = 1.0 + 0.3 * self.choir.1 * (drift.next(1.5 * BLOCK as f32 / hand.rate) - 0.5);
                let step = along(&self.hz, done / length) * tuned * bend * sway / hand.rate;
                let level = shape.level(seconds + BLOCK as f32 / hand.rate);
                ramp.aim(self.gain * hand.gain * level / (players as f32).sqrt());
                for value in part {
                    phase.go(step);
                    *value += ramp.next() * turn.read(phase);
                }
            }
        }
    }
}

/// Begins, length and pitch of one of many small events.
struct Speck {
    at: f32,
    seconds: f32,
    hz: f32,
    gain: f32,
}

fn speck(over: f32, early: f32, each: (f32, f32), hz: (f32, f32), rng: &mut Rng) -> Speck {
    let between = |(low, high): (f32, f32), share: f32| low * libm::powf(high / low, share);
    let loud = rng.unit();
    Speck {
        at: over * libm::powf(rng.unit(), early.max(0.1)),
        seconds: between(each, rng.unit()),
        hz: between(hz, rng.unit()),
        // Most are soft, few are loud.
        gain: 0.15 + 0.85 * loud * loud,
    }
}

impl Grains {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        for _ in 0..self.count {
            let speck = speck(self.over * hand.length, self.early, self.each, self.hz, rng);
            let mut noise = Noise::new(rng);
            let mut filter = Filter::default();
            let hz = speck.hz * hand.pitch;
            filter.tune(hz, self.q, hand.rate);
            let even = (0.3 * hand.rate * self.q.max(0.1) / hz).clamp(1.0, 100.0).sqrt();
            let gain = self.gain * hand.gain * speck.gain * even;
            let part = hand.part(out, self.at + speck.at, speck.seconds);
            let length = part.len() as f32;
            for (index, value) in part.iter_mut().enumerate() {
                let share = index as f32 / length;
                // Up at once and down in a curve that ends at rest.
                let level = (share * 12.0).min(1.0) * (1.0 - share) * (1.0 - share);
                *value += gain * level * filter.run(noise.next()).band;
            }
        }
    }
}

impl Drops {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        for _ in 0..self.count {
            let speck = speck(self.over * hand.length, self.early, self.each, self.hz, rng);
            let gain = self.gain * hand.gain * speck.gain;
            let part = hand.part(out, self.at + speck.at, speck.seconds);
            let length = part.len() as f32;
            let mut phase = Phase::default();
            for (index, value) in part.iter_mut().enumerate() {
                let share = index as f32 / length;
                phase.go(speck.hz * hand.pitch * (1.0 + self.climb * share * share) / hand.rate);
                let level = (share * 20.0).min(1.0) * (1.0 - share) * (1.0 - share) * (1.0 - share);
                *value += gain * level * phase.sine();
            }
        }
    }
}

impl Throat {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        let Shape(rise, stay, fade) = self.shape;
        let shape = Shape(rise, stay * hand.length, fade * hand.length);
        let out = hand.part(out, self.at, shape.seconds());
        let length = out.len() as f32;
        let mut noise = Noise::new(rng);
        let mut flutter = Flutter::new(self.flutter, hand.rate, rng);
        let mut mouth = vec![Filter::default(); self.mouth.len()];
        let mut ramp = Ramp::default();
        let (mut phase, mut force, mut odd, mut uneven) = (0.0_f32, 1.0_f32, false, 1.0_f32);
        for (index, part) in out.chunks_mut(BLOCK).enumerate() {
            let done = (index * BLOCK) as f32;
            let share = done / length;
            for (filter, (hz, q, _)) in mouth.iter_mut().zip(&self.mouth) {
                filter.tune(along(hz, share) * hand.pitch, *q, hand.rate);
            }
            let step = along(&self.hz, share) * hand.pitch / hand.rate;
            let level = shape.level((done + BLOCK as f32) / hand.rate);
            ramp.aim(self.gain * hand.gain * level * flutter.next());
            for value in part {
                phase += step * uneven;
                if phase >= 1.0 {
                    phase -= 1.0;
                    // No two pulses of a rough voice are alike, and every other one is weaker.
                    odd = !odd;
                    force = 1.0 - self.rough * (0.35 * f32::from(u8::from(odd)) + 0.45 * noise.next().abs());
                    uneven = 1.0 + 0.16 * self.rough * noise.next();
                }
                // The voice opens slowly and closes at once. This is the change of its flow, which is what carries through the air.
                let pulse = if phase < 0.7 {
                    let open = phase / 0.7;
                    open * (2.0 - 3.2 * open)
                } else {
                    let shut = (1.0 - phase) / 0.3;
                    -1.2 * shut * shut * shut * shut
                };
                let voice = 1.6 * force * pulse;
                let breath = noise.next() * (0.35 + force * (1.0 - phase));
                let raw = voice * (1.0 - self.breath) + breath * self.breath;
                let mut sum = 0.0;
                for (filter, (_, _, gain)) in mouth.iter_mut().zip(&self.mouth) {
                    sum += gain * filter.run(raw).band;
                }
                *value += ramp.next() * sum;
            }
        }
    }
}

impl Song {
    fn play(&self, out: &mut [f32], hand: &Hand, rng: &mut Rng) {
        let mut at = self.at;
        for round in 0..self.times.0 {
            let slower = libm::powf(self.times.1, round as f32);
            for (way, seconds, pause, gain) in &self.notes {
                let mut free = || 1.0 + self.free * rng.range(-1.0, 1.0);
                let (pitch, length, gain) = (hand.pitch * free(), seconds * slower * free(), gain * free());
                let part = hand.part(out, at, length);
                let count = part.len() as f32;
                let mut tones = [Phase::default(); 3];
                let gains = [1.0, self.overtones.0, self.overtones.1];
                let mut tremble = Phase::default();
                for (index, part) in part.chunks_mut(BLOCK).enumerate() {
                    let begin = (index * BLOCK) as f32;
                    let step = along(way, begin / count) * pitch / hand.rate;
                    let mut sum = [0.0; BLOCK];
                    for (index, (tone, gain)) in tones.iter_mut().zip(gains).enumerate() {
                        let step = step * (index + 1) as f32;
                        if step < 0.45 {
                            tone.add(step, gain, &mut sum);
                        }
                    }
                    for (offset, (value, tone)) in part.iter_mut().zip(sum).enumerate() {
                        let share = (begin + offset as f32) / count;
                        tremble.go(self.tremble.1 / hand.rate);
                        // Opens quickly and closes slowly, like a beak.
                        let open = smooth(share * 5.0) * smooth((1.0 - share) * 2.2);
                        let shake = 1.0 - self.tremble.0 * (0.5 + 0.5 * tremble.sine());
                        *value += self.gain * hand.gain * gain * open * shake * tone;
                    }
                }
                at += length + pause * slower;
            }
        }
    }
}
