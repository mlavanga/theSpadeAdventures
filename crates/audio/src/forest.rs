//! The living forest: beds of wind and insects that never end, air that rushes past the hero, and calls of animals from places around
//! the listener.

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
    pub rush: Vec<Rush>,
    pub calls: Vec<Call>,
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
}

/// The hero's own speed, as it is heard in a swing and in a fall. Several of them together sound brighter the faster it goes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rush {
    pub sound: String,
    /// Metres per second at which it begins, and at which it is loudest.
    pub from: f32,
    pub to: f32,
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
    /// How likely it is that another one answers from somewhere else.
    #[serde(default)]
    pub answer: f32,
    /// Seconds before it dares to go on after a fight. Water and wood do not care.
    #[serde(default)]
    pub shy: f32,
}

/// Decides when and where something calls.
pub struct Life {
    rng: Rng,
    /// When each call is due.
    next: Vec<f64>,
    gusts: Vec<(f32, f32)>,
    gust: f64,
}

impl Life {
    pub fn new(forest: &Forest, seed: u64) -> Self {
        let mut rng = Rng::new(seed, "forest");
        // Somebody calls soon after the beginning, but not everybody at once.
        let next = forest
            .calls
            .iter()
            .map(|call| f64::from(rng.unit() * call.every.1))
            .collect();
        let gusts = forest.beds.iter().map(|_| (rng.unit(), rng.unit())).collect();
        Self {
            rng,
            next,
            gusts,
            gust: 0.0,
        }
    }

    /// Loudness and place of every bed at this moment. `set` gets its number.
    pub fn sway(&mut self, now: f64, forest: &Forest, mut set: impl FnMut(usize, f32, Place)) {
        let mut share = ((now - self.gust) / f64::from(forest.gusts)) as f32;
        if !(0.0..1.0).contains(&share) {
            share = 0.0;
            self.gust = now;
            for gust in &mut self.gusts {
                *gust = (gust.1, self.rng.unit());
            }
        }
        let share = smooth(share);
        for (index, (bed, (from, to))) in forest.beds.iter().zip(&self.gusts).enumerate() {
            let strength = from + (to - from) * share;
            set(index, decibel(bed.sway * (strength - 1.0)), bed.place());
        }
    }

    /// Everything that calls now. `home` finds a part of the forest by its name. `order` gets the call, its place, and the seconds
    /// until then.
    pub fn call<'a>(
        &mut self,
        now: f64,
        forest: &'a Forest,
        ear: Vec3,
        is_fight: bool,
        home: impl Fn(&str) -> Option<(Vec3, f32)>,
        mut order: impl FnMut(&'a Call, Place, f64),
    ) {
        for (call, next) in forest.calls.iter().zip(&mut self.next) {
            let rng = &mut self.rng;
            if is_fight && call.shy > 0.0 {
                *next = next.max(now + f64::from(call.shy * rng.range(0.7, 1.4)));
            }
            if *next > now {
                continue;
            }
            // After a long stop nobody catches up.
            *next = now + f64::from(rng.range(call.every.0, call.every.1));
            let somewhere = |rng: &mut Rng| {
                let up = Vec3::Y * rng.range(call.up.0, call.up.1);
                match call.home.as_deref().map(&home) {
                    // Not in this forest.
                    Some(None) => None,
                    Some(Some((center, radius))) => Some(center + rng.heading() * radius * rng.unit() + up),
                    None => Some(ear + rng.heading() * rng.range(call.far.0, call.far.1) + up),
                }
            };
            if let Some(place) = somewhere(rng) {
                order(call, Place::At(place), 0.0);
                if rng.chance(call.answer)
                    && let Some(place) = somewhere(rng)
                {
                    order(call, Place::At(place), f64::from(rng.range(1.2, 3.5)));
                }
            }
        }
    }
}

impl Rush {
    /// Loudness at a speed, from 0 to 1.
    pub fn gain(&self, speed: f32) -> f32 {
        let share = ((speed - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
        share * share.sqrt()
    }
}

impl Bed {
    pub fn place(&self) -> Place {
        let turn = self.toward.to_radians();
        let way = Vec3::new(libm::sinf(turn), 0.0, -libm::cosf(turn)) * self.far;
        Place::Beyond(way + Vec3::Y * self.up)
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
            answer: 0.3,
            shy,
        };
        Forest {
            beds: vec![Bed {
                sound: "wind".into(),
                toward: 90.0,
                far: 10.0,
                up: 4.0,
                sway: 9.0,
            }],
            gusts: 4.0,
            rush: Vec::new(),
            calls: vec![
                call("bird", None, 5.0),
                call("frog", Some("swamp"), 0.0),
                call("ghost", Some("nowhere"), 0.0),
            ],
        }
    }

    const EAR: Vec3 = Vec3::new(100.0, 5.0, 0.0);
    const SWAMP: Vec3 = Vec3::new(80.0, 0.0, 0.0);

    fn listen(is_fight: bool) -> Vec<(f64, String, Vec3)> {
        let forest = forest();
        let mut life = Life::new(&forest, 3);
        let mut heard = Vec::new();
        for frame in 0..60 * 120 {
            let now = f64::from(frame) / 60.0;
            let home = |name: &str| (name == "swamp").then_some((SWAMP, 9.0));
            life.call(now, &forest, EAR, is_fight, home, |call, place, delay| {
                let Place::At(at) = place else { panic!("{place:?}") };
                heard.push((now + delay, call.sound.clone(), at));
            });
        }
        heard
    }

    #[test]
    fn animals_call_now_and_then_from_where_they_live() {
        let heard = listen(false);
        let of = |name: &str| heard.iter().filter(|call| call.1 == name).cloned().collect::<Vec<_>>();
        let (birds, frogs) = (of("bird"), of("frog"));
        assert!((25..60).contains(&birds.len()), "{} birds in two minutes", birds.len());
        for (_, _, at) in &birds {
            assert!((9.9..32.0).contains(&at.distance(EAR)), "{at}");
        }
        assert!(birds.iter().any(|call| call.2.x < 90.0) && birds.iter().any(|call| call.2.x > 110.0));
        assert!(!frogs.is_empty() && frogs.iter().all(|call| call.2.with_y(0.0).distance(SWAMP) < 9.1));
        assert!(of("ghost").is_empty(), "nobody lives in a place that does not exist");
    }

    #[test]
    fn birds_are_silent_during_a_fight() {
        let heard = listen(true);
        assert!(heard.iter().all(|call| call.1 != "bird"));
        assert!(heard.iter().any(|call| call.1 == "frog"));
    }

    #[test]
    fn the_wind_comes_and_goes_without_steps() {
        let forest = forest();
        let mut life = Life::new(&forest, 3);
        let mut levels = Vec::new();
        for frame in 0..60 * 60 {
            life.sway(f64::from(frame) / 60.0, &forest, |_, level, place| {
                assert!(matches!(place, Place::Beyond(way) if way.x > 9.9));
                levels.push(level);
            });
        }
        let (low, high) = levels
            .iter()
            .fold((1.0_f32, 0.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(low > 0.35 && high <= 1.0 && high > 1.3 * low, "{low} to {high}");
        assert!(levels.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.03));
    }
}
