//! The seeded forest and the camera path.
//!
//! The world is a grid of cells. Each cell yields five merged meshes: ground, wood (trunks and branches), vines, canopy
//! foliage and undergrowth foliage. Each exists in up to three levels of detail with the same leaf area, chosen by the
//! distance to the camera. Only what the camera or the shadow map can see somewhere along the path is built.

use crate::{
    geometry::{Geometry, Ring, tint},
    rng::Rng,
};
use bevy::math::{IVec2, Vec2, Vec3};
use std::{
    f32::consts::{PI, TAU},
    ops::Range,
};

/// Edge of a cell in metres. Together with the five meshes per cell it sets the number of draw calls.
pub const CELL: f32 = 13.6;
/// Cells whose centre is farther away than this are not drawn (tier T0 of the plan).
pub const VIEW_DISTANCE: f32 = 120.0;
/// Reach of the single shadow cascade.
pub const SHADOW_DISTANCE: f32 = 36.0;
/// Vertical field of view in radians.
pub const FIELD_OF_VIEW: f32 = PI / 3.0;

const PATH_LENGTH: f32 = 40.0;
/// Seconds for one way; the camera then returns the same way, still looking forward.
const PATH_SECONDS: f32 = 30.0;

/// Where the camera is and where it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl View {
    pub fn forward(&self) -> Vec3 {
        let level = libm::cosf(self.pitch);
        Vec3::new(
            -libm::sinf(self.yaw) * level,
            libm::sinf(self.pitch),
            -libm::cosf(self.yaw) * level,
        )
    }
}

/// The slow flight at canopy height that every run follows.
pub fn view_at(seconds: f32) -> View {
    let share = 0.5 - 0.5 * libm::cosf(PI * seconds / PATH_SECONDS);
    View {
        position: path_point(-PATH_LENGTH * share),
        yaw: 0.21 * libm::sinf(TAU * seconds / 23.0),
        pitch: -0.10 + 0.05 * libm::sinf(TAU * seconds / 17.0),
    }
}

fn path_point(z: f32) -> Vec3 {
    Vec3::new(2.5 * libm::sinf(z * 0.11), 17.0 + 1.2 * libm::sinf(z * 0.07), z)
}

