//! The living forest: beds of wind, insects and water that never end and never come round again, air that rushes past the hero, and calls
//! of animals from places around the listener. It sounds different in every part of the forest and up in the trees, and it holds its
//! breath when an enemy is near.

use glam::Vec3;
use serde::Deserialize;
use ts_core::Rng;

use crate::synth::{decibel, smooth};
use crate::voices::Place;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forest {
    pub beds: Vec<Bed>,
    /// Seconds from one gust to the next.
    pub gusts: f32,
    pub stretch: Stretch,
    /// Metres from the hero to the nearest enemy at which the shy ones fall silent, and decibels that everything else loses then.
    pub shy_of: f32,
    pub held: f32,
    pub rush: Vec<Rush>,
    pub calls: Vec<Call>,
}

/// A bed is not one wave that goes round, because everybody would recognise it soon. It plays a stretch of a wave from anywhere in it, a
/// little faster or slower, and turns into the next stretch before anything of the first one comes back.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stretch {
    /// Shortest and longest one in seconds. None is longer than its wave.
    pub lasts: (f32, f32),
    /// Seconds in which one turns into the next.
    pub seam: f32,
    /// How much the pitch differs, in octaves.
    pub pitch: f32,
}

/// Always there, from one direction of the world.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    pub sound: String,
    /// Degrees around the vertical axis, metres away, and metres above the ear.
    pub toward: f32,
    pub far: f32,
    pub up: f32,
    /// Decibels that it loses between two gusts.
    pub sway: f32,
    /// Decibels.
    #[serde(default)]
    pub gain: f32,
    /// Heard only in the part of the forest with this name.
    #[serde(default)]
    pub home: Option<String>,
    /// Metres above the ground at which it begins to be heard and at which it is as loud as it can be. The other way round for what stays
    /// below.
    #[serde(default)]
    pub above: Option<(f32, f32)>,
    /// Falls silent when an enemy is near.
    #[serde(default)]
    pub is_shy: bool,
    /// Falls silent for ever when this quest is finished.
    #[serde(default)]
    pub until: Option<String>,
}

/// The hero's own speed, as it is heard while he flies or hangs on a vine. Several of them together sound brighter the faster it goes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rush {
    pub sound: String,
    /// Metres per second at which it begins, and at which it is loudest.
    pub from: f32,
    pub to: f32,
    /// Decibels between both: it grows evenly with the speed, as the ear hears it.
    pub span: f32,
}

/// Now and then, from somewhere around the listener.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub sound: String,
    /// Shortest and longest pause in seconds, distance and height above the ear in metres.
    pub every: (f32, f32),
    pub far: (f32, f32),
    pub up: (f32, f32),
    /// Lives in the part of the forest with this name.
    #[serde(default)]
    pub home: Option<String>,
    /// Only for a listener who is higher above the ground than so many metres, and lower.
    #[serde(default)]
    pub above: Option<(f32, f32)>,
    /// How likely it is that another one answers from somewhere else.
    #[serde(default)]
    pub answer: f32,
    /// Seconds before it dares to go on after an enemy was near. Water and wood do not care.
    #[serde(default)]
    pub shy: f32,
    /// Stays away until this quest is finished.
    #[serde(default)]
    pub after: Option<String>,
}

/// What the forest knows about the listener.
pub struct Listener<'a> {
    pub at: Vec3,
    /// Metres above the ground.
    pub height: f32,
    /// An enemy is near, and the shy ones are silent.
    pub is_watched: bool,
    /// Finds a part of the forest: its middle and its radius.
    pub home: &'a dyn Fn(&str) -> Option<(Vec3, f32)>,
    /// Whether the forest sounds as if this quest was finished.
    pub is_settled: &'a dyn Fn(&str) -> bool,
}

/// Seconds without a question after which nobody remembers when he wanted to call: the first moment, and after a long stop.
const FORGETS: f64 = 1.0;
/// Shortest and longest silence between two who begin to call.
const APART: (f32, f32) = (0.25, 1.1);
/// Seconds in which a bed falls silent and in which it comes back.
const HUSHES: f32 = 1.0;
const RETURNS: f32 = 4.5;
/// A part of the forest is heard up to so many times its radius, and as loudly as it can be up to the first number.
const EDGE: (f32, f32) = (0.7, 1.5);

