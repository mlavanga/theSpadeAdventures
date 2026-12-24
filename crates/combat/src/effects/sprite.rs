//! The only thing that effects are made of: rectangles in the world with a shape on them.

use bevy::prelude::*;

/// What `sprites.wesl` paints. The numbers are the same there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Shape {
    Glow = 0,
    /// Thin light that is brightest at its upper end.
    Streak = 1,
    /// Wide and soft inside, or thin if its seed is 1 or more.
    Ring = 2,
    /// Dust, spray or smoke.
    Puff = 3,
    Leaf = 4,
    Splinter = 5,
    Drop = 6,
    /// The light behind a blade. Age: how far it has swept. Seed: half of its arc in radians.
    Slash = 7,
    Lightning = 8,
    Arrow = 9,
    /// A round slice of the water serpent. Age: metres of the body per half height. Seed: where it is along the body.
    Serpent = 10,
    SerpentHead = 11,
    /// Glowing cracks in the ground.
    Cracks = 12,
    Thorn = 13,
    /// A plate of bark.
    Plate = 14,
    /// A glint with four points.
    Star = 15,
    /// A circle of signs on the ground.
    Circle = 16,
    Rope = 17,
    /// A sphere of light made of hexagons.
    Shell = 18,
    /// A ball of water.
    Orb = 19,
    /// Marks of three claws.
    Claws = 20,
    /// Beams around a centre.
    Rays = 21,
    /// A piece of a front that runs over the ground, bright at its foot.
    Front = 22,
    /// A soft vertical column.
    Pillar = 23,
    /// A flash with uneven points, where something is hit.
    Flash = 24,
    /// A ribbon of flowing water. Seed: where it is along the ribbon.
    Stream = 25,
    /// A jaguar in the middle of a leap to the right, drawn with light. Its width is 1.8 times its height.
    Jaguar = 26,
    /// Light that flows through wood. Age: seconds. Seed: where it is along the vein.
    Vein = 27,
}

impl Shape {
    pub const ALL: [Self; 28] = [
        Self::Glow,
        Self::Streak,
        Self::Ring,
        Self::Puff,
        Self::Leaf,
        Self::Splinter,
        Self::Drop,
        Self::Slash,
        Self::Lightning,
        Self::Arrow,
        Self::Serpent,
        Self::SerpentHead,
        Self::Cracks,
        Self::Thorn,
        Self::Plate,
        Self::Star,
        Self::Circle,
        Self::Rope,
        Self::Shell,
        Self::Orb,
        Self::Claws,
        Self::Rays,
        Self::Front,
        Self::Pillar,
        Self::Flash,
        Self::Stream,
        Self::Jaguar,
        Self::Vein,
    ];
}

/// Colour of light that is added, and how much of what is behind it is covered: 0 for pure light, 1 for solid things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ink {
    pub light: Vec3,
    pub cover: f32,
}

impl Ink {
    /// Pure light. Values above 1 shine.
    pub const fn light(red: f32, green: f32, blue: f32) -> Self {
        Self {
            light: Vec3::new(red, green, blue),
            cover: 0.0,
        }
    }

    /// Something solid of this colour.
    pub const fn solid(red: f32, green: f32, blue: f32) -> Self {
        Self {
            light: Vec3::new(red, green, blue),
            cover: 1.0,
        }
    }

    /// The same, a share as strong.
    pub fn at(self, share: f32) -> Self {
        Self {
            light: self.light * share,
            cover: self.cover * share,
        }
    }

    pub fn mix(self, other: Self, share: f32) -> Self {
        Self {
            light: self.light.lerp(other.light, share),
            cover: self.cover + (other.cover - self.cover) * share,
        }
    }
}

/// As the graphics card reads it: place and shape, half width and age, half height and seed, colour and cover.
pub(crate) type Sprite = [[f32; 4]; 4];

/// The sprites of this frame, and the eye that sees them.
#[derive(Resource, Debug)]
pub(crate) struct Canvas {
    pub sprites: Vec<Sprite>,
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Clock for whatever turns or flickers. It stands still with the game.
    pub now: f32,
}

impl Default for Canvas {
    fn default() -> Self {
        let sprites = Vec::with_capacity(Self::MOST);
        Self {
            sprites,
            eye: Vec3::ZERO,
            right: Vec3::X,
            up: Vec3::Y,
            now: 0.0,
        }
    }
}

impl Canvas {
    /// More are not drawn. This is about five times as many as a busy fight needs.
    const MOST: usize = 4096;
    /// Farthest effect in metres.
    const SIGHT: f32 = 90.0;

    pub fn begin(&mut self, eye: &Transform, step: f32) {
        self.sprites.clear();
        (self.eye, self.right, self.up) = (eye.translation, eye.right().into(), eye.up().into());
        self.now = (self.now + step) % 3600.0;
    }

