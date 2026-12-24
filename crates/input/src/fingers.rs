//! What every finger on a touch screen does (`docs/design/touch-and-android.md`, section 1). It gets its job where it goes down and keeps it
//! until it lifts: a button of the display, the stick for running, or the view. A finger that lifts at once was a tap, a click on the world.
//!
//! Here is neither a screen nor a browser. [`super::mapper`] says what lies under a finger that goes down and acts on what comes of it.
//! Lengths are logical pixels, times are milliseconds. What the thumb and what the other hand do is independent of each other, so the next
//! job is one more [`Job`].

use bevy::prelude::Vec2;
use serde::Deserialize;
use ts_core::Control;

/// From `assets/data/camera.ron`, which explains the numbers.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct TouchTuning {
    pub beside: f32,
    pub stick_zone: Vec2,
    pub stick_out: f32,
    pub stick_reach: f32,
    pub stick_dead: f32,
    pub tap_travel: f32,
    pub tap_time: f64,
    pub radians_per_pixel: f32,
    pub ghost: (f32, f64),
}

/// What lies under a finger that goes down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Under {
    /// A button that does what the key of this control does
    Pad(Control),
    /// Something else of the interface, which sees to its fingers by itself
    Interface,
    World,
}

/// What comes of a finger that goes down, moves or lifts.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Touched {
    /// The key of this control goes down.
    pub press: Option<Control>,
    /// A click on the world
    pub tap: Option<Vec2>,
    /// The view turns by this way, as if a mouse had gone it.
    pub turn: Vec2,
    /// Natural logarithm of the magnification
    pub zoom: f32,
}

/// More than this many at once are a sleeve, or a browser that forgets to say what has lifted.
const MOST: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    /// Nothing, until it lifts: the interface has it, or it went down while the game stood still.
    Rest,
    Pad(Control),
    /// Leads the hero. The middle of the stick, as soon as it is out
    Stick(Option<Vec2>),
    View,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    job: Job,
    /// Where and when it went down
    from: Vec2,
    since: f64,
    at: Vec2,
    /// It has gone too far for a tap.
    has_strayed: bool,
}

impl Finger {
    fn turns(&self, now: f64, tuning: &TouchTuning) -> bool {
        match self.job {
            Job::View => self.has_strayed || now - self.since > tuning.tap_time,
            // A thumb that holds a button trembles, however long it holds it.
            Job::Pad(_) => self.has_strayed,
            Job::Rest | Job::Stick(_) => false,
        }
    }
}

/// All fingers that are on the screen, in the order in which they went down.
#[derive(Default, Debug)]
pub struct Hand {
    fingers: Vec<Finger>,
}

impl Hand {
    /// `size` is that of the whole screen.
    pub fn down(&mut self, id: u64, at: Vec2, now: f64, under: Under, size: Vec2, tuning: &TouchTuning) -> Touched {
        // Nobody has said that it lifted in between.
        self.lose(id);
        if self.fingers.len() == MOST {
            self.fingers.remove(0);
        }
        let zone = tuning.stick_zone * size;
        let job = match under {
            Under::Pad(control) => Job::Pad(control),
            Under::Interface => Job::Rest,
            Under::World if at.x < zone.x && at.y >= zone.y => Job::Stick(None),
            Under::World => Job::View,
        };
        self.fingers.push(Finger {
            id,
            job,
            from: at,
            since: now,
            at,
            has_strayed: false,
        });
        let press = match job {
            Job::Pad(control) => Some(control),
            _ => None,
        };
        Touched {
            press,
            ..Touched::default()
        }
    }

    pub fn moved(&mut self, id: u64, at: Vec2, now: f64, tuning: &TouchTuning) -> Touched {
        let Some(index) = self.fingers.iter().position(|finger| finger.id == id) else {
            return Touched::default();
        };
        let finger = &mut self.fingers[index];
        let mut before = finger.at;
        let has_turned = finger.turns(now, tuning);
        let strays = !finger.has_strayed && at.distance(finger.from) >= tuning.tap_travel;
        finger.at = at;
        finger.has_strayed |= strays;
        if !has_turned {
            // What it has gone as a tap that it might have been does not count, or the view would leap now.
            before = finger.from + (at - finger.from).clamp_length_max(tuning.tap_travel);
        }
        let finger = *finger;
        match finger.job {
            Job::Rest => Touched::default(),
            Job::Stick(_) => {
                self.pull_stick(index, tuning);
                Touched::default()
            }
            Job::Pad(_) if finger.has_strayed => Touched {
                turn: at - before,
                ..Touched::default()
            },
            Job::Pad(_) => Touched::default(),
            Job::View => {
                if strays {
                    // Whoever pinches holds one finger still now and then. That one is no tap either.
                    let others = self.fingers.iter_mut().filter(|other| other.job == Job::View);
                    others.for_each(|other| other.has_strayed = true);
                }
                self.look(index, before, now, tuning)
            }
        }
    }

