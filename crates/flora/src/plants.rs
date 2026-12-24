//! Everything green: leafy clumps on the branches, plants on the ground, and the vines that only decorate.

use std::f32::consts::PI;

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{CELL, Kind, noise, smooth};

use crate::draw::Pen;
use crate::geometry::{Geometry, Leaf, Ring, tint};
use crate::tree::{Branch, Clump};

/// Area of the cards per cross-section of a clump. With the holes in the texture it hides most of what is behind it.
const LAYERS: f32 = 4.2;

/// A random direction.
fn direction(rng: &mut Rng) -> Vec3 {
    loop {
        let point = vec3(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        let length = point.length_squared();
        if length > 0.01 && length <= 1.0 {
            return point / length.sqrt();
        }
    }
}

impl Pen<'_> {
    /// One of `parts` shares of the leaves on trees, shrubs and tree ferns.
    pub(crate) fn canopy(&self, part: usize, parts: usize, geometry: &mut Geometry) {
        let mut rng = self.rng("canopy");
        let mut count = 0;
        let mut is_mine = || {
            count += 1;
            count % parts == part
        };
        for tree in &self.cell.trees {
            // Every tree has leaves of one kind.
            let kind = Leaf::TWIGS[rng.below(Leaf::TWIGS.len())];
            for clump in &tree.clumps {
                // A stream of its own: so the few cards of a coarse level are where the first ones of a fine level are.
                let mut rng = Rng::new(rng.bits(), "clump");
                if !is_mine() {
                    continue;
                }
                let light = self.light(clump.center.y - tree.foot.y);
                let fresh = tree.fresh * rng.range(0.85, 1.12);
                self.clump(clump, fresh, light, kind, geometry, &mut rng);
            }
        }
        for thing in self.cell.things.iter().filter(|_| is_mine()) {
            let mut rng = Rng::new(thing.seed, "leaves");
            let mix =
                |(a, b): (ts_worldgen::Color, ts_worldgen::Color), share: f32| Vec3::from(a).lerp(b.into(), share);
            match thing.kind {
                Kind::Shrub => {
                    let fresh = mix(self.look.leaves, rng.unit());
                    let kinds = [Leaf::HandTwig, Leaf::RoundTwig, Leaf::LongTwig, Leaf::Ficus];
                    let leaf = kinds[rng.below(kinds.len())];
                    for _ in 0..1 + rng.below(3) {
                        let mut rng = Rng::new(rng.bits(), "clump");
                        let radius = thing.size * rng.range(0.7, 1.1);
                        let center = thing.at + rng.heading() * (0.6 * thing.size) + Vec3::Y * (0.5 * radius);
                        let clump = Clump {
                            center,
                            radius,
                            is_crown: false,
                        };
                        self.clump(&clump, fresh, self.light(1.5), leaf, geometry, &mut rng);
                    }
                }
                Kind::TreeFern => self.tree_fern(thing.at + Vec3::Y * thing.size, thing.length, geometry, &mut rng),
                _ => {}
            }
        }
    }

    /// Fills an ellipsoid with the ends of branches, which point outwards.
    fn clump(&self, clump: &Clump, fresh: Vec3, light: f32, leaf: Leaf, geometry: &mut Geometry, rng: &mut Rng) {
        let size = if clump.is_crown {
            self.level.crown
        } else {
            self.level.leaf
        };
        let size = size.min(1.3 * clump.radius);
        let cards = LAYERS * PI * clump.radius * clump.radius / (size * size);
        // Clumps are flatter than balls.
        let reach = vec3(1.0, 0.6, 1.0) * clump.radius;
        for _ in 0..(cards as u32).max(3) {
            let out = direction(rng);
            let depth = 0.45 + 0.55 * rng.unit().sqrt();
            let half = 0.5 * size * rng.range(0.8, 1.25);
            let up = (out * vec3(1.0, 0.6, 1.0) + direction(rng) * 0.45).normalize_or(Vec3::Y);
            let right = up.cross(Vec3::Y * 0.4 + direction(rng)).normalize_or(Vec3::X);
            // Most leaves are at the end of a shoot.
            let middle = out * depth * reach - up * (0.3 * half);
            let bright = rng.range(0.82, 1.12) * light;
            geometry.card(clump.center + middle, right * half, up * half, leaf, |corner| {
                let inside = (middle + corner) / reach;
                let (out, depth) = (inside.normalize_or(Vec3::Y), inside.length().min(1.1));
                let shade = (0.22 + 0.78 * depth * depth) * (0.74 + 0.26 * out.y);
                ((out + Vec3::Y * 0.4).normalize_or(Vec3::Y), tint(fresh, shade * bright))
            });
        }
    }

    fn tree_fern(&self, top: Vec3, reach: f32, geometry: &mut Geometry, rng: &mut Rng) {
        let fresh = Vec3::from(self.look.plants.0).lerp(self.look.plants.1.into(), rng.unit());
        let light = self.light(top.y - self.forest.land.height(top.x, top.z) + 2.0);
        // The crown begins inside the trunk, with a few young fronds in the middle.
        let foot = top - Vec3::Y * (0.06 * reach);
        let young = 0.5 * reach / self.level.plant_size;
        self.plant(foot, young, Leaf::Fern, rng.heading(), fresh, light, geometry);
        let count = self.level.fronds;
        let start = rng.range(0.0, PI);
        for i in 0..count {
            let angle = start + 2.0 * PI * i as f32 / count as f32;
            let out = vec3(libm::cosf(angle), 0.0, libm::sinf(angle));
            let side = vec3(-out.z, 0.0, out.x) * (0.25 * reach);
            // Every frond rises first and then hangs down.
            let knee = top + out * (0.42 * reach) + Vec3::Y * (0.34 * reach * rng.range(0.7, 1.2));
            let end = top + out * reach * rng.range(0.85, 1.05) - Vec3::Y * (0.12 * reach);
            let [dark, bright] = [0.62, 0.95].map(|shade| Leaf::Fern.dye(tint(fresh, shade * light)));
            // The picture of the fern runs to a point at its lower edge, so the strip becomes narrow together with the picture.
            // Whole pictures would join to a dark plate in the crown.
            let rows = [
                (foot, 0.94, dark, 0.3),
                (knee, 0.45, bright, 1.0),
                (end, 0.0, bright, 1.0),
            ];
            let first = geometry.positions.len() as u32;
            for (point, v, color, wide) in rows {
                let normal = (Vec3::Y + out * 0.3).normalize();
                let half = 0.5 * wide;
                geometry.vertex(point + side * wide, normal, vec2(0.5 - half, v), color);
                geometry.vertex(point - side * wide, normal, vec2(0.5 + half, v), color);
            }
            geometry.weave(first, 2, 3);
        }
    }

    /// One of `parts` shares of the plants on the ground.
    pub(crate) fn undergrowth(&self, part: usize, parts: usize, geometry: &mut Geometry) {
        let land = &self.forest.land;
        let seed = land.data.seed;
        let mut rng = self.rng("undergrowth");
        let count = (self.look.growth * self.level.plants) as usize;
        for index in 0..count {
            let at = self.center + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * CELL;
            let (keep, kind, size, lean) = (rng.unit(), rng.range(-0.25, 0.25), rng.unit(), rng.heading());
            let shade = rng.unit();
            if index % parts != part {
                continue;
            }
            // Plants stand in groups, with open ground between them and on the trails.
            let crowd =
                0.5 + 0.45 * noise(seed ^ 31, at.x / 5.5, at.y / 5.5) + 0.3 * noise(seed ^ 32, at.x / 1.9, at.y / 1.9);
            let shore = land.shore(at);
            let crowd = crowd * (1.0 - self.trail(at)) + if (0.0..1.6).contains(&shore) { 0.35 } else { 0.0 };
            if keep > smooth(0.12, 0.72, crowd) || shore < -0.2 {
                continue;
            }
            let kind = kind + noise(seed ^ 33, at.x / 7.5, at.y / 7.5);
            // Neighbours are mostly of the same kind.
            let leaf = if shore < 1.6 {
                Leaf::Reed
            } else if land.room(at) < 0.5 {
                Leaf::Clover
            } else {
                const KINDS: [Leaf; 11] = [
                    Leaf::Tall,
                    Leaf::Calathea,
                    Leaf::Dock,
                    Leaf::Clover,
                    Leaf::Grass,
                    Leaf::Bracken,
                    Leaf::Fern,
                    Leaf::Seedling,
                    Leaf::Fern,
                    Leaf::Nettle,
                    Leaf::Rosette,
                ];
                let row = (0.5 + 0.5 * kind).clamp(0.0, 0.999) * KINDS.len() as f32;
                KINDS[row as usize]
            };
            let share = match leaf {
                Leaf::Clover => 0.55,
                Leaf::Dock | Leaf::Grass => 0.75,
                Leaf::Calathea | Leaf::Rosette => 0.9,
                Leaf::Seedling | Leaf::Tall | Leaf::Reed => 1.25,
                _ => 1.0,
            };
            let height = self.look.height * share * (0.5 + 0.95 * size * size) * (0.6 + 0.6 * crowd.min(1.2));
            let height = if land.room(at) < 0.5 { height.min(0.32) } else { height };
            let fresh = land.blend(at, |look| Vec3::from(look.plants.0).lerp(look.plants.1.into(), shade));
            self.plant(
                land.on(at) - Vec3::Y * 0.04,
                height,
                leaf,
                lean,
                fresh,
                self.light(0.0),
                geometry,
            );
        }
    }

    /// The plants on the branches.
    pub(crate) fn perches(&self, geometry: &mut Geometry) {
        let mut rng = self.rng("perched");
        for tree in self.cell.trees.iter().filter(|tree| tree.is_giant()) {
            for branch in tree.branches.iter().filter(|branch| branch.from.y - tree.foot.y < 34.0) {
                let mut rng = Rng::new(rng.bits(), "branch");
                let light = self.light(branch.from.y - tree.foot.y);
                self.perch(branch, tree.fresh, light, geometry, &mut rng);
            }
        }
    }

    /// A few crossed cards that grow from one foot.
    #[expect(clippy::too_many_arguments, reason = "all of them differ from plant to plant")]
    fn plant(&self, foot: Vec3, height: f32, leaf: Leaf, lean: Vec3, fresh: Vec3, light: f32, geometry: &mut Geometry) {
        let height = height * self.level.plant_size;
        let cards = if leaf == Leaf::Grass { 2 } else { self.level.cards };
        // The pictures are square and end a little above the lower edge.
        let wide = 0.5;
        // Turning by 60 or 90 degrees.
        let (cos, sin) = if cards == 3 { (0.5, 0.866) } else { (0.0, 1.0) };
        let mut across = lean;
        for i in 0..cards {
            let up = (Vec3::Y + lean * 0.22 * (i as f32 - 0.5)) * (0.5 * height);
            let [dark, bright] = [0.34, 1.0].map(|shade| tint(fresh, shade * light));
            geometry.card(foot + up, across * (wide * height), up, leaf, |corner| {
                // Round, as a plant is
                let normal = (Vec3::Y + corner.with_y(0.0) * (0.8 / height)).normalize_or(Vec3::Y);
                (normal, if corner.y < 0.0 { dark } else { bright })
            });
            across = vec3(across.x * cos - across.z * sin, 0.0, across.x * sin + across.z * cos);
        }
    }

    /// Small plants that live on a branch.
    fn perch(&self, branch: &Branch, fresh: Vec3, light: f32, geometry: &mut Geometry, rng: &mut Rng) {
        for _ in 0..self.level.perched {
            let share = rng.range(0.05, 0.75);
            let (size, lean) = (rng.range(0.35, 0.8), rng.heading());
            let foot = branch.point(share) + Vec3::Y * (0.8 * branch.radius_at(share));
            let leaf = if rng.chance(0.6) { Leaf::Fern } else { Leaf::Rosette };
            self.plant(foot, size, leaf, lean, fresh, light, geometry);
        }
    }

    pub(crate) fn lianas(&self, geometry: &mut Geometry) {
        let mut rng = self.rng("lianas");
        let land = &self.forest.land;
        let trees = self.cell.trees.iter().filter(|tree| !tree.clumps.is_empty());
        let branches: Vec<&Branch> = trees
            .flat_map(|tree| &tree.branches)
            .filter(|branch| branch.length > 2.5)
            .collect();
        if branches.is_empty() {
            return;
        }
        let count = self.look.lianas as usize;
        for i in 0..count {
            let mut hook = || branches[rng.below(branches.len())].point(rng.range(0.25, 1.0));
            let (from, other) = (hook(), hook());
            // Two of three hang down, the others swing from branch to branch.
            let is_bridge = i % 3 == 2 && from.distance(other) > 2.0;
            let ground = land.height(from.x, from.z);
            let length = rng.range(5.0, 21.0).min(from.y - ground - 2.6).max(1.0);
            let drift = rng.heading() * rng.range(0.2, 1.6);
            let sag = rng.range(1.5, 4.5);
            let radius = rng.range(0.022, 0.05);
            let shade = rng.range(0.7, 1.0);
            let point = |share: f32| {
                if is_bridge {
                    from.lerp(other, share) - Vec3::Y * (4.0 * sag * share * (1.0 - share))
                } else {
                    from + drift * (share * share) - Vec3::Y * (length * share)
                }
            };
            // They leave the ways free, so that nobody takes them for vines that hold.
            let is_clear = (0..=10).all(|step| {
                let point = point(step as f32 / 10.0);
                self.forest.routes.clearance(point) > 1.8 && self.forest.routes.rope_clearance(point) > 1.2
            });
            if !is_clear || i as f32 >= count as f32 * self.level.lianas {
                continue;
            }
            let (sides, rings) = self.level.liana;
            let mut tube = [Ring {
                center: from,
                radius,
                v: 0.0,
            }; 24];
            let rings = rings.min(tube.len());
            for (i, ring) in tube.iter_mut().enumerate().take(rings) {
                let share = i as f32 / (rings - 1) as f32;
                let thin = if is_bridge { 1.0 } else { 1.0 - 0.75 * share * share };
                *ring = Ring {
                    center: point(share),
                    radius: radius * thin,
                    v: share * length / 1.2,
                };
            }
            geometry.tube(&tube[..rings], sides, 1.0, |position, _| {
                tint(vec3(0.62, 0.56, 0.38), shade * self.light(position.y - ground))
            });
        }
    }
}