/// Distance to the camera path, so that nothing grows into the lens.
fn path_distance(point: Vec3) -> f32 {
    point.distance(path_point(point.z.clamp(-PATH_LENGTH, 0.0)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Ground,
    Wood,
    Vines,
    Canopy,
    Undergrowth,
}

impl Layer {
    pub const ALL: [Self; 5] = [Self::Ground, Self::Wood, Self::Vines, Self::Canopy, Self::Undergrowth];

    /// Alpha-tested layers.
    pub fn is_foliage(self) -> bool {
        matches!(self, Self::Canopy | Self::Undergrowth)
    }
}

/// One merged mesh of one cell at one level of detail.
pub struct Part {
    pub layer: Layer,
    /// Centre of the cell; the geometry is relative to it.
    pub origin: Vec3,
    /// Shown while the horizontal distance from the camera to `origin` is in this range.
    pub distances: Range<f32>,
    pub casts_shadow: bool,
    pub geometry: Geometry,
}

pub struct Forest {
    pub parts: Vec<Part>,
}

/// One level of detail.
struct Detail {
    distances: Range<f32>,
    /// Alpha-tested foliage only casts real shadows close to the camera; farther away the baked occlusion has to do.
    foliage_casts: bool,
    wood_casts: bool,
    ground_quads: u16,
    /// Sides and rings of the tubes.
    trunk: (u16, usize),
    branch: (u16, usize),
    vine: (u16, usize),
    /// Edge of a leaf card in metres. The number of cards follows from the leaf area.
    leaf_card: f32,
    plants: u32,
    plant_scale: f32,
    /// Small plants on each branch.
    perched: u32,
}

const DETAILS: [Detail; 3] = [
    Detail {
        distances: 0.0..32.0,
        foliage_casts: true,
        wood_casts: true,
        ground_quads: 20,
        trunk: (20, 16),
        branch: (9, 8),
        vine: (6, 18),
        leaf_card: 0.55,
        plants: 560,
        plant_scale: 1.0,
        perched: 7,
    },
    Detail {
        distances: 32.0..68.0,
        foliage_casts: false,
        wood_casts: true,
        ground_quads: 12,
        trunk: (13, 10),
        branch: (6, 6),
        vine: (4, 12),
        leaf_card: 0.60,
        plants: 420,
        plant_scale: 1.15,
        perched: 5,
    },
    Detail {
        distances: 68.0..VIEW_DISTANCE,
        foliage_casts: false,
        wood_casts: false,
        ground_quads: 6,
        trunk: (9, 6),
        branch: (5, 4),
        vine: (3, 8),
        leaf_card: 0.80,
        plants: 260,
        plant_scale: 1.5,
        perched: 3,
    },
];

impl Forest {
    pub fn generate(seed: u64) -> Self {
        let mut parts = Vec::new();
        for (cell, is_used) in cells() {
            let skeleton = skeleton(seed, cell);
            for (detail, _) in DETAILS.iter().zip(is_used).filter(|(_, is_used)| *is_used) {
                let layers = Layer::ALL.map(|layer| part(seed, cell, &skeleton, detail, layer));
                // A cell without a tree has no wood and no canopy.
                parts.extend(layers.into_iter().filter(|part| part.geometry.triangles() > 0));
            }
        }
        Self { parts }
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        self.parts.iter().for_each(|part| part.geometry.hash_into(&mut hash));
        hash
    }
}

fn center(cell: IVec2) -> Vec2 {
    cell.as_vec2() * CELL
}

/// Every cell that comes into view or casts a visible shadow somewhere along the path, with the levels of detail it needs.
fn cells() -> Vec<(IVec2, [bool; 3])> {
    // Branches reach out of the cell, so a cell counts as a disc of this radius.
    const REACH: f32 = CELL * 0.71 + 9.0;
    // The camera moves less than this between two samples of the path.
    const STEP: f32 = 2.5;
    let views: Vec<View> = (0..120).map(|second| view_at(second as f32)).collect();
    let span = (VIEW_DISTANCE / CELL) as i32 + 4;
    let mut cells = Vec::new();
    for z in -span - 3..=span {
        for x in -span..=span {
            let middle = center(IVec2::new(x, z));
            let mut is_used = [false; 3];
            for view in &views {
                let to_cell = middle - Vec2::new(view.position.x, view.position.z);
                let forward = Vec2::new(-libm::sinf(view.yaw), -libm::cosf(view.yaw));
                let (along, across) = (to_cell.dot(forward), to_cell.perp_dot(forward).abs());
                // 46 degrees: half of the horizontal field of view at 16:9.
                let is_in_view = across * 0.695 - along * 0.719 < REACH;
                let distance = to_cell.length();
                if distance < 60.0 || is_in_view {
                    for (is_used, detail) in is_used.iter_mut().zip(&DETAILS) {
                        *is_used |= distance > detail.distances.start - STEP && distance < detail.distances.end + STEP;
                    }
                }
            }
            if is_used.contains(&true) {
                cells.push((IVec2::new(x, z), is_used));
            }
        }
    }
    cells
}

struct Branch {
    from: Vec3,
    direction: Vec3,
    length: f32,
    rise: f32,
    bend: f32,
    radius: f32,
}

impl Branch {
    fn point(&self, share: f32) -> Vec3 {
        let sideways = Vec3::new(-self.direction.z, 0.0, self.direction.x);
        self.from
            + self.direction * (self.length * share)
            + sideways * (self.bend * share * share)
            + Vec3::Y * (self.rise * share - 0.9 * share * share)
    }

    fn is_clear(&self) -> bool {
        (0..=8).all(|i| path_distance(self.point(i as f32 / 8.0)) > 2.4)
    }
}

struct Tree {
    base: Vec3,
    height: f32,
    radius: f32,
    lean: Vec2,
    branches: Vec<Branch>,
}

impl Tree {
    fn point(&self, share: f32) -> Vec3 {
        let bow = share * share;
        self.base + Vec3::new(self.lean.x * bow, self.height * share, self.lean.y * bow)
    }

    fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - 0.62 * share + 0.9 * libm::expf(-share * self.height / 1.8))
    }
}

/// An ellipsoid of leaves.
struct Clump {
    center: Vec3,
    radius: f32,
}

struct Skeleton {
    trees: Vec<Tree>,
    clumps: Vec<Clump>,
}

