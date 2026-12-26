//! How the wood of a tree is drawn: the trunk with its roots, and the branches that grow out of it.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{Land, Level, noise, smooth};

use super::{BURIED, Branch, MOST_ROOTS, SWELL, Tree};
use crate::geometry::{Geometry, Ring, circle, tint};

/// How wide a branch is where it comes out of the bark, compared with its thickness farther out: across the wood on which it grows, and
/// along that wood, whose fibres run out into the branch.
const COLLAR: Vec2 = vec2(1.75, 2.6);
/// Most of the radius of the wood below that a branch takes up where it begins, and that its collar does.
const THICKEST: (f32, f32) = (0.62, 0.8);
/// Most rings of a drawn branch.
const MOST_RINGS: usize = 16;

/// The stem that throws the shade of a branch ends where the branch gets as narrow as a point of the shadow map: 8 cm at the normal quality, of
/// which this is half, because it is a radius. If that is the larger part of a branch, its leaves throw all of its shade.
const THINNEST: f32 = 0.04;
/// So long is one straight piece of a stem at most, in metres, unless it has the most pieces already.
const PIECE: f32 = 1.6;
const MOST_PIECES: usize = 4;
/// From this radius on a stem has four sides instead of three, and how much farther from its middle the corners of both are, so that they are as
/// wide on average as the branch.
const THICK: f32 = 0.2;
const CORNERS: [f32; 2] = [1.15, 1.05];

/// One ring of the trunk.
#[derive(Clone, Copy)]
struct Slice {
    middle: Vec3,
    /// Height above the foot.
    above: f32,
    /// Without everything that stands out from it.
    radius: f32,
    /// How far the bark stands out, see [`Tree::relief`].
    swell: f32,
    root: f32,
    /// How far it is from being round, as a share of the radius.
    uneven: f32,
}

impl Slice {
    /// Distance from the axis to the bark in a horizontal direction, in which the roots stand out by the share `bulge`.
    fn reach(&self, salt: u64, way: Vec2, bulge: f32) -> f32 {
        let dent = if self.uneven > 0.0 {
            self.uneven * noise(salt, 1.7 * way.x + 0.21 * self.above, 1.7 * way.y - 0.13 * self.above)
        } else {
            0.0
        };
        self.radius * (1.0 + self.swell + self.root * bulge + dent)
    }
}

/// Corners of a trunk that are looked up around a branch.
const AROUND: usize = 8;

/// The part of a drawn trunk between two of its rings.
#[derive(Clone, Copy)]
struct Section<'a> {
    tree: &'a Tree,
    /// Sides and rings of the whole trunk.
    size: (usize, usize),
    ends: [Slice; 2],
    /// The number of a corner, and where this one and the next ones are in both rings, seen from the axis.
    first: f32,
    corners: Option<[[Vec2; 2]; AROUND]>,
}

impl<'a> Section<'a> {
    /// The one at a height, or the last one.
    fn at(tree: &'a Tree, size: (usize, usize), height: f32) -> Self {
        let share = (height - tree.foot.y) / tree.height;
        let above = (1..size.1 - 1).find(|ring| tree.ring(*ring, size.1) > share);
        let above = above.unwrap_or(size.1 - 1);
        Self {
            tree,
            size,
            ends: [above - 1, above].map(|ring| tree.slice(tree.ring(ring, size.1))),
            first: 0.0,
            corners: None,
        }
    }

    /// Looks up the corners on this side once and for all.
    fn toward(mut self, out: Vec2) -> Self {
        self.first = (self.side(out) - 0.5 * AROUND as f32 + 1.0).rem_euclid(self.size.0 as f32);
        self.corners = Some(std::array::from_fn(|i| self.corner(self.first + i as f32)));
        self
    }

    /// The number of the corner before a horizontal direction.
    fn side(&self, out: Vec2) -> f32 {
        let start = self.tree.start();
        let turned = libm::atan2f(-start.perp_dot(out), start.dot(out)).rem_euclid(TAU);
        libm::floorf(turned / TAU * self.size.0 as f32)
    }

