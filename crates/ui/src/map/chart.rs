//! Which point of the world lies on which pixel of the map.

use bevy::math::{Vec2, Vec3, vec2};

use super::style::Style;

/// The land is a square around the origin of the world. North, which is −Z, is up, and east, which is X, is right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chart {
    /// Side of the land in metres.
    pub metres: f32,
    /// Side of the picture and its empty rim around the land, in pixels.
    pub side: f32,
    pub rim: f32,
}

impl Chart {
    pub fn new(metres: f32, style: &Style) -> Self {
        Self {
            metres,
            side: style.side as f32,
            rim: style.rim,
        }
    }

    /// Pixels of a metre.
    pub fn scale(&self) -> f32 {
        (self.side - 2.0 * self.rim) / self.metres
    }

    /// Middle of the compass and the room around it, in pixels: in the corner, where there are only mountains.
    pub fn compass(&self) -> (Vec2, f32) {
        let room = (0.1 * self.side).min(64.0);
        (vec2(self.side - self.rim - room, self.rim + room), room)
    }

    pub fn pixel(&self, at: Vec3) -> Vec2 {
        vec2(at.x, at.z) * self.scale() + 0.5 * self.side
    }

    /// The same as a share of the picture, however large it is shown.
    pub fn share(&self, at: Vec3) -> Vec2 {
        self.pixel(at) / self.side
    }

    /// x and z of the world at a pixel. Outside of the land it is the nearest point of it.
    pub fn land(&self, pixel: Vec2) -> Vec2 {
        let most = Vec2::splat(0.5 * self.metres);
        ((pixel - 0.5 * self.side) / self.scale()).clamp(-most, most)
    }
}