/// Decides when and where something calls, and how loud every bed is.
pub struct Life {
    seed: u64,
    rng: Rng,
    /// When each call is due.
    next: Vec<f64>,
    /// When it was asked last.
    last: Option<f64>,
    /// Nobody begins to call before that.
    pause: f64,
    was_watched: bool,
    /// Loudness of each bed because of the place, the height and an enemy, from 0 to 1.
    presence: Vec<f32>,
    gusts: Vec<(f32, f32)>,
    gust: f64,
}

impl Life {
    pub fn new(forest: &Forest, seed: u64) -> Self {
        let mut rng = Rng::new(seed, "forest");
        let gusts = forest.beds.iter().map(|_| (rng.unit(), rng.unit())).collect();
        Self {
            seed,
            rng,
            next: vec![0.0; forest.calls.len()],
            last: None,
            pause: 0.0,
            was_watched: false,
            presence: vec![0.0; forest.beds.len()],
            gusts,
            gust: 0.0,
        }
    }

    /// Loudness and place of every bed at this moment. `set` gets its number.
    pub fn sway(
        &mut self,
        now: f64,
        passed: f32,
        forest: &Forest,
        listener: &Listener,
        mut set: impl FnMut(usize, f32, Place),
    ) {
        let mut share = ((now - self.gust) / f64::from(forest.gusts)) as f32;
        if !(0.0..1.0).contains(&share) {
            share = 0.0;
            self.gust = now;
            for gust in &mut self.gusts {
                *gust = (gust.1, self.rng.unit());
            }
        }
        let share = smooth(share);
        let held = decibel(forest.held);
        let states = self.gusts.iter().zip(&mut self.presence);
        for (index, (bed, ((from, to), presence))) in forest.beds.iter().zip(states).enumerate() {
            let strength = from + (to - from) * share;
            let goal = bed.presence(listener) * if listener.is_watched { held } else { 1.0 };
            *presence += (goal - *presence).clamp(-passed / HUSHES, passed / RETURNS);
            let level = *presence * decibel(bed.gain + bed.sway * (strength - 1.0));
            set(index, level, bed.place());
        }
    }

    /// Everything that calls now. `order` gets the call, its place, and the seconds until then.
    pub fn call<'a>(
        &mut self,
        now: f64,
        forest: &'a Forest,
        listener: &Listener,
        mut order: impl FnMut(&'a Call, Place, f64),
    ) {
        let is_new = self.last.is_none_or(|last| now - last > FORGETS);
        self.last = Some(now);
        if is_new {
            // Nobody begins to play at the same moment twice, so the animals never call in the same order as the last time.
            self.rng = Rng::new(self.seed ^ now.to_bits(), "calls");
        }
        let rng = &mut self.rng;
        if is_new {
            // Somebody calls soon, but not everybody at once.
            for (call, next) in forest.calls.iter().zip(&mut self.next) {
                *next = now + f64::from(rng.unit() * call.every.1);
            }
        }
        if self.was_watched && !listener.is_watched {
            for (call, next) in forest.calls.iter().zip(&mut self.next) {
                if call.shy > 0.0 {
                    *next = now + f64::from(call.shy * rng.range(0.7, 1.4) + rng.unit() * call.every.0);
                }
            }
        }
        self.was_watched = listener.is_watched;
        if now < self.pause {
            return;
        }
        // One at a time: whoever has been waiting longest. Who comes back after a quest is overdue, and is heard at once.
        let due = forest.calls.iter().zip(&mut self.next).filter(|(call, next)| {
            let is_silent = listener.is_watched && call.shy > 0.0;
            **next <= now && !is_silent && call.after.as_deref().is_none_or(listener.is_settled)
        });
        let Some((call, next)) = due.min_by(|a, b| a.1.total_cmp(b.1)) else {
            return;
        };
        *next = now + f64::from(rng.range(call.every.0, call.every.1));
        let is_here = call
            .above
            .is_none_or(|(low, high)| (low..high).contains(&listener.height));
        if !is_here {
            return;
        }
        let somewhere = |rng: &mut Rng| {
            let up = Vec3::Y * rng.range(call.up.0, call.up.1);
            match call.home.as_deref().map(listener.home) {
                // Not in this forest.
                Some(None) => None,
                Some(Some((center, radius))) => Some(center + rng.heading() * radius * rng.unit() + up),
                None => Some(listener.at + rng.heading() * rng.range(call.far.0, call.far.1) + up),
            }
        };
        let Some(place) = somewhere(rng) else { return };
        self.pause = now + f64::from(rng.range(APART.0, APART.1));
        order(call, Place::At(place), 0.0);
        if rng.chance(call.answer)
            && let Some(place) = somewhere(rng)
        {
            order(call, Place::At(place), f64::from(rng.range(1.2, 3.5)));
        }
    }
}