    fn corner(&self, index: f32) -> [Vec2; 2] {
        // Counted backwards, as they are drawn.
        let (sin, cos) = libm::sincosf(TAU * index / self.size.0 as f32);
        let way = self.tree.start().rotate(vec2(cos, -sin));
        let (bulge, _) = self.tree.root_at(index as usize % self.size.0, self.size.0);
        self.ends.map(|end| way * end.reach(self.tree.salt(), way, bulge))
    }

    /// Share of the way from the lower ring to the upper one.
    fn share(&self, height: f32) -> f32 {
        let [low, high] = self.ends.map(|end| end.middle.y);
        (height - low) / (high - low)
    }

    fn middle(&self, height: f32) -> Vec3 {
        self.ends[0].middle.lerp(self.ends[1].middle, self.share(height))
    }

    /// Distance from the axis to the flat face between two corners, in a horizontal direction.
    fn bark(&self, height: f32, out: Vec2) -> f32 {
        let side = self.side(out);
        let share = self.share(height);
        let [a, b] = [side, side + 1.0].map(|index| {
            let near = (index - self.first).rem_euclid(self.size.0 as f32) as usize;
            let known = self.corners.as_ref().and_then(|corners| corners.get(near));
            let [low, high] = known.copied().unwrap_or_else(|| self.corner(index));
            low.lerp(high, share)
        });
        a.perp_dot(b - a) / out.perp_dot(b - a)
    }
}

/// A branch as it is drawn at one level of detail.
struct Limb {
    sides: usize,
    rings: [Ring; MOST_RINGS],
    count: usize,
    /// How far away from the bark the rings are, in radii.
    away: [f32; MOST_RINGS],
    /// Its radius where it leaves the bark, without the collar.
    thick: f32,
}

impl Limb {
    fn rings(&self) -> &[Ring] {
        &self.rings[..self.count]
    }

    /// The point of its axis nearest to a place, the way of the axis there, and how far away the flat faces of its bark are at least. Where
    /// it bends they come a little closer, and more so the fewer they are.
    fn nearest(&self, place: Vec3) -> (Vec3, Vec3, f32) {
        let pieces = self.rings().windows(2).map(|ends| {
            let way = ends[1].center - ends[0].center;
            let share = ((place - ends[0].center).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let radius = ends[0].radius + (ends[1].radius - ends[0].radius) * share;
            (ends[0].center + way * share, way, radius)
        });
        let nearest = pieces.min_by(|a, b| a.0.distance_squared(place).total_cmp(&b.0.distance_squared(place)));
        let (middle, way, radius) = nearest.unwrap_or((self.rings[0].center, Vec3::Y, self.thick));
        let sides = self.sides as f32;
        (
            middle,
            way.normalize_or(Vec3::Y),
            radius * libm::cosf(PI / sides) * (1.0 - 0.4 / sides),
        )
    }
}

/// The wood below a branch, as it is drawn.
#[expect(
    clippy::large_enum_variant,
    reason = "there is one at a time, on the stack, and a box would allocate for every branch"
)]
enum Below<'a> {
    /// The trunk, and the part of it out of which the branch grows.
    Trunk(Section<'a>),
    Branch(&'a Limb),
}

/// Where a branch grows out of the wood below at one level of detail.
struct Socket<'a> {
    /// Where the branch begins on the axis of that wood, and the way of the axis.
    middle: Vec3,
    along: Vec3,
    /// Of a round stem that is nowhere thicker than the drawn one.
    radius: f32,
    below: Below<'a>,
}

