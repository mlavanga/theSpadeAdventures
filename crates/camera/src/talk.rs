//! The view of a conversation: over the shoulder of the hero, at whoever talks to him.

use bevy::prelude::*;
use serde::Deserialize;
use ts_collision::{Nearby, Solids};

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct TalkTuning {
    pub behind: f32,
    pub beside: f32,
    pub height: f32,
    pub face: f32,
    pub above: f32,
    pub radius: f32,
}

/// Beside the hero, on the side where the camera has been until now, unless something solid stands there. With his back to a trunk it comes
/// farther round, until it stands right beside him. Both stand still while they talk, so this is asked once.
pub fn over_the_shoulder(solids: &Solids, hero: Vec3, person: Vec3, before: Vec3, tuning: &TalkTuning) -> Transform {
    /// Another place has to offer this much more to be better: the other side, and every step farther round, in radians.
    const BETTER: f32 = 0.15;
    const STEPS: [f32; 4] = [0.0, 0.3, 0.6, 0.9];
    /// From the face of the speaker so far towards the hero it looks: both belong into the picture.
    const BETWEEN: f32 = 0.2;
    let mut nearby = Nearby::default();
    let ahead = (person - hero).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let face = person + Vec3::Y * tuning.face;
    let from = hero + Vec3::Y * tuning.height;
    let usual = if (before - hero).dot(right) < 0.0 { -1.0 } else { 1.0 };
    let (angle, length) = (tuning.beside.atan2(tuning.behind), tuning.beside.hypot(tuning.behind));
    let places = STEPS
        .into_iter()
        .flat_map(|step| [(usual, step, 0.0), (-usual, step, BETTER)]);
    let mut best = (f32::NEG_INFINITY, from);
    for (side, step, worse) in places {
        let (sin, cos) = (angle + step).sin_cos();
        let way = (right * (side * sin) - ahead * cos) * length;
        let room = solids.probe(&mut nearby, from, way, tuning.radius) / length;
        let mut eye = from + way * room;
        eye.y = eye.y.max(solids.ground(eye.x, eye.z) + tuning.radius);
        // What stands between the camera and the face is worse than too little room.
        let sees = solids.probe(&mut nearby, eye, face - eye, 0.05) / face.distance(eye);
        let worth = room + 2.0 * sees - worse - 0.5 * BETTER * step;
        if worth > best.0 {
            best = (worth, eye);
        }
    }
    let eye = best.1;
    let up = |way: Vec3| way.y.atan2(way.with_y(0.0).length());
    let way = face.lerp(from.with_y(face.y), BETWEEN) - eye;
    let pitch = up(face - eye) - tuning.above.to_radians();
    Transform::from_translation(eye).with_rotation(Quat::from_euler(EulerRot::YXZ, (-way.x).atan2(-way.z), pitch, 0.0))
}