fn skeleton(seed: u64, cell: IVec2) -> Skeleton {
    let mut rng = Rng::stream(seed, "skeleton", cell.x, cell.y);
    let middle = center(cell);
    let mut trees = Vec::new();
    let mut clumps = Vec::new();
    for is_giant in [true, false] {
        if !rng.chance(if is_giant { 0.60 } else { 0.62 }) {
            continue;
        }
        let radius = if is_giant {
            rng.range(0.9, 1.7)
        } else {
            rng.range(0.2, 0.42)
        };
        let mut foot = middle + Vec2::new(rng.range(-0.42, 0.42), rng.range(-0.42, 0.42)) * CELL;
        // Keep the flight path free of trunks.
        if foot.y > -PATH_LENGTH - 8.0 && foot.y < 6.0 {
            let away = foot.x - path_point(foot.y).x;
            let room = radius * 1.4 + if is_giant { 3.6 } else { 2.2 };
            if away.abs() < room {
                foot.x += if away < 0.0 { -room - away } else { room - away };
            }
        }
        let height = if is_giant {
            rng.range(42.0, 56.0)
        } else {
            rng.range(17.0, 27.0)
        };
        let mut tree = Tree {
            base: Vec3::new(foot.x, ground_height(seed, foot.x, foot.y) - 0.4, foot.y),
            height,
            radius,
            lean: Vec2::new(rng.range(-2.5, 2.5), rng.range(-2.5, 2.5)),
            branches: Vec::new(),
        };
        let count = if is_giant { 8 } else { 4 };
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            let share = if is_giant {
                0.17 + 0.075 * i as f32
            } else {
                0.45 + 0.13 * i as f32
            };
            let share = share + rng.range(-0.02, 0.02);
            turn += 2.4 + rng.range(-0.4, 0.4);
            let branch = Branch {
                from: tree.point(share),
                direction: Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn)),
                length: if is_giant {
                    rng.range(5.5, 9.5)
                } else {
                    rng.range(1.8, 3.2)
                },
                rise: if is_giant {
                    rng.range(0.6, 3.4)
                } else {
                    rng.range(0.6, 1.5)
                },
                bend: rng.range(-1.6, 1.6),
                radius: tree.radius_at(share) * rng.range(0.24, 0.34),
            };
            for share in [0.62, 0.85, 1.06] {
                let radius = if is_giant {
                    rng.range(1.0, 1.75)
                } else {
                    rng.range(0.7, 1.2)
                };
                let center = branch.point(share) + Vec3::Y * (0.25 * radius);
                if path_distance(center) > radius + 1.3 {
                    clumps.push(Clump { center, radius });
                }
            }
            if branch.is_clear() {
                tree.branches.push(branch);
            }
        }
        // The crown.
        for _ in 0..if is_giant { 8 } else { 4 } {
            let (turn, out) = (rng.range(0.0, TAU), rng.range(0.0, if is_giant { 5.5 } else { 1.8 }));
            let radius = if is_giant {
                rng.range(1.9, 3.1)
            } else {
                rng.range(1.0, 1.7)
            };
            let center = tree.point(rng.range(0.8, 1.0))
                + Vec3::new(libm::cosf(turn) * out, rng.range(0.0, 2.0), libm::sinf(turn) * out);
            if path_distance(center) > radius + 1.3 {
                clumps.push(Clump { center, radius });
            }
        }
        trees.push(tree);
    }
    Skeleton { trees, clumps }
}

fn part(seed: u64, cell: IVec2, skeleton: &Skeleton, detail: &Detail, layer: Layer) -> Part {
    let middle = center(cell);
    let origin = Vec3::new(middle.x, 0.0, middle.y);
    let (geometry, casts_shadow) = match layer {
        Layer::Ground => (ground(seed, origin, skeleton, detail), false),
        Layer::Wood => (wood(origin, skeleton, detail), detail.wood_casts),
        Layer::Vines => (vines(seed, cell, origin, skeleton, detail), false),
        Layer::Canopy => (canopy(seed, cell, origin, skeleton, detail), detail.foliage_casts),
        Layer::Undergrowth => (undergrowth(seed, cell, origin, skeleton, detail), false),
    };
    Part {
        layer,
        origin,
        distances: detail.distances.clone(),
        casts_shadow,
        geometry,
    }
}

fn ground_height(seed: u64, x: f32, z: f32) -> f32 {
    3.2 * noise(seed, x / 41.0, z / 41.0) + 0.9 * noise(seed ^ 1, x / 11.0, z / 11.0)
}