impl Socket<'_> {
    /// Where a line comes out of the bark, and which way the bark looks there. The line begins `beside` the middle. The place lies so deep
    /// below the surface that nothing of a coarse mesh stands out of it.
    fn exit(&self, beside: Vec3, way: Vec3) -> (Vec3, Vec3) {
        let flat = |line: Vec3| line - self.along * line.dot(self.along);
        let (from, slope) = (flat(beside), flat(way));
        // Where its distance from the axis is the radius.
        let (a, b) = (slope.length_squared().max(1e-6), from.dot(slope));
        let c = from.length_squared() - self.radius * self.radius;
        let place = self.middle + beside + way * ((libm::sqrtf((b * b - a * c).max(0.0)) - b) / a);
        // The wood below bends, so its bark is looked up where the line has come to.
        let (middle, out, reach) = match self.below {
            Below::Trunk(mut trunk) => {
                if !(0.0..=1.0).contains(&trunk.share(place.y)) {
                    trunk = Section::at(trunk.tree, trunk.size, place.y);
                }
                let middle = trunk.middle(place.y);
                let out = (place - middle).with_y(0.0).normalize_or(way);
                (middle, out, trunk.bark(place.y, vec2(out.x, out.z)))
            }
            Below::Branch(limb) => {
                let (middle, _, radius) = limb.nearest(place);
                (middle, (place - middle).normalize_or(way), radius)
            }
        };
        (middle + out * (reach - (0.012 + 0.02 * reach).min(0.2 * reach)), out)
    }
}

impl Branch {
    /// Corners around it, and rings along it. Thin ones need less, and thick ones more.
    pub(crate) fn mesh_size(&self, level: &Level) -> (usize, usize) {
        let (sides, count) = level.branch;
        let (sides, count) = match self.radius {
            thick if thick > 0.5 => (sides + 3, count),
            thin if thin < 0.13 => (sides.div_ceil(2).max(3), count.div_ceil(2).max(3)),
            _ => (sides, count),
        };
        (sides, count.min(MOST_RINGS))
    }
}

impl Tree {
    /// Sides and rings of the trunk at a level of detail. Every root of a giant gets an even number of sides, so that crests and
    /// bays have their corners at every distance, and the solid wood knows where they are.
    pub(crate) fn mesh_size(&self, level: &Level) -> (usize, usize) {
        let (sides, rings) = level.trunk;
        let (sides, rings) = match (self.is_giant(), self.is_walled) {
            (_, true) => (sides * 3, rings + 5),
            (true, _) => (sides, rings),
            _ => return ((sides / 3 + 1).max(4), rings / 3 + 2),
        };
        let pairs = libm::roundf(sides as f32 / (2 * self.roots) as f32).max(1.0) as usize;
        (2 * pairs * self.roots, rings)
    }

    /// Height of one ring of the trunk above the foot, as a share of the whole height. The first one is below the ground. More of them are
    /// near the ground, where the roots are, and in the crown, where the trunk gets thin quickly and most of the branches grow.
    fn ring(&self, index: usize, rings: usize) -> f32 {
        const LOW: [f32; 8] = [-BURIED, 0.0, 0.035, 0.09, 0.2, 0.36, 0.8, 1.6];
        let low: &[f32] = match rings {
            _ if self.is_walled => {
                let step = index as f32 / (rings - 1) as f32;
                return step * (0.16 + 0.84 * step * step) - if index == 0 { BURIED / self.height } else { 0.0 };
            }
            _ if !self.is_giant() => &[-BURIED, 0.6],
            13.. => &LOW,
            8.. => &[-BURIED, 0.0, 0.16, 0.45, 1.6],
            _ => &[-BURIED, 0.12, 1.6],
        };
        if let Some(above) = low.get(index) {
            return above / self.height;
        }
        let start = low[low.len() - 1] / self.height;
        start + (1.0 - start) * smooth(0.0, 1.0, (index + 1 - low.len()) as f32 / (rings - low.len()) as f32)
    }

    fn slice(&self, share: f32) -> Slice {
        let middle = self.point(share);
        let above = middle.y - self.foot.y;
        let (swell, root) = self.relief(above);
        Slice {
            middle,
            above,
            radius: self.radius_at(share.max(0.0)),
            swell,
            root,
            // Far above the heads of the heroes a trunk is not as round as a pipe.
            uneven: if self.is_giant() {
                0.075 * smooth(2.4, 5.0, above)
            } else {
                0.0
            },
        }
    }