    pub fn up(&mut self, id: u64, at: Vec2, now: f64, tuning: &TouchTuning) -> Touched {
        let mut touched = self.moved(id, at, now, tuning);
        if let Some(finger) = self.take(id) {
            let is_on_the_world = matches!(finger.job, Job::Stick(_) | Job::View);
            let is_tap = is_on_the_world && !finger.has_strayed && now - finger.since <= tuning.tap_time;
            touched.tap = is_tap.then_some(finger.from);
        }
        touched
    }

    /// The system has taken it away. That is no tap.
    pub fn lose(&mut self, id: u64) {
        self.take(id);
    }

    /// No finger is on the screen any more, whatever anybody has said.
    pub fn clear(&mut self) {
        self.fingers.clear();
    }

    /// Those that are on the screen now do nothing until they have lifted.
    pub fn rest(&mut self) {
        self.fingers.iter_mut().for_each(|finger| finger.job = Job::Rest);
    }

    /// Where the stick leads: to the right and ahead, at most 1 long.
    pub fn go(&self, tuning: &TouchTuning) -> Vec2 {
        let Some([middle, thumb]) = self.stick() else {
            return Vec2::ZERO;
        };
        let way = (thumb - middle) / tuning.stick_reach;
        let share = (way.length() - tuning.stick_dead) / (1.0 - tuning.stick_dead);
        // Down is positive on a screen.
        way.normalize_or_zero() * share.clamp(0.0, 1.0) * Vec2::new(1.0, -1.0)
    }

    /// The middle of the stick, and where the thumb is.
    pub fn stick(&self) -> Option<[Vec2; 2]> {
        self.fingers.iter().find_map(|finger| match finger.job {
            Job::Stick(Some(middle)) => Some([middle, finger.at]),
            _ => None,
        })
    }

    /// The buttons that are held, each one once.
    pub fn pads(&self) -> impl Iterator<Item = Control> {
        let fingers = self.fingers.iter().enumerate();
        fingers.filter_map(|(index, finger)| match finger.job {
            Job::Pad(control) => {
                let is_first = self.fingers[..index].iter().all(|other| other.job != finger.job);
                is_first.then_some(control)
            }
            _ => None,
        })
    }

    fn take(&mut self, id: u64) -> Option<Finger> {
        let index = self.fingers.iter().position(|finger| finger.id == id)?;
        Some(self.fingers.remove(index))
    }

    fn pull_stick(&mut self, index: usize, tuning: &TouchTuning) {
        let Finger { job, from, at, .. } = self.fingers[index];
        let Job::Stick(out) = job else { return };
        if out.is_none() {
            if at.distance(from) < tuning.stick_out {
                return;
            }
            // Only one finger leads the hero, the one that came last.
            for other in &mut self.fingers {
                if matches!(other.job, Job::Stick(Some(_))) {
                    other.job = Job::Rest;
                }
            }
        }
        // The middle follows, so that turning round is quick.
        let way = at - out.unwrap_or(from);
        let middle = at - way.clamp_length_max(tuning.stick_reach);
        self.fingers[index].job = Job::Stick(Some(middle));
    }

    /// One finger turns the view. The first two turn it together, by half of the way of each, and their distance is the zoom.
    fn look(&self, index: usize, before: Vec2, now: f64, tuning: &TouchTuning) -> Touched {
        let at = self.fingers[index].at;
        let looks = |finger: &Finger| finger.job == Job::View && finger.turns(now, tuning);
        let mut looking = (0..self.fingers.len()).filter(|other| looks(&self.fingers[*other]));
        let other = match (looking.next(), looking.next()) {
            (Some(one), Some(two)) if one == index => two,
            (Some(one), Some(two)) if two == index => one,
            (Some(one), None) if one == index => {
                let turn = at - before;
                return Touched {
                    turn,
                    ..Touched::default()
                };
            }
            // It may still be a tap, or it is the third one, which rests until one of the others lifts.
            _ => return Touched::default(),
        };
        // Two fingertips are never closer than that.
        let distance = |place: Vec2| place.distance(self.fingers[other].at).max(1.0);
        Touched {
            turn: 0.5 * (at - before),
            zoom: (distance(at) / distance(before)).ln(),
            ..Touched::default()
        }
    }
}

/// Where fingers have been lately. After a touch many a browser or window system moves the mouse there, which nobody has touched.
#[derive(Default, Debug)]
pub struct Traces([Option<(u64, Vec2, f64)>; 4]);

impl Traces {
    pub fn leave(&mut self, id: u64, at: Vec2, now: f64) {
        // Instead of the last one of the same finger, or else of the oldest one
        let age = |trace: &Option<(u64, Vec2, f64)>| match trace {
            Some((finger, ..)) if *finger == id => f64::INFINITY,
            Some((.., when)) => now - when,
            None => f64::MAX,
        };
        if let Some(trace) = self.0.iter_mut().max_by(|one, other| age(one).total_cmp(&age(other))) {
            *trace = Some((id, at, now));
        }
    }

    pub fn is_near(&self, place: Vec2, now: f64, tuning: &TouchTuning) -> bool {
        let (near, soon) = tuning.ghost;
        let mut traces = self.0.iter().flatten();
        traces.any(|(_, at, when)| now - when < soon && at.distance(place) < near)
    }
}

#[cfg(test)]
mod tests;
