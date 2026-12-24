//! Views without a hero to follow: the flight of the title, and the place where the heroes are chosen. Both are found once, when the
//! forest is known.

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;
use ts_collision::{Nearby, Solids};
use ts_contracts::Realm;

#[derive(Deserialize, Clone, Debug)]
pub struct FlightTuning {
    pub radii: Vec<f32>,
    pub apart: f32,
    pub height: f32,
    pub speed: f32,
    pub inwards: f32,
    pub look: f32,
    pub free: f32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct StandTuning {
    pub height: f32,
    pub free: f32,
    pub farthest: f32,
}

#[derive(Resource)]
pub struct Scenes {
    pub flight: Flight,
    pub stand: Transform,
}

impl Scenes {
    pub fn new(realm: &Realm, flight: &FlightTuning, stand: &StandTuning) -> Self {
        let start = realm.places.start;
        Self {
            flight: Flight::around(&realm.solids, start, flight),
            stand: stand_near(&realm.solids, start, realm.places.start_yaw, stand),
        }
    }
}

/// A closed curve, smooth enough to fly along it slowly.
pub struct Flight {
    corners: Vec<Vec3>,
    length: f32,
    middle: Vec3,
    inwards: f32,
}

/// Corners of the curve. Two of them are closer to each other than the thinnest trunk is wide, with the room beside it.
const CORNERS: usize = 64;
/// Places on the curve where it is checked.
const CHECKS: usize = CORNERS * 6;

impl Flight {
    pub fn around(solids: &Solids, start: Vec3, tuning: &FlightTuning) -> Self {
        let mut nearby = Nearby::default();
        let flights = tuning.radii.iter().map(|radius| {
            let flight = Self::with_radius(solids, start, *radius, tuning);
            let faults = (
                flight.collisions(solids, &mut nearby),
                flight.blind(solids, &mut nearby, tuning.free),
            );
            (flight, faults)
        });
        // The one with the best view of all that lead through nothing solid. The first ones are the most beautiful.
        let best = flights.min_by_key(|(_, faults)| *faults);
        best.map_or_else(|| Self::with_radius(solids, start, 1.0, tuning), |(flight, _)| flight)
    }

    /// A circle that gives way to the trunks: outwards to those that stand inside of it, inwards to the others. So it never gets
    /// caught between two sides of the same trunk.
    fn with_radius(solids: &Solids, start: Vec3, radius: f32, tuning: &FlightTuning) -> Self {
        let level = |x: f32, z: f32| solids.ground(x, z) + tuning.height;
        let trunks: Vec<_> = solids
            .capsules()
            .iter()
            .filter_map(|trunk| {
                let line = trunk.segment;
                let is_high = line.a.y.max(line.b.y) + trunk.radius > start.y + tuning.height - 3.0;
                let is_low = line.a.y.min(line.b.y) - trunk.radius < start.y + tuning.height + 3.0;
                // Where it is at the height of the flight
                let share = ((start.y + tuning.height - line.a.y) / (line.b.y - line.a.y)).clamp(0.0, 1.0);
                let share = if share.is_finite() { share } else { 0.5 };
                let middle = line.a.lerp(line.b, share);
                let away = (middle - start).with_y(0.0).length();
                let side = if away < radius { 1.0 } else { -1.0 };
                let is_near = away < radius * 2.0 + trunk.radius + 8.0;
                (is_high && is_low && is_near).then_some((middle, trunk.radius + tuning.apart, side))
            })
            .collect();
        let spoke = |corner: usize| {
            let (sin, cos) = (corner as f32 / CORNERS as f32 * TAU).sin_cos();
            Vec3::new(sin, 0.0, cos)
        };
        let mut away = [radius; CORNERS];
        for round in 0..120 {
            let before = away;
            for (corner, away) in away.iter_mut().enumerate() {
                let (left, right) = (before[(corner + CORNERS - 1) % CORNERS], before[(corner + 1) % CORNERS]);
                let smooth = 0.5 * *away + 0.25 * (left + right);
                *away = smooth + 0.04 * (radius - smooth);
                // The last rounds only make room.
                let force = if round < 100 { 0.5 } else { 1.0 };
                let place = start + spoke(corner) * *away;
                for (middle, room, side) in &trunks {
                    let missing = room - (place - *middle).with_y(0.0).length();
                    if missing > 0.0 {
                        *away = (*away + side * force * missing).max(1.0);
                    }
                }
            }
        }
        let corners: Vec<Vec3> = (0..CORNERS)
            .map(|corner| {
                let place = start + spoke(corner) * away[corner];
                place.with_y(level(place.x, place.z))
            })
            .collect();
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let length = sides.map(|(one, next)| one.distance(*next)).sum();
        Self {
            corners,
            length,
            middle: start + Vec3::Y * tuning.look,
            inwards: tuning.inwards,
        }
    }