    /// The first corner of every ring lies on the crest of the first root.
    fn start(&self) -> Vec2 {
        vec2(libm::cosf(self.turn), libm::sinf(self.turn))
    }

    /// Makes the unevenness of every trunk another one.
    fn salt(&self) -> u64 {
        u64::from(self.foot.x.to_bits())
    }

    /// How far a root stands out at one of the corners of the trunk, and how this changes with the angle.
    fn root_at(&self, corner: usize, sides: usize) -> (f32, f32) {
        let (bulge, slope) = self.bulge(-TAU * (corner * self.roots) as f32 / sides as f32);
        // Between two crests the longer root gives way to the shorter one, where neither of them stands out.
        let nearest = (self.roots - (2 * corner * self.roots + sides) / (2 * sides) % self.roots) % self.roots;
        let long = self.reaches[nearest.min(MOST_ROOTS - 1)];
        (bulge * long, slope * long)
    }

    /// A place on the bark as it is drawn at a level of detail: at a height in the world and in a horizontal direction from the axis.
    pub(crate) fn drawn_bark(&self, height: f32, out: Vec3, level: &Level) -> Vec3 {
        let trunk = Section::at(self, self.mesh_size(level), height);
        trunk.middle(height) + out * trunk.bark(height, vec2(out.x, out.z))
    }

    /// Draws the trunk with its roots, which follow the ground.
    pub fn draw_trunk(
        &self,
        geometry: &mut Geometry,
        land: &Land,
        moss: (Vec3, f32),
        light: impl Fn(f32) -> f32,
        level: &Level,
    ) {
        /// Metres above and below a point from which the slope of the bark is taken.
        const STEP: f32 = 0.07;
        /// The steepest slope up which the roots go. Downwards they follow every one.
        const STEEP: f32 = 0.4;
        let (sides, rings) = self.mesh_size(level);
        let (points, sides) = circle(sides);
        let first = geometry.positions.len() as u32;
        let (start, salt) = (self.start(), self.salt());
        let around = libm::roundf(TAU * self.radius / 2.4).max(1.0);
        for i in 0..rings {
            let share = self.ring(i, rings);
            let slice = self.slice(share);
            let Slice {
                middle: center,
                above,
                swell,
                root,
                ..
            } = slice;
            let is_lowest = i == 0;
            let follows = if self.is_giant() && !self.is_walled {
                smooth(1.5, 0.3, above)
            } else {
                0.0
            };
            for (k, point) in points[..=sides].iter().enumerate() {
                // Counted backwards, because the angle runs clockwise as seen from above.
                let direction = start.rotate(vec2(point.x, -point.y));
                let (bulge, slope) = self.root_at(k, sides);
                let out = vec3(direction.x, 0.0, direction.y);
                let sideways = vec3(-direction.y, 0.0, direction.x);
                let normal = (out * (1.0 + swell + root * bulge) - sideways * (root * slope)).normalize_or(out);
                let lean = (self.reach(above - STEP, bulge) - self.reach(above + STEP, bulge)) / (2.0 * STEP);
                let normal = (normal + Vec3::Y * lean).normalize_or(out);
                let reach = slice.reach(salt, direction, bulge);
                let mut position = center + out * reach;
                if follows > 0.0 {
                    let rise = land.height(position.x, position.z) - self.foot.y;
                    let most = if is_lowest { 0.0 } else { STEEP * reach };
                    position.y += follows * rise.clamp(-reach, most);
                }
                // Hollows between the roots are dark, and so is the foot.
                let near = (swell / SWELL).min(1.0);
                let hollow = 1.0 - 0.45 * near * (1.0 - bulge);
                let color = self.trunk_color(above, moss);
                let uv = vec2(k as f32 / sides as f32 * around, share * self.height / 3.4);
                geometry.vertex(position, normal, uv, tint(color, light(position.y) * hollow));
            }
        }
        geometry.weave(first, sides as u32 + 1, rings as u32);
    }