/// Smooth value noise from -1 to 1.
fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (column, row) = (libm::floorf(x), libm::floorf(y));
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - column), ease(y - row));
    let corner = |dx: i32, dy: i32| Rng::stream(seed, "noise", column as i32 + dx, row as i32 + dy).range(-1.0, 1.0);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}

fn ground(seed: u64, origin: Vec3, skeleton: &Skeleton, detail: &Detail) -> Geometry {
    let mut geometry = Geometry::default();
    let color = |x: f32, z: f32| {
        let (x, z) = (x + origin.x, z + origin.z);
        let moss = 0.5 + 0.5 * noise(seed ^ 2, x / 7.0, z / 7.0);
        // Darker around the trunks.
        let gap = skeleton.trees.iter().fold(9.0f32, |gap, tree| {
            gap.min(Vec2::new(x - tree.base.x, z - tree.base.z).length() - tree.radius * 1.6)
        });
        let occlusion = 0.42 + 0.45 * (gap / 5.0).clamp(0.0, 1.0);
        tint(
            Vec3::new(0.74, 0.62, 0.42).lerp(Vec3::new(0.45, 0.70, 0.30), moss),
            occlusion,
        )
    };
    let height = |x: f32, z: f32| ground_height(seed, x + origin.x, z + origin.z);
    geometry.terrain(detail.ground_quads, CELL, height, color);
    geometry
}

fn wood(origin: Vec3, skeleton: &Skeleton, detail: &Detail) -> Geometry {
    let mut geometry = Geometry::default();
    let bark = |up: f32, occlusion: f32| {
        tint(
            Vec3::new(0.78, 0.64, 0.50).lerp(Vec3::new(0.48, 0.66, 0.30), up.clamp(0.0, 1.0) * 0.8),
            occlusion,
        )
    };
    for tree in &skeleton.trees {
        let is_giant = tree.radius > 0.6;
        let (sides, count) = if is_giant {
            detail.trunk
        } else {
            (detail.trunk.0 / 2 + 1, detail.trunk.1 / 2 + 1)
        };
        // More rings near the foot, where the buttress roots are.
        let ring = |i: usize| {
            let share = i as f32 / (count - 1) as f32;
            let share = share * (0.35 + 0.65 * share);
            let (center, radius) = (tree.point(share) - origin, tree.radius_at(share));
            Ring {
                center,
                radius,
                v: share * tree.height / 4.0,
            }
        };
        let rings: Vec<Ring> = (0..count).map(ring).collect();
        let foot = tree.base.y;
        let roots = |center: Vec3, angle: f32| {
            let near_foot = libm::expf(-(center.y - foot).max(0.0) / 2.4);
            1.0 + 0.34 * near_foot * libm::cosf(angle * 5.0) + 0.05 * libm::cosf(angle * 3.0 + center.y * 0.4)
        };
        geometry.tube(&rings, sides, if is_giant { 3.0 } else { 1.0 }, roots, |position, _| {
            let above = position.y - foot;
            bark(1.0 - above / 9.0, 0.35 + 0.55 * (above / 7.0).clamp(0.0, 1.0))
        });
        for branch in &tree.branches {
            let (sides, count) = detail.branch;
            let ring = |i: usize| {
                let share = i as f32 / (count - 1) as f32;
                let radius = branch.radius * (1.0 - 0.82 * share);
                Ring {
                    center: branch.point(share) - origin,
                    radius,
                    v: share * branch.length / 2.5,
                }
            };
            let rings: Vec<Ring> = (0..count).map(ring).collect();
            geometry.tube(
                &rings,
                sides,
                1.0,
                |_, _| 1.0,
                |_, normal| bark(normal.y * 1.5, 0.62 + 0.3 * normal.y),
            );
        }
    }
    geometry
}