    /// How often the curve leads through something.
    pub fn collisions(&self, solids: &Solids, nearby: &mut Nearby) -> usize {
        let place = |check: usize| self.place(check as f32 / CHECKS as f32 * CORNERS as f32).0;
        (0..CHECKS)
            .filter(|check| {
                solids
                    .cast(nearby, place(*check), place(check + 1) - place(*check), 0.3)
                    .is_some()
            })
            .count()
    }

    /// How often something stands in the middle of the picture, closer than so many metres.
    pub fn blind(&self, solids: &Solids, nearby: &mut Nearby, free: f32) -> usize {
        (0..CHECKS)
            .filter(|check| {
                let view = self.view(*check as f32 / CHECKS as f32 * CORNERS as f32);
                solids
                    .cast(nearby, view.translation, view.forward() * free, 0.3)
                    .is_some()
            })
            .count()
    }

    /// The view after so many metres.
    pub fn at(&self, way: f32) -> Transform {
        self.view(way / self.length * CORNERS as f32)
    }

    fn view(&self, at: f32) -> Transform {
        let (place, ahead) = self.place(at);
        let inwards = (self.middle - place).normalize_or_zero() * self.inwards;
        let looks = ahead.normalize_or(Vec3::NEG_Z) * (1.0 - self.inwards) + inwards;
        Transform::from_translation(place).looking_to(looks, Vec3::Y)
    }

    /// Place and direction on a uniform cubic B-spline. It passes the corners closely and has no kink anywhere.
    fn place(&self, at: f32) -> (Vec3, Vec3) {
        let at = at.rem_euclid(CORNERS as f32);
        let first = at as usize;
        let t = at - first as f32;
        let corner = |offset: usize| self.corners[(first + CORNERS + offset - 1) % CORNERS];
        let [a, b, c, d] = [corner(0), corner(1), corner(2), corner(3)];
        let (t2, t3) = (t * t, t * t * t);
        let place = a * (1.0 - 3.0 * t + 3.0 * t2 - t3)
            + b * (4.0 - 6.0 * t2 + 3.0 * t3)
            + c * (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3)
            + d * t3;
        let ahead = a * (2.0 * t - 1.0 - t2) + b * (3.0 * t2 - 4.0 * t) + c * (1.0 + 2.0 * t - 3.0 * t2) + d * t2;
        (place / 6.0, ahead)
    }
}

/// Finds a level place near the start with free ground ahead, and of those the one with the widest view.
fn stand_near(solids: &Solids, start: Vec3, start_yaw: f32, tuning: &StandTuning) -> Transform {
    const HEADINGS: usize = 24;
    const WIDEST: f32 = 30.0;
    let mut nearby = Nearby::default();
    let mut best: Option<(f32, Transform)> = None;
    let rings = (1..)
        .map(|ring| ring as f32 * 2.0)
        .take_while(|away| *away <= tuning.farthest);
    for away in rings {
        for spoke in 0..HEADINGS {
            let spoke = Vec3::from(Dir3::NEG_Z.rotate_y_by(spoke as f32 / HEADINGS as f32 * TAU));
            let place = start + spoke * away;
            let ground = solids.ground(place.x, place.z);
            let eye = place.with_y(ground + tuning.height);
            for heading in 0..HEADINGS {
                let ahead = Vec3::from(Dir3::NEG_Z.rotate_y_by(heading as f32 / HEADINGS as f32 * TAU));
                let aside = Vec3::new(-ahead.z, 0.0, ahead.x);
                // How uneven the ground is where the heroes stand and around them.
                let steps = (0..=(tuning.free * 2.0) as u32).map(|step| place + ahead * (step as f32 * 0.5));
                let uneven = steps
                    .flat_map(|step| [step - aside, step, step + aside])
                    .map(|step| (solids.ground(step.x, step.z) - ground).abs())
                    .fold(0.0, f32::max);
                if uneven > 0.35 || solids.cast(&mut nearby, eye, ahead * tuning.free, 1.0).is_some() {
                    continue;
                }
                let view = solids.probe(&mut nearby, eye, ahead * WIDEST, 0.3);
                let score = view / WIDEST - uneven * 1.5 - away / tuning.farthest * 0.3;
                if best.as_ref().is_none_or(|(highest, _)| score > *highest) {
                    let stand = Transform::from_translation(eye).looking_to(ahead, Vec3::Y);
                    best = Some((score, stand));
                }
            }
        }
    }
    let at_start = || {
        let eye = start.with_y(solids.ground(start.x, start.z) + tuning.height);
        Transform::from_translation(eye).with_rotation(Quat::from_rotation_y(start_yaw))
    };
    best.map_or_else(at_start, |(_, stand)| stand)
}

trait RotateY {
    fn rotate_y_by(self, angle: f32) -> Dir3;
}

impl RotateY for Dir3 {
    fn rotate_y_by(self, angle: f32) -> Dir3 {
        Quat::from_rotation_y(angle) * self
    }
}