impl Rush {
    /// Loudness at a speed, from 0 to 1.
    pub fn gain(&self, speed: f32) -> f32 {
        let share = ((speed - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
        smooth(share * 8.0) * decibel(self.span * (share - 1.0))
    }
}

impl Bed {
    pub fn place(&self) -> Place {
        let turn = self.toward.to_radians();
        let way = Vec3::new(libm::sinf(turn), 0.0, -libm::cosf(turn)) * self.far;
        Place::Beyond(way + Vec3::Y * self.up)
    }

    /// How much of it is heard where the listener is.
    fn presence(&self, listener: &Listener) -> f32 {
        if self.is_shy && listener.is_watched || self.until.as_deref().is_some_and(listener.is_settled) {
            return 0.0;
        }
        let high = self
            .above
            .map_or(1.0, |(from, to)| smooth((listener.height - from) / (to - from)));
        let home = match self.home.as_deref().map(listener.home) {
            None => 1.0,
            Some(None) => 0.0,
            Some(Some((center, radius))) => {
                let far = (listener.at - center).with_y(0.0).length() / radius.max(1.0);
                1.0 - smooth((far - EDGE.0) / (EDGE.1 - EDGE.0))
            }
        };
        high * home
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forest() -> Forest {
        let call = |sound: &str, home: Option<&str>, shy| Call {
            sound: sound.into(),
            every: (2.0, 6.0),
            far: (10.0, 30.0),
            up: (2.0, 9.0),
            home: home.map(Into::into),
            above: None,
            answer: 0.3,
            shy,
            after: None,
        };
        let bed = |sound: &str| Bed {
            sound: sound.into(),
            toward: 90.0,
            far: 10.0,
            up: 4.0,
            sway: 9.0,
            gain: 0.0,
            home: None,
            above: None,
            is_shy: false,
            until: None,
        };
        Forest {
            beds: vec![
                bed("wind"),
                Bed {
                    is_shy: true,
                    ..bed("crickets")
                },
                Bed {
                    home: Some("swamp".into()),
                    ..bed("water")
                },
                Bed {
                    above: Some((4.0, 9.0)),
                    ..bed("crowns")
                },
                Bed {
                    above: Some((9.0, 4.0)),
                    ..bed("undergrowth")
                },
            ],
            gusts: 4.0,
            stretch: Stretch {
                lasts: (5.0, 8.0),
                seam: 1.0,
                pitch: 0.05,
            },
            shy_of: 20.0,
            held: -6.0,
            rush: Vec::new(),
            calls: vec![
                call("bird", None, 5.0),
                call("frog", Some("swamp"), 0.0),
                call("ghost", Some("nowhere"), 0.0),
                Call {
                    above: Some((6.0, 99.0)),
                    ..call("hawk", None, 5.0)
                },
            ],
        }
    }

    const EAR: Vec3 = Vec3::new(100.0, 5.0, 0.0);
    const SWAMP: Vec3 = Vec3::new(80.0, 0.0, 0.0);

    fn home(name: &str) -> Option<(Vec3, f32)> {
        (name == "swamp").then_some((SWAMP, 9.0))
    }

    fn listener(is_watched: bool) -> Listener<'static> {
        Listener {
            at: EAR,
            height: 2.0,
            is_watched,
            home: &home,
            is_settled: &|_| false,
        }
    }

    /// Who called when and where: from the first second on, for two minutes. `watched` says when an enemy is near.
    fn listen(first: f64, watched: impl Fn(f64) -> bool) -> Vec<(f64, String, Vec3)> {
        let forest = forest();
        let mut life = Life::new(&forest, 3);
        let mut heard = Vec::new();
        for frame in 0..60 * 120 {
            let now = first + f64::from(frame) / 60.0;
            life.call(now, &forest, &listener(watched(now - first)), |call, place, delay| {
                let Place::At(at) = place else { panic!("{place:?}") };
                heard.push((now + delay - first, call.sound.clone(), at));
            });
        }
        heard
    }

    #[test]
    fn animals_call_now_and_then_from_where_they_live() {
        let heard = listen(0.0, |_| false);
        let of = |name: &str| heard.iter().filter(|call| call.1 == name).cloned().collect::<Vec<_>>();
        let (birds, frogs) = (of("bird"), of("frog"));
        assert!((25..60).contains(&birds.len()), "{} birds in two minutes", birds.len());
        for (_, _, at) in &birds {
            assert!((9.9..32.0).contains(&at.distance(EAR)), "{at}");
        }
        assert!(birds.iter().any(|call| call.2.x < 90.0) && birds.iter().any(|call| call.2.x > 110.0));
        assert!(!frogs.is_empty() && frogs.iter().all(|call| call.2.with_y(0.0).distance(SWAMP) < 9.1));
        assert!(of("ghost").is_empty(), "nobody lives in a place that does not exist");
        assert!(of("hawk").is_empty(), "the hawk is only heard high up in the trees");
    }

    /// S2: when the clock of the output already ran while the game was loading, everybody called in the first frame.
    #[test]
    fn nobody_calls_together_with_others_at_the_beginning_or_after_a_stop() {
        let forest = forest();
        for first in [0.0, 3.0, 8.0, 20.0, 400.0] {
            let mut life = Life::new(&forest, 3);
            let mut begun = Vec::new();
            for frame in 0..60 * 30 {
                // After ten seconds the output stands still for a minute, but its clock does not.
                let now = first + f64::from(frame) / 60.0 + if frame > 600 { 60.0 } else { 0.0 };
                let mut count = 0;
                life.call(now, &forest, &listener(false), |_, _, delay| {
                    // An answer is a call of its own, later.
                    if delay == 0.0 {
                        count += 1;
                        begun.push(now);
                    }
                });
                assert!(count <= 1, "{count} calls at once, {first} s");
            }
            assert!(begun.windows(2).all(|pair| pair[1] - pair[0] > 0.2), "{begun:?}");
            let soon = begun.iter().filter(|now| **now < first + 5.0).count();
            assert!((1..=5).contains(&soon), "{soon} calls in the first five seconds");
        }
    }

    #[test]
    fn no_two_games_begin_with_the_same_calls() {
        let begin = |first: f64| -> Vec<String> {
            let mut heard = listen(first, |_| false);
            heard.truncate(12);
            heard.into_iter().map(|call| call.1).collect()
        };
        assert_eq!(begin(4.0), begin(4.0));
        assert_ne!(begin(4.0), begin(4.016));
    }

    #[test]
    fn birds_are_silent_near_an_enemy_and_come_back_one_by_one() {
        let heard = listen(0.0, |now| (10.0..70.0).contains(&now));
        let birds: Vec<f64> = heard
            .iter()
            .filter(|call| call.1 == "bird")
            .map(|call| call.0)
            .collect();
        // An answer that was on its way may still come.
        assert!(!birds.iter().any(|at| (14.0..73.0).contains(at)), "{birds:?}");
        assert!(birds.iter().any(|at| *at > 73.0));
        assert!(
            heard
                .iter()
                .any(|call| call.1 == "frog" && (20.0..70.0).contains(&call.0))
        );
        let first = birds.iter().copied().find(|at| *at > 70.0).expect("they come back");
        let others = heard.iter().filter(|call| (first..first + 0.2).contains(&call.0));
        assert_eq!(others.count(), 1, "nobody comes back together with it");
    }

    /// Loudness of every bed after so many seconds in this place.
    fn beds(listener: &Listener, seconds: f32) -> Vec<f32> {
        let forest = Forest { gusts: 1e9, ..forest() };
        let mut life = Life::new(&forest, 3);
        let mut levels = vec![0.0; forest.beds.len()];
        for frame in 0..(seconds * 60.0) as u32 {
            life.sway(
                f64::from(frame) / 60.0,
                1.0 / 60.0,
                &forest,
                listener,
                |index, level, _| levels[index] = level,
            );
        }
        levels
    }

    #[test]
    fn every_place_has_its_own_beds_and_the_shy_ones_fall_silent_near_an_enemy() {
        let mut at = listener(false);
        let below = beds(&at, 12.0);
        at.height = 12.0;
        let high = beds(&at, 12.0);
        assert!(
            below[0] > 0.0 && below[2] == 0.0,
            "far from the swamp nobody hears its water"
        );
        assert!(below[3] < 0.01 && below[4] > 0.3 && high[3] > 0.3 && high[4] < 0.01);
        at.at = SWAMP + Vec3::X * 3.0;
        assert!(beds(&at, 12.0)[2] > 0.3);
        at.is_watched = true;
        let watched = beds(&at, 12.0);
        assert_eq!(watched[1], 0.0, "crickets hold their breath");
        assert!(watched[0] > 0.1 && watched[2] > 0.1, "wind and water do not");
    }

    /// People of the village say that a bird has come back, or that a machine has stopped.
    #[test]
    fn a_finished_quest_brings_a_bird_back_at_once_and_stops_a_machine_for_ever() {
        let mut forest = forest();
        forest.calls[0].after = Some("birds".into());
        forest.beds[0].until = Some("machine".into());
        let after = |done: &'static str| Listener {
            is_settled: if done == "birds" {
                &|quest| quest == "birds"
            } else {
                &|quest| quest == "machine"
            },
            ..listener(false)
        };
        let mut life = Life::new(&forest, 3);
        let mut heard = Vec::new();
        for frame in 0..60 * 80 {
            let now = f64::from(frame) / 60.0;
            let listener = if now < 40.0 { listener(false) } else { after("birds") };
            life.call(now, &forest, &listener, |call, _, _| {
                if call.sound == forest.calls[0].sound {
                    heard.push(now);
                }
            });
        }
        assert!((40.0..42.0).contains(&heard[0]) && heard.len() > 4, "{heard:?}");
        let mut level = |listener: &Listener, seconds: u32| {
            let mut last = 0.0;
            for frame in 0..60 * seconds {
                life.sway(
                    80.0 + f64::from(frame) / 60.0,
                    1.0 / 60.0,
                    &forest,
                    listener,
                    |index, level, _| {
                        if index == 0 {
                            last = level;
                        }
                    },
                );
            }
            last
        };
        assert!(level(&listener(false), 12) > 0.1);
        assert_eq!(level(&after("machine"), 3), 0.0);
    }

    #[test]
    fn the_wind_comes_and_goes_without_steps() {
        let forest = forest();
        let mut life = Life::new(&forest, 3);
        let mut levels = Vec::new();
        for frame in 0..60 * 60 {
            life.sway(
                f64::from(frame) / 60.0,
                1.0 / 60.0,
                &forest,
                &listener(false),
                |index, level, place| {
                    assert!(matches!(place, Place::Beyond(way) if way.x > 9.9));
                    if index == 0 {
                        levels.push(level);
                    }
                },
            );
        }
        let steady = &levels[60 * 5..];
        let (low, high) = steady
            .iter()
            .fold((1.0_f32, 0.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(low > 0.35 && high <= 1.0 && high > 1.3 * low, "{low} to {high}");
        assert!(levels.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.03));
    }

    #[test]
    fn the_air_grows_evenly_with_the_speed() {
        let rush = Rush {
            sound: "air".into(),
            from: 4.0,
            to: 16.0,
            span: 24.0,
        };
        assert_eq!(rush.gain(4.0), 0.0);
        assert_eq!(rush.gain(16.0), 1.0);
        for speed in [7.0, 9.0, 11.0, 13.0] {
            let step = rush.gain(speed + 1.0) / rush.gain(speed);
            assert!((step - decibel(2.0)).abs() < 1e-3, "{speed}: {step}");
        }
    }
}
