//! Enemies between the camera and the hero. A trunk stays behind, so the camera goes around it or comes closer. Enemies come along
//! wherever the hero goes: the camera looks over them. No engine in here but its mathematics.

use bevy::prelude::*;
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Crowd {
    pub chest: f32,
    pub room: f32,
    pub spare: f32,
    pub steepest: f32,
    pub up: f32,
    pub down: f32,
}

/// An enemy as it is shown in this frame: an upright capsule, like everybody who moves.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    /// Its axis from bottom to top
    pub core: [Vec3; 2],
    pub radius: f32,
    /// Over the ground and relative to the hero
    pub velocity: Vec3,
}

/// Where the camera looks at the hero from.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// What it has to see
    pub chest: Vec3,
    /// From there to the camera, over the ground: direction and distance
    pub way: Vec3,
    pub far: f32,
}

impl Foe {
    /// The pitches from which it hides the hero, with so much room around its body.
    fn hides(&self, view: &View, room: f32) -> Option<(f32, f32)> {
        let [low, high] = self.core.map(|end| end - view.chest);
        let (ahead, apart) = (low.dot(view.way), low.with_y(0.0).length());
        // Whoever touches the hero leaves less room, but one side is always open.
        let reach = (self.radius + room).min(0.9 * apart);
        // Half as wide as its body where the view passes, and nothing if it passes beside it.
        let half = reach * reach - (apart * apart - ahead * ahead);
        if half <= 0.0 || ahead <= 0.0 || ahead > view.far + reach {
            return None;
        }
        let around = |up: f32| (half.sqrt() / up.hypot(ahead)).min(1.0).asin();
        Some((low.y.atan2(ahead) - around(low.y), high.y.atan2(ahead) + around(high.y)))
    }

    fn after(mut self, seconds: f32) -> Self {
        self.core = self.core.map(|end| end + self.velocity * seconds);
        self
    }
}

/// How far the camera has to look down at least to see the hero over everybody, if `pitch` is not enough. Whoever will be out of the
/// way `soon` does not matter, so nobody who only runs past moves the camera.
pub fn over(foes: &[Foe], view: &View, pitch: f32, room: f32, soon: f32) -> f32 {
    let hides = |foe: &Foe| {
        let (now, then) = (foe.hides(view, room)?, foe.after(soon).hides(view, room)?);
        // In the way now and then, and high enough for the one who comes closer.
        Some((now.0.max(then.0), now.1.max(then.1)))
    };
    let mut pitch = pitch;
    // Over the head of the one there may be another one.
    for _ in foes {
        let in_the_way = foes
            .iter()
            .filter_map(hides)
            .filter(|(low, high)| (*low..*high).contains(&pitch));
        let higher = in_the_way.map(|(_, high)| high).fold(pitch, f32::max);
        if higher == pitch {
            break;
        }
        pitch = higher;
    }
    pitch
}