fn vines(seed: u64, cell: IVec2, origin: Vec3, skeleton: &Skeleton, detail: &Detail) -> Geometry {
    let mut geometry = Geometry::default();
    let mut rng = Rng::stream(seed, "vines", cell.x, cell.y);
    let branches: Vec<&Branch> = skeleton.trees.iter().flat_map(|tree| &tree.branches).collect();
    let (sides, count) = detail.vine;
    for i in 0..12 {
        let mut hook = || {
            let middle = center(cell);
            if branches.is_empty() {
                return Vec3::new(
                    middle.x + rng.range(-7.0, 7.0),
                    rng.range(18.0, 34.0),
                    middle.y + rng.range(-7.0, 7.0),
                );
            }
            branches[(rng.next() % branches.len() as u64) as usize].point(rng.range(0.25, 1.0))
        };
        let (from, other) = (hook(), hook());
        // Two of three hang down, the others swing from branch to branch.
        let is_bridge = i % 3 == 2;
        let floor = ground_height(seed, from.x, from.z) + 0.6;
        let length = rng.range(5.0, 19.0).min(from.y - floor).max(1.0);
        let drift = Vec3::new(rng.range(-1.4, 1.4), 0.0, rng.range(-1.4, 1.4));
        let sag = rng.range(2.0, 5.0);
        let point = |share: f32| {
            if is_bridge {
                from.lerp(other, share) - Vec3::Y * (4.0 * sag * share * (1.0 - share))
            } else {
                from + drift * (share * share) - Vec3::Y * (length * share)
            }
        };
        let radius = rng.range(0.035, 0.085);
        if (0..=12).any(|step| path_distance(point(step as f32 / 12.0)) < 1.1) {
            continue;
        }
        let rings: Vec<Ring> = (0..count)
            .map(|i| i as f32 / (count - 1) as f32)
            .map(|share| Ring {
                center: point(share) - origin,
                radius,
                v: share * length / 1.2,
            })
            .collect();
        geometry.tube(
            &rings,
            sides,
            1.0,
            |_, _| 1.0,
            |_, _| tint(Vec3::new(0.56, 0.66, 0.34), 0.78),
        );
    }
    geometry
}

/// A random direction.
fn direction(rng: &mut Rng) -> Vec3 {
    let (y, turn) = (rng.range(-1.0, 1.0), rng.range(0.0, TAU));
    let level = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(level * libm::cosf(turn), y, level * libm::sinf(turn))
}

fn canopy(seed: u64, cell: IVec2, origin: Vec3, skeleton: &Skeleton, detail: &Detail) -> Geometry {
    /// Card area per cross-section of a clump. With the texture's coverage a clump hides most of what is behind it.
    const LAYERS: f32 = 2.6;
    let mut geometry = Geometry::default();
    let mut rng = Rng::stream(seed, "canopy", cell.x, cell.y);
    for clump in &skeleton.clumps {
        let cards = LAYERS * PI * clump.radius * clump.radius / (detail.leaf_card * detail.leaf_card);
        let fresh = Vec3::new(0.50, 0.80, 0.26).lerp(Vec3::new(0.88, 0.94, 0.36), rng.unit());
        for _ in 0..cards as u32 {
            let out = direction(&mut rng);
            let depth = 0.45 + 0.55 * libm::sqrtf(rng.unit());
            let offset = out * depth * Vec3::new(1.0, 0.58, 1.0) * clump.radius;
            let facing = (out * 0.7 + Vec3::Y * 0.5 + direction(&mut rng) * 0.8).normalize_or(Vec3::Y);
            let right = facing.cross(direction(&mut rng)).normalize_or(Vec3::X);
            let up = right.cross(facing);
            let half = detail.leaf_card * 0.5 * rng.range(0.8, 1.2);
            let occlusion = (0.25 + 0.75 * depth * depth) * (0.78 + 0.22 * out.y);
            let color = tint(fresh, occlusion);
            let normal = (out + Vec3::Y * 0.4).normalize_or(Vec3::Y);
            geometry.card(
                clump.center + offset - origin,
                right * half,
                up * half,
                normal,
                color,
                color,
            );
        }
    }
    geometry
}