    /// Draws a rectangle that lies in the world: `right` and `up` are half of its width and height.
    pub fn plane(&mut self, shape: Shape, at: Vec3, right: Vec3, up: Vec3, age: f32, seed: f32, ink: Ink) {
        let is_visible = ink.light.max_element() * (1.0 + ink.cover) > 0.004 || ink.cover > 0.01;
        if !is_visible || self.sprites.len() >= Self::MOST || at.distance_squared(self.eye) > Self::SIGHT * Self::SIGHT
        {
            return;
        }
        self.sprites.push([
            at.extend(f32::from(shape as u8)).to_array(),
            right.extend(age).to_array(),
            up.extend(seed).to_array(),
            ink.light.extend(ink.cover).to_array(),
        ]);
    }

    /// At the same height, but farther from the eye. Light around a body is drawn there, or else it would cover the body.
    pub fn behind(&self, at: Vec3, by: f32) -> Vec3 {
        at + (at - self.eye).with_y(0.0).normalize_or_zero() * by
    }

    /// Turns something flat until the eye sees a little of its surface at least. From its edge it would only be a dotted line.
    pub fn open(&self, at: Vec3, right: Vec3, up: Vec3) -> (Vec3, Vec3) {
        /// Sine of the smallest angle between the surface and the look
        const LEAST: f32 = 0.15;
        let normal = right.cross(up).normalize_or(Vec3::Y);
        let look = (at - self.eye).normalize_or(Vec3::NEG_Z);
        let seen = normal.dot(look);
        if seen.abs() >= LEAST {
            return (right, up);
        }
        let missing = (libm::asinf(LEAST) - libm::asinf(seen.abs())).copysign(seen);
        let turn = Quat::from_axis_angle(normal.cross(look).normalize_or(self.right), missing);
        (turn * right, turn * up)
    }

    /// Draws something that always faces the eye, turned by some radians.
    pub fn facing(&mut self, shape: Shape, at: Vec3, size: Vec2, turn: f32, age: f32, seed: f32, ink: Ink) {
        let (sin, cos) = (libm::sinf(turn), libm::cosf(turn));
        let right = (self.right * cos + self.up * sin) * size.x;
        let up = (self.up * cos - self.right * sin) * size.y;
        self.plane(shape, at, right, up, age, seed, ink);
    }

    /// Draws a round slice of something long that runs along `along`. Many of them close together look like a tube from all sides.
    pub fn slice(&mut self, shape: Shape, at: Vec3, along: Vec3, size: Vec2, seed: f32, ink: Ink) {
        let look = (at - self.eye).normalize_or(Vec3::NEG_Z);
        // The direction as the eye sees it. It is short if the tube comes straight towards the eye.
        let seen = along - look * along.dot(look);
        let up = seen.normalize_or(self.up);
        let stretch = size.y / seen.length().max(0.2);
        self.plane(shape, at, look.cross(up) * size.x, up * size.y, stretch, seed, ink);
    }

    /// Draws something long from one place to another, as wide as twice `width`.
    pub fn line(&mut self, shape: Shape, from: Vec3, to: Vec3, width: f32, age: f32, seed: f32, ink: Ink) {
        let (middle, up) = (from.midpoint(to), 0.5 * (to - from));
        let right = up.cross(self.eye - middle).normalize_or(self.right) * width;
        self.plane(shape, middle, right, up, age, seed, ink);
    }

    /// Far ones first, so that near ones cover them.
    pub fn sort(&mut self) {
        let eye = self.eye;
        let far = |[at, ..]: &Sprite| Vec3::new(at[0], at[1], at[2]).distance_squared(eye);
        self.sprites.sort_unstable_by(|a, b| far(b).total_cmp(&far(a)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_of_a_blade_is_never_seen_from_its_edge() {
        let mut canvas = Canvas::default();
        // As a hammer comes down on somebody ahead, along the negative z axis
        let (right, up) = (Vec3::new(2.0, -1.8, 0.0), Vec3::new(0.0, 0.8, -2.6));
        for degrees in 0..360 {
            for height in [-1.0, 0.0, 1.5, 4.0] {
                let (sin, cos) = libm::sincosf((degrees as f32).to_radians());
                canvas.eye = Vec3::new(5.0 * sin, height, 5.0 * cos);
                let (wide, deep) = canvas.open(Vec3::ZERO, right, up);
                let seen = wide.cross(deep).normalize().dot(canvas.eye.normalize());
                assert!(seen.abs() > 0.14, "{seen} from {}", canvas.eye);
                let sizes = [wide.length() - right.length(), deep.length() - up.length()];
                assert!(sizes.iter().all(|change| change.abs() < 1e-3), "{sizes:?}");
            }
        }
    }
}