    /// Draws what goes on from the roots over the ground, half buried and winding, in so many pieces with so many corners across, from one side
    /// over the top to the other. Nobody stumbles over it.
    pub fn draw_ground_roots(
        &self,
        geometry: &mut Geometry,
        land: &Land,
        light: f32,
        moss: Vec3,
        (pieces, across): (usize, usize),
    ) {
        let mut rng = Rng::new(u64::from(self.foot.z.to_bits()), "ground roots");
        for index in 0..self.roots {
            for _ in 0..2 {
                let (sin, cos) = libm::sincosf(rng.range(-0.22, 0.22));
                let out = self.root(index).rotate(vec2(cos, sin));
                let foot = vec2(self.foot.x, self.foot.z);
                let begin = self.reach(0.0, self.reaches[index]) - 0.4;
                let long = self.radius * rng.range(1.2, 3.2);
                let (bend, phase) = (long * rng.range(-0.3, 0.3), rng.range(0.0, TAU));
                let thick = 0.05 + 0.055 * self.radius.min(1.8);
                let first = geometry.positions.len() as u32;
                let place = |share: f32| {
                    let aside = bend * share * share + 0.07 * long * share * libm::sinf(7.0 * share + phase);
                    foot + out * (begin + long * share) + out.perp() * aside
                };
                for piece in 0..=pieces {
                    let share = piece as f32 / pieces as f32;
                    let at = place(share);
                    let along = (place(share + 0.05) - place(share - 0.05)).normalize_or(out);
                    let (radius, ground) = (thick * (1.0 - 0.8 * share), land.on(at));
                    for corner in 0..across {
                        let turned = corner as f32 / (across - 1) as f32;
                        let (up, side) = libm::sincosf(PI * turned);
                        let beside = vec3(along.y, 0.0, -along.x) * side;
                        // At its ends it dips into the ground.
                        let sunk = radius * (0.35 + 1.1 * (2.0 * share - 1.0).max(0.0));
                        let point = ground + beside * (1.5 * radius) + Vec3::Y * (up * radius - sunk);
                        let normal = (beside + Vec3::Y * (up + 0.2)).normalize();
                        let uv = vec2(0.225 * turned, 3.0 + share * long / 2.5);
                        let color = self.bark.lerp(moss, 0.5 * up);
                        geometry.vertex(point, normal, uv, tint(color, light * (0.45 + 0.4 * up)));
                    }
                }
                geometry.weave(first, across as u32, pieces as u32 + 1);
            }
        }
    }

    /// What the trunk looks like at a height above the foot, and a branch where its bark looks in a direction.
    fn trunk_color(&self, above: f32, moss: (Vec3, f32)) -> Vec3 {
        let mossy = moss.1 * (1.0 - above / (6.0 + 2.0 * self.radius)).clamp(0.0, 1.0);
        self.bark.lerp(moss.0, mossy)
    }

    fn branch_color(&self, normal: Vec3, moss: (Vec3, f32)) -> Vec3 {
        let mossy = moss.1 * (0.15 + normal.y).clamp(0.0, 1.0);
        self.bark.lerp(moss.0, mossy) * (0.78 + 0.22 * normal.y)
    }

    /// The branch out of which another one grows.
    fn parent(&self, branch: &Branch, level: &Level) -> Option<Limb> {
        let parent = &self.branches[branch.on?.0];
        let below = self.parent(parent, level);
        Some(self.limb(parent, &self.socket(parent, below.as_ref(), level), level))
    }