fn undergrowth(seed: u64, cell: IVec2, origin: Vec3, skeleton: &Skeleton, detail: &Detail) -> Geometry {
    let mut geometry = Geometry::default();
    let mut rng = Rng::stream(seed, "undergrowth", cell.x, cell.y);
    let mut plant = |rng: &mut Rng, foot: Vec3, height: f32, blades: u32| {
        let start = rng.range(0.0, PI);
        let fresh = Vec3::new(0.46, 0.78, 0.28).lerp(Vec3::new(0.72, 0.86, 0.34), rng.unit());
        for i in 0..blades {
            let turn = start + PI * i as f32 / blades as f32;
            let right = Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn)) * (height * 0.72);
            let up = Vec3::Y * (height * 0.5);
            geometry.card(
                foot + up - origin,
                right,
                up,
                Vec3::Y,
                tint(fresh, 0.32),
                tint(fresh, 0.95),
            );
        }
    };
    let middle = center(cell);
    for _ in 0..detail.plants {
        let (x, z) = (
            middle.x + rng.range(-0.5, 0.5) * CELL,
            middle.y + rng.range(-0.5, 0.5) * CELL,
        );
        let height = rng.range(0.55, 1.25) * detail.plant_scale;
        plant(&mut rng, Vec3::new(x, ground_height(seed, x, z) - 0.05, z), height, 3);
    }
    for branch in skeleton
        .trees
        .iter()
        .filter(|tree| tree.radius > 0.6)
        .flat_map(|tree| &tree.branches)
    {
        for _ in 0..detail.perched {
            let share = rng.range(0.08, 0.7);
            let foot = branch.point(share) + Vec3::Y * (branch.radius * (1.0 - 0.82 * share) * 0.8);
            if path_distance(foot) > 2.0 {
                plant(&mut rng, foot, rng_height(share, detail), 2);
            }
        }
    }
    geometry
}

fn rng_height(share: f32, detail: &Detail) -> f32 {
    (0.75 - 0.35 * share) * detail.plant_scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn the_same_seed_gives_the_same_scene_hash() {
        let hash = Forest::generate(42).hash();
        assert_eq!(hash, Forest::generate(42).hash());
        assert_ne!(hash, Forest::generate(43).hash());
    }

    #[test]
    fn all_layers_exist_and_two_of_them_are_foliage() {
        let forest = Forest::generate(42);
        assert_eq!(Layer::ALL.iter().filter(|layer| layer.is_foliage()).count(), 2);
        for layer in Layer::ALL {
            assert!(
                forest.parts.iter().filter(|part| part.layer == layer).count() > 100,
                "{layer:?}"
            );
        }
        for part in &forest.parts {
            let positions = &part.geometry.positions;
            assert!(part.geometry.triangles() > 0, "{:?}", part.layer);
            assert!(
                positions.iter().flatten().all(|value| value.is_finite()),
                "{:?}",
                part.layer
            );
            assert!(
                part.geometry
                    .indices
                    .iter()
                    .all(|&index| usize::from(index) < positions.len())
            );
        }
    }

    /// Coarser levels must not thin out the forest, or the far half of the picture would be too cheap.
    #[test]
    fn levels_of_detail_keep_the_leaf_area() {
        let area = |part: &Part| -> f32 {
            let position = |index: u16| Vec3::from(part.geometry.positions[usize::from(index)]);
            let triangles = part
                .geometry
                .indices
                .chunks(3)
                .map(|corners| corners.iter().map(|&index| position(index)));
            triangles
                .map(|mut corner| {
                    let (a, b, c) = (corner.next().unwrap(), corner.next().unwrap(), corner.next().unwrap());
                    (b - a).cross(c - a).length() / 2.0
                })
                .sum()
        };
        for layer in [Layer::Canopy, Layer::Undergrowth] {
            let [near, middle, far] = [0, 1, 2].map(|level| -> f32 {
                let cells = (0..12).map(|x| IVec2::new(x, -4));
                cells
                    .map(|cell| area(&part(42, cell, &skeleton(42, cell), &DETAILS[level], layer)))
                    .sum()
            });
            assert!(
                (0.8..1.25).contains(&(middle / near)),
                "{layer:?}: {near} {middle} {far}"
            );
            assert!((0.8..1.25).contains(&(far / near)), "{layer:?}: {near} {middle} {far}");
        }
    }

    #[test]
    fn the_path_is_slow_smooth_and_never_touches_the_forest() {
        let steps: Vec<View> = (0..=1200).map(|step| view_at(step as f32 * 0.1)).collect();
        assert!(
            steps
                .windows(2)
                .all(|pair| pair[0].position.distance(pair[1].position) < 0.3),
            "faster than 3 m/s"
        );
        assert!(steps.windows(2).all(|pair| (pair[0].yaw - pair[1].yaw).abs() < 0.01));

        let forest = Forest::generate(Config::default().seed);
        let mut closest = f32::MAX;
        for part in &forest.parts {
            for position in &part.geometry.positions {
                closest = closest.min(path_distance(part.origin + Vec3::from(*position)));
            }
        }
        assert!(closest > 0.5, "something is {closest} m from the lens");
    }
}