    /// Where a branch grows out of the trunk, or out of its parent.
    fn socket<'a>(&'a self, branch: &Branch, parent: Option<&'a Limb>, level: &Level) -> Socket<'a> {
        if let Some(limb) = parent {
            let (middle, along, radius) = limb.nearest(branch.from);
            let below = Below::Branch(limb);
            return Socket {
                middle,
                along,
                radius,
                below,
            };
        }
        let way = vec2(branch.direction.x, branch.direction.z);
        let trunk = Section::at(self, self.mesh_size(level), branch.from.y).toward(way);
        let [low, high] = trunk.ends.map(|end| end.radius * (1.0 - end.uneven));
        Socket {
            middle: trunk.middle(branch.from.y),
            along: Vec3::Y,
            radius: (low + (high - low) * trunk.share(branch.from.y)) * libm::cosf(PI / trunk.size.0 as f32),
            below: Below::Trunk(trunk),
        }
    }

    /// Where the rings of a branch are at a level of detail. The first one lies in the bark, the next ones follow the collar.
    fn limb(&self, branch: &Branch, socket: &Socket, level: &Level) -> Limb {
        let (sides, count) = branch.mesh_size(level);
        // In radii from the bark.
        let near: &[f32] = match count {
            8.. => &[0.4, 1.2, 3.0],
            7 => &[0.9, 2.8],
            5.. => &[1.6],
            _ => &[],
        };
        // Its way for a whole length, and the share at which it leaves the wood below.
        let way = (branch.point(0.05) - branch.from) * 20.0;
        let slope = (way - socket.along * way.dot(socket.along)).length().max(1e-3);
        let start = (socket.radius / slope).min(0.5);
        let fit = (THICKEST.0 * socket.radius / branch.radius_at(start)).min(1.0);
        let thick = fit * branch.radius_at(start);
        let unit = thick / way.length();
        // A coarse trunk is not quite where the exact one is. The branch begins at the drawn one and gets back to its own line.
        let shift = socket.middle - branch.from;
        let (mut rings, mut away) = ([Ring::default(); MOST_RINGS], [0.0; MOST_RINGS]);
        let mut last = start;
        for i in 1..count {
            let share = if let Some(radii) = near.get(i - 1) {
                last = (start + radii * unit).min(start + 0.3 * i as f32 * (1.0 - start));
                last
            } else {
                last + (1.0 - last) * (i - near.len()) as f32 / (count - 1 - near.len()) as f32
            };
            let fade = (1.0 - share / 0.6).max(0.0);
            // Its wood runs out into that below, and its end is a point.
            let collar = 1.0 + 0.7 * libm::expf(-1.1 * (share - start) / unit);
            let end = if i == count - 1 { 0.25 } else { 1.0 };
            away[i] = (share - start) / unit;
            rings[i] = Ring {
                center: branch.point(share) + shift * (fade * fade),
                radius: fit * branch.radius_at(share) * collar * end,
                v: 0.0,
            };
        }
        let out = (rings[1].center - socket.middle).normalize_or(branch.direction);
        rings[0] = Ring {
            center: socket.exit(Vec3::ZERO, out).0,
            radius: COLLAR.x * thick,
            v: 0.0,
        };
        Limb {
            sides,
            rings,
            count,
            away,
            thick,
        }
    }

    /// How thick a branch is drawn compared with its radius: it leaves room for the wood out of which it grows, which has few sides and is
    /// thinner between two of its corners.
    fn fit(&self, branch: &Branch) -> f32 {
        /// Distance from the axis to a side, compared with that to a corner.
        const SIDE: f32 = 0.85;
        let below = match branch.on {
            Some((index, share)) => {
                let parent = &self.branches[index];
                self.fit(parent) * parent.radius_at(share)
            }
            None => self.radius_at((branch.from.y - self.foot.y) / self.height),
        };
        (THICKEST.0 * SIDE * below / branch.radius).min(1.0)
    }

    /// Adds what throws the shade of a branch to a mesh of nothing but places and triangles: a stem with few sides along its axis. In the points
    /// of a shadow map nobody can tell the two apart. It is the same at every level of detail, so no shade moves when the picture changes, and
    /// it costs a quarter of the branch that is drawn close by.
    pub fn throw_branch(&self, branch: &Branch, solid: &mut Geometry) {
        let fit = self.fit(branch);
        let end = branch.thicker_than(THINNEST / fit);
        if end < 0.5 {
            return;
        }
        let pieces = (libm::ceilf(branch.length * end / PIECE) as usize).clamp(1, MOST_PIECES);
        let is_thick = fit * branch.radius > THICK;
        let wide = fit * CORNERS[usize::from(is_thick)];
        let rings: [Ring; MOST_PIECES + 1] = std::array::from_fn(|i| {
            let share = end * i as f32 / pieces as f32;
            Ring {
                center: branch.point(share),
                radius: wide * branch.radius_at(share),
                v: 0.0,
            }
        });
        solid.stem(&rings[..=pieces], if is_thick { 4 } else { 3 });
    }

    /// Draws one branch. It grows out of the bark: its first ring lies on the wood below, as wide as its fibres run out into it and in
    /// the same colour.
    pub fn draw_branch(
        &self,
        branch: &Branch,
        geometry: &mut Geometry,
        moss: (Vec3, f32),
        light: impl Fn(f32) -> f32,
        level: &Level,
    ) {
        let parent = self.parent(branch, level);
        let socket = self.socket(branch, parent.as_ref(), level);
        let mut limb = self.limb(branch, &socket, level);
        let around = if branch.radius > 0.5 { 2.0 } else { 1.0 };
        // Every one has another piece of the bark. The surface is dark at the lower end of the texture, where trunks meet the ground.
        limb.rings[0].v = 1.5 + (0.61 * branch.from.x).rem_euclid(1.0);
        for i in 1..limb.count {
            let (before, ring) = (limb.rings[i - 1], limb.rings[i]);
            let wider = if i == 1 {
                COLLAR.y * limb.thick - ring.radius
            } else {
                0.0
            };
            limb.rings[i].v = before.v + libm::hypotf(ring.center.distance(before.center), wider) / 2.5;
        }
        let rings = limb.rings();
        let out = (rings[1].center - socket.middle).normalize_or(branch.direction);
        let up = (socket.along - out * socket.along.dot(out)).normalize_or(Vec3::Y);
        // Lines along a steep branch come out of the bark far away.
        let steep = (out - socket.along * out.dot(socket.along)).length();
        let collar = vec2(COLLAR.x, (COLLAR.y * steep).max(COLLAR.x));
        let corner = |ring: usize, across: Vec3| {
            let (before, after) = (rings[ring.max(1) - 1], rings[(ring + 1).min(rings.len() - 1)]);
            let slope = (before.radius - after.radius) / before.center.distance(after.center).max(1e-3);
            let along = (after.center - before.center).normalize_or(out);
            let round = rings[ring].center + across * rings[ring].radius;
            let normal = (across + along * slope).normalize_or(across);
            // The first ring lies in the bark. Those next to it still follow its form.
            let away = limb.away[ring];
            let clings = (1.0 - away / 1.2).max(0.0);
            if clings <= 0.0 {
                return (round, normal);
            }
            let share = across.dot(up);
            let widest = collar.x + (collar.y - collar.x) * share * share;
            let wide = limb.thick * (1.0 + (widest - 1.0) * libm::expf(-2.2 * away));
            // On a thin stem there is no room for more.
            let flat = (across - socket.along * across.dot(socket.along)).length();
            let wide = wide.min(THICKEST.1 * socket.radius / flat.max(1e-3));
            let (place, bark) = socket.exit(across * wide, out);
            let place = place + out * (away * limb.thick);
            (
                round.lerp(place, clings),
                (bark * (0.65 * clings) + normal * (1.0 - 0.65 * clings)).normalize_or(bark),
            )
        };
        geometry.limb(rings, limb.sides, around, corner, |ring, position, normal| {
            let own = self.branch_color(normal, moss);
            let below = if branch.on.is_none() {
                self.trunk_color(position.y - self.foot.y, moss)
            } else {
                own
            };
            let passes = libm::expf(-limb.away[ring] / 1.5);
            tint(own.lerp(below, passes), light(position.y))
        });
    }
}
