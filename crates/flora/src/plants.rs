//! Everything green: the leaves of trees, plants on the ground, on trunks and on branches, and the vines that only decorate.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, Vec3Swizzles, ivec2, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{CELL, Habit, Kind, Leaf, Place, Spot, noise, smooth};

use crate::draw::{Layer, Parts, Pen};
use crate::forest::Forest;
use crate::geometry::{Cut, DYED, FIBRES, Geometry, Ring, tint};
use crate::thing::Thing;
use crate::tree::{Branch, Tree, Twig};
use crate::ways::OVER_ARENA;

/// The cards of a leafy shoot, from the most important one: how far it turns away from the shoot, in radians, its length and where it
/// begins, as shares of the shoot, and how far it is rolled around it.
const FAN: [(f32, f32, f32, f32); 4] = [
    (0.0, 1.0, 0.0, 0.0),
    (0.8, 0.84, 0.08, 0.5),
    (-0.75, 0.78, 0.2, -0.6),
    (0.2, 0.7, 0.4, 1.4),
];

/// Colour of the stem of a tree fern, as a share of that of the bark around it.
const STEM: Vec3 = vec3(0.170, 0.166, 0.142);

/// How high above the ground a loose vine ends: above the eye of the camera, which floats up to 4 m behind the hero.
pub(crate) const LOWEST_END: f32 = 5.0;

/// How far a vine winds between the points at which its way is looked at, and how far its leaves stand out from it.
const LEAF: f32 = 0.7;

/// One plant that grows from a foot.
#[derive(Clone, Copy)]
pub(crate) struct Plant {
    pub leaf: Leaf,
    pub foot: Vec3,
    /// Length of its leaves.
    pub height: f32,
    pub turn: f32,
    pub fresh: Vec3,
    pub light: f32,
}

/// Plants of one kind that stand together on the ground: old and tall ones in the middle, young ones around them.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    leaf: Leaf,
    middle: Vec2,
    /// Radius of the circle in which they stand.
    spread: f32,
    count: usize,
    /// How well they cover the ground in their middle, from 0 to 1.
    dense: f32,
    /// For everything else about them.
    rng: Rng,
}

/// No plants cover the ground farther away from their middle.
const COVER: f32 = 3.5;

/// How well plants that stand in a circle cover the ground at a distance from its middle, from 0 to 1.
fn covered(radius: f32, offset: Vec2) -> f32 {
    let (away, edge) = (offset.length_squared(), (radius + 0.6).min(COVER));
    if away < edge * edge {
        smooth(edge, 0.4 * radius, away.sqrt())
    } else {
        0.0
    }
}

impl Forest {
    /// Share of the light that groups of plants and bushes leave to the ground at a place: less than all of it below them, so that they stand
    /// there and do not float.
    pub fn light_below(&self, at: Vec2) -> f32 {
        let grid = self.land.grid;
        let (low, high) = (grid.cell_at(at - COVER), grid.cell_at(at + COVER));
        let cells = (low.y..=high.y).flat_map(|y| (low.x..=high.x).map(move |x| ivec2(x, y)));
        let cover = cells.filter_map(|cell| grid.index(cell)).map(|cell| {
            let groups = self.groups(cell).iter();
            let groups = groups.map(|group| group.dense * covered(group.spread, group.middle - at));
            let bushes = self.cells[cell].things.iter().filter(|thing| thing.kind == Kind::Shrub);
            groups.sum::<f32>() + bushes.map(|bush| covered(bush.size, bush.place() - at)).sum::<f32>()
        });
        1.0 - 0.35 * cover.sum::<f32>().min(1.0)
    }

    /// The groups of plants in a cell. They are the same whoever asks for them first.
    fn groups(&self, cell: usize) -> &[Group] {
        self.cells[cell].groups.get_or_init(|| {
            let place = self.land.grid.cell(cell);
            let center = self.land.grid.cell_center(place);
            let pen = Pen {
                forest: self,
                cell: &self.cells[cell],
                place,
                center,
                look: self.land.look(center),
                level: &self.land.data.levels[0],
                far: 0,
            };
            pen.sow()
        })
    }
}

/// Horizontal and across a direction.
fn aside(way: Vec3) -> Vec3 {
    vec3(-way.z, 0.0, way.x).normalize_or(Vec3::X)
}

fn heading(angle: f32) -> Vec3 {
    vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
}

impl Pen<'_> {
    /// One of `parts` equal shares of the leaves on trees, shrubs and tree ferns.
    pub(crate) fn canopy(&self, part: usize, parts: usize, geometry: &mut Geometry) {
        for tree in &self.cell.trees {
            for (index, twig) in tree.twigs.iter().enumerate().skip(part).step_by(parts) {
                let share = (twig.from.y - tree.foot.y) / tree.height;
                let out = (twig.from + twig.way - tree.point(share)).with_y(0.0);
                // It is dark near the trunk, except at its top, and wherever other leaves are above.
                let outside = smooth(0.04, 0.16, out.length() / tree.height).max(smooth(0.86, 0.98, share));
                let open = outside * f32::from(twig.light) / 255.0;
                let light = self.light(twig.from.y - tree.foot.y) * (0.35 + 0.65 * open);
                self.shoot(twig, index, tree.leaf, tree.fresh, light, out, geometry);
            }
        }
        for (index, thing) in self.cell.things.iter().enumerate() {
            if index % parts == part {
                match thing.kind {
                    Kind::Shrub => self.shrub(thing, geometry),
                    Kind::TreeFern => self.tree_fern(thing, geometry),
                    _ => {}
                }
            }
        }
    }

    /// Draws a leafy shoot. A coarser level has the first ones of the cards of a finer one, only larger. `index` counts the shoots of a
    /// tree, and `out` points away from its trunk.
    #[expect(clippy::too_many_arguments, reason = "all of them differ from shoot to shoot")]
    fn shoot(
        &self,
        twig: &Twig,
        index: usize,
        leaf: Leaf,
        fresh: Vec3,
        light: f32,
        out: Vec3,
        geometry: &mut Geometry,
    ) {
        let (cards, size) = if twig.is_crown {
            self.level.crown
        } else {
            self.level.leaf
        };
        // With less than one card per shoot some have none.
        let until = |index: usize| (index as f32 * cards) as usize;
        let cards = (until(index + 1) - until(index)).min(FAN.len());
        if cards == 0 {
            return;
        }
        let place = u64::from(twig.from.x.to_bits()) << 32 | u64::from(twig.way.z.to_bits());
        let mut rng = Rng::new(place, "shoot");
        let length = twig.way.length();
        let ahead = twig.way / length;
        let (side, rise) = (aside(ahead), ahead.cross(aside(ahead)));
        let out = out.normalize_or(ahead);
        let tone = fresh * (light * rng.range(0.82, 1.14));
        // Only close by a leafy shoot fills so many pixels that another triangle pays.
        let cut = if self.far == 0 { Cut::Close } else { Cut::Plain };
        for (turn, long, start, roll) in &FAN[..cards] {
            let (turn, roll) = (turn + rng.range(-0.2, 0.2), roll + rng.range(-0.8, 0.8));
            let across = side * libm::cosf(roll) + rise * libm::sinf(roll);
            let (sin, cos) = libm::sincosf(turn);
            let (way, across) = (ahead * cos + across * sin, across * cos - ahead * sin);
            let foot = twig.from + twig.way * *start;
            let tips = foot + way * (length * long * size);
            geometry.shoot(&[foot, tips], across, 1.0, leaf, cut, |share, side| {
                // Lit as a part of the round crown, not as a flat card.
                let normal = out * 0.5 + Vec3::Y * 0.7 + way * (0.7 * share - 0.2) + across * (0.3 * side);
                (normal.normalize_or(Vec3::Y), tint(tone, 0.40 + 0.60 * share))
            });
        }
    }

    /// A bush: shoots that spread from one foot, the outer ones lower.
    fn shrub(&self, thing: &Thing, geometry: &mut Geometry) {
        let mut rng = Rng::new(thing.seed, "leaves");
        let look = self.look;
        let leaf = look.twigs[rng.below(look.twigs.len())];
        let fresh = Vec3::from(look.leaves.0).lerp(look.leaves.1.into(), rng.unit());
        let count = 8 + rng.below(5);
        for index in 0..count {
            let out = heading(2.4 * index as f32 + rng.range(-0.4, 0.4));
            // From the upright ones in the middle to those that nearly lie on the ground.
            let lean = 0.15 + 1.05 * index as f32 / count as f32;
            let way = Vec3::Y * libm::cosf(lean) + out * libm::sinf(lean);
            let twig = Twig {
                from: thing.at + out * (0.12 * thing.size) - Vec3::Y * 0.05,
                way: way * (thing.size * rng.range(0.95, 1.55)),
                is_crown: false,
                light: u8::MAX,
            };
            self.shoot(&twig, index, leaf, fresh, self.light(1.0), out, geometry);
        }
    }

    /// The crown of a tree fern: young fronds that still rise, grown ones that arch, and old ones that hang along the trunk.
    fn tree_fern(&self, thing: &Thing, geometry: &mut Geometry) {
        let mut rng = Rng::new(thing.seed, "leaves");
        let top = thing.top();
        let fresh = Vec3::from(self.look.plants.0).lerp(self.look.plants.1.into(), rng.unit());
        let light = self.light(thing.size + 2.0);
        // Its stem is made of leaves as well, so that it thins out together with them right before the eye.
        if self.far < 2 {
            let first = geometry.end().0;
            let wood = Vec3::from(self.look.bark) * STEM;
            let light = self.light(0.5);
            let mut rings = thing.stem();
            for (index, ring) in rings.iter_mut().enumerate() {
                ring.v = index as f32;
            }
            // Each of its seven sides shows half of the fibres.
            geometry.tube(&rings, 7, 3.5, |_, normal| tint(wood, light * (0.80 + 0.20 * normal.y)));
            geometry.dye(first, DYED, FIBRES);
        }
        let start = rng.range(0.0, TAU);
        let count = self.level.fronds;
        for index in 0..count {
            let out = heading(start + 2.4 * index as f32 + rng.range(-0.2, 0.2));
            let reach = thing.length * rng.range(0.8, 1.1);
            // Middle and end of its way outwards and upwards, how green it is, and how bright.
            let (knee, end, green, shade) = match index * 7 / count {
                0 | 1 => ((0.22, 0.62), (0.80, 0.66), 1.0, 1.05),
                2..=4 => ((0.48, 0.42), (1.05, -0.06), 0.9, 0.95),
                _ => ((0.42, 0.10), (0.72, -0.60), 0.35, 0.66),
            };
            let place = |(ahead, up): (f32, f32)| top + (out * ahead + Vec3::Y * up) * reach;
            let (knee, end) = (place(knee), place(end));
            let bend = |share: f32| top.lerp(knee, share).lerp(knee.lerp(end, share), share);
            let points = if self.far < 2 { 5 } else { 3 };
            let mut spine = [top; 5];
            for (i, point) in spine.iter_mut().enumerate().take(points) {
                *point = bend(i as f32 / (points - 1) as f32);
            }
            let color = fresh.lerp(vec3(1.0, 0.72, 0.38) * fresh.y, 1.0 - green);
            let tilt = rng.range(-0.25, 0.25);
            let across = (aside(out) + Vec3::Y * tilt).normalize();
            let wide = 0.24 * reach;
            if self.is_over_arena(end, wide) {
                continue;
            }
            geometry.frond(&spine[..points], across, wide, |share| {
                let normal = Vec3::Y + out * (0.8 * share - 0.1);
                (
                    normal.normalize(),
                    tint(color, light * shade * (0.55 + 0.45 * share.min(0.6) / 0.6)),
                )
            });
        }
    }

    /// Whether something that reaches so far around a point hangs low over an arena.
    fn is_over_arena(&self, point: Vec3, reach: f32) -> bool {
        let land = &self.forest.land;
        let mut near = land
            .arenas()
            .filter(|arena| arena.distance(point.xz()) < Place::ARENA + reach);
        near.any(|arena| point.y - reach < land.on(arena).y + OVER_ARENA)
    }

    /// Distance from a place on the ground to the nearest trunk. Negative inside.
    fn beside_trunk(&self, at: Vec2) -> f32 {
        let around = self.forest.land.grid.around(self.place, 1);
        let trees = around.flat_map(|cell| &self.forest.cells[cell].trees);
        trees
            .map(|tree| vec2(tree.foot.x, tree.foot.z).distance(at) - 1.2 * tree.radius)
            .fold(f32::MAX, f32::min)
    }

    /// How well a place suits a plant. Below -1 it does not grow there.
    fn liking(&self, habit: &Habit, at: Vec2) -> f32 {
        let likes = habit.likes;
        let shore = self.forest.land.shore(at);
        if likes == Spot::Mud {
            return -(shore - 0.5).abs();
        }
        let trunk = self.beside_trunk(at);
        let suits = match likes {
            Spot::Trunks => -0.25 * (trunk - 0.7).abs().min(3.0),
            Spot::Sun => 0.25 * trunk.min(4.0),
            _ => 0.0,
        };
        // A carpet does not mind being trodden on.
        let trodden = if habit.height.1 < 0.35 {
            0.0
        } else {
            0.8 * self.trail(at)
        };
        suits - trodden - if shore < 0.6 { 2.0 } else { 0.0 }
    }

    /// How much a place belongs to a thicket, from -1 to 1. The groups of all kinds move there, and between the thickets the ground is bare.
    fn thicket(&self, at: Vec2) -> f32 {
        noise(self.forest.land.data.seed ^ 31, at.x / 6.5, at.y / 6.5)
    }

    /// How far leaves and feet have trodden down the plants at a place, from 0 to 1: on trails, and where somebody has to stand.
    fn trodden(&self, at: Vec2) -> f32 {
        self.trail(at).max(smooth(0.6, -0.4, self.forest.land.room(at)))
    }

    /// Finds a place for every group of plants in this cell.
    fn sow(&self) -> Box<[Group]> {
        let mut rng = self.rng("undergrowth");
        let mut groups = Vec::new();
        for (leaf, rate) in &self.look.growth {
            for _ in 0..(rate + rng.unit()) as usize {
                groups.extend(self.gather(*leaf, Rng::new(rng.bits(), "group")));
            }
        }
        groups.into()
    }

    /// A group of plants where they like it best, if they like it at all.
    fn gather(&self, leaf: Leaf, mut rng: Rng) -> Option<Group> {
        let habit = &self.forest.land.data.habits[&leaf];
        let places = (0..8).filter_map(|_| {
            let at = self.center + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * CELL;
            let liking = self.liking(habit, at);
            (liking > -1.0).then(|| (liking + 1.5 * self.thicket(at), at))
        });
        let (_, middle) = places.max_by(|a, b| a.0.total_cmp(&b.0))?;
        let (least, most) = habit.group;
        let count = least + rng.below(most + 1 - least);
        Some(Group {
            leaf,
            middle,
            spread: habit.spread * (count as f32 / most as f32).sqrt(),
            count,
            dense: (0.3 * count as f32).min(1.0) * smooth(0.0, 0.6, habit.height.1) * (1.0 - self.trodden(middle)),
            rng,
        })
    }

    /// One of `parts` shares of the plants on the ground.
    pub(crate) fn undergrowth(&self, part: usize, parts: usize, geometry: &mut Geometry) {
        let cell = self.forest.land.grid.index(self.place).unwrap_or(0);
        let groups = self.forest.groups(cell).iter().skip(part).step_by(parts);
        groups.for_each(|group| self.group(group, geometry));
    }

    fn group(&self, group: &Group, geometry: &mut Geometry) {
        let land = &self.forest.land;
        let habit = &land.data.habits[&group.leaf];
        let (middle, spread, count, mut rng) = (group.middle, group.spread, group.count, group.rng.clone());
        // Far away a few larger ones stand for all.
        let drawn = libm::ceilf(count as f32 * self.level.plants) as usize;
        let tone = rng.unit();
        for index in 0..count {
            let away = if count < 3 {
                rng.unit()
            } else {
                ((index as f32 + rng.unit()) / count as f32).sqrt()
            };
            let out = rng.heading();
            let at = middle + vec2(out.x, out.z) * (spread * away);
            let (age, turn, shade) = (rng.unit(), rng.range(0.0, TAU), rng.range(-0.25, 0.25));
            let luck = rng.unit();
            if index >= drawn {
                continue;
            }
            let shore = land.shore(at);
            let is_dry = if habit.likes == Spot::Mud {
                shore > -0.8
            } else {
                shore > 0.3
            };
            if !is_dry || self.beside_trunk(at) < 0.0 {
                continue;
            }
            let age = (1.0 - 0.7 * away) * (0.4 + 0.6 * age);
            let height = habit.height.0 + (habit.height.1 - habit.height.0) * age;
            // Little grows where many walk, and it stays low.
            let trodden = self.trodden(at);
            let height = (height * self.look.lush).min(0.3 / trodden.max(0.1));
            if luck < 0.6 * trodden {
                continue;
            }
            let tone = (tone + shade).clamp(0.0, 1.0);
            let fresh = land.blend(at, |look| Vec3::from(look.plants.0).lerp(look.plants.1.into(), tone));
            let plant = Plant {
                leaf: group.leaf,
                foot: land.on(at) - Vec3::Y * 0.03,
                height,
                turn,
                fresh,
                // Leaves turn to the light, so they are brighter than the ground below them.
                light: self.light(7.0),
            };
            self.plant(&plant, geometry);
        }
    }

    /// Draws a plant as it grows on the ground.
    pub(crate) fn plant(&self, plant: &Plant, geometry: &mut Geometry) {
        let lean = self.forest.land.data.habits[&plant.leaf].lean;
        self.spread(plant, lean, geometry);
    }

    /// Draws a plant whose leaves lean by these angles at the foot and at the tips: its picture several times around the foot, so that it
    /// is round from every side and full from above.
    fn spread(&self, plant: &Plant, (low, high): (f32, f32), geometry: &mut Geometry) {
        let habit = &self.forest.land.data.habits[&plant.leaf];
        let cards = habit.cards.min(self.level.cards);
        let height = plant.height * self.level.plant_size;
        // Two would hide behind each other if they stood opposite.
        let step = if cards == 2 { 0.27 * TAU } else { TAU / cards as f32 };
        // A cushion is much wider than high. Its pictures cross in the middle, because around the foot they would be a ring with a hole.
        let cross = if plant.leaf == Leaf::Clover { 0.6 } else { 0.0 };
        // The tall one is a wide fan on thin stalks: a fifth corner takes away a quarter of its card.
        let cut = if plant.leaf == Leaf::Tall && self.far < 2 {
            Cut::Close
        } else {
            Cut::Plain
        };
        for index in 0..cards {
            let uneven = libm::sinf(7.0 * plant.turn + 2.3 * index as f32);
            let out = heading(plant.turn + step * (index as f32 + 0.2 * uneven));
            let way = |lean: f32| {
                let (sin, cos) = libm::sincosf((lean * (1.0 + 0.12 * uneven)).to_radians());
                Vec3::Y * cos + out * sin
            };
            let height = height * (0.92 + 0.08 * uneven);
            let foot = plant.foot - (way(0.5 * (low + high)) * (cross * height)).with_y(0.0);
            let is_bent = high - low > 18.0 && self.far < 2;
            // It is dark between the stalks. On a flat card it has to grow brighter evenly, see `Geometry::shoot`.
            let lit = |share: f32| if is_bent { share.min(0.7) / 0.7 } else { share };
            let color = |share: f32| tint(plant.fresh, plant.light * (0.26 + 0.74 * lit(share)));
            let normal = |share: f32, side: f32| {
                let normal = Vec3::Y * 0.8 + out * (0.7 * share) + aside(out) * (0.3 * side);
                (normal.normalize(), color(share))
            };
            if is_bent {
                let knee = foot + way(low) * (0.5 * height);
                let tips = knee + way(high) * (0.5 * height);
                geometry.shoot(
                    &[foot, knee, tips],
                    aside(out),
                    habit.width,
                    plant.leaf,
                    Cut::Plain,
                    normal,
                );
            } else {
                let tips = foot + way(0.5 * (low + high)) * height;
                geometry.shoot(&[foot, tips], aside(out), habit.width, plant.leaf, cut, normal);
            }
        }
    }

    /// A small plant on old wood.
    pub(crate) fn small_plant(&self, foot: Vec3, height: f32, light: f32, rng: &mut Rng, geometry: &mut Geometry) {
        let leaf = [Leaf::Fern, Leaf::Fern, Leaf::Clover, Leaf::Seedling, Leaf::Rosette][rng.below(5)];
        let plant = Plant {
            leaf,
            foot,
            height: if leaf == Leaf::Clover { 0.45 * height } else { height },
            turn: rng.range(0.0, TAU),
            fresh: Vec3::from(self.look.plants.0).lerp(self.look.plants.1.into(), rng.unit()),
            light,
        };
        self.plant(&plant, geometry);
    }

    /// What lives on the trees: ferns on their branches, some of which hang down, and leaves that climb up the trunks.
    pub(crate) fn perches(&self, parts: &mut Parts) {
        let mut rng = self.rng("perched");
        for tree in self.cell.trees.iter().filter(|tree| tree.is_giant()) {
            let mut climbing = Rng::new(rng.bits(), "climbing");
            self.climb(tree, parts, &mut climbing);
            let geometry = parts.at(Layer::Foliage);
            let low = |branch: &&Branch| branch.radius > 0.13 && branch.from.y - tree.foot.y < 30.0;
            for branch in tree.branches.iter().filter(low) {
                let mut rng = Rng::new(rng.bits(), "branch");
                let light = self.light(branch.from.y - tree.foot.y);
                for index in 0..self.level.perched {
                    let share = rng.range(0.04, 0.7);
                    let radius = branch.radius_at(share);
                    let (height, hangs) = (rng.range(0.35, 0.85), index % 3 == 1);
                    let leaf = [Leaf::Fern, Leaf::Rosette, Leaf::Bracken, Leaf::Fern][rng.below(4)];
                    let plant = Plant {
                        leaf: if hangs { Leaf::Fern } else { leaf },
                        foot: branch.point(share) + Vec3::Y * (radius * if hangs { -0.5 } else { 0.8 }),
                        height,
                        turn: rng.range(0.0, TAU),
                        fresh: tree.fresh * rng.range(0.85, 1.05),
                        light,
                    };
                    if hangs {
                        self.spread(&plant, (95.0, 150.0), geometry);
                    } else {
                        self.plant(&plant, geometry);
                    }
                }
            }
        }
    }

    /// Climbing plants on a trunk: stems that wind upwards, with leaves on both sides that lie on the bark. They leave ladders and
    /// platforms free.
    fn climb(&self, tree: &Tree, parts: &mut Parts, rng: &mut Rng) {
        const STEMS: usize = 3;
        let routes = &self.forest.routes;
        let platform = self.cell.stops.iter().map(|stop| &routes.stops[*stop]);
        let platform = platform.filter(|stop| stop.foot.distance(tree.foot) < 1.0);
        let highest = platform.map(|stop| stop.center.y - 1.0 - tree.foot.y);
        let highest = highest.chain(tree.hut.map(|hut| hut.floor.y - 0.8 - tree.foot.y));
        let highest = highest.fold(11.0, f32::min);
        let kinds = [Leaf::Ficus, Leaf::LongTwig, Leaf::RoundTwig, Leaf::FeatherTwig];
        for _ in 0..STEMS {
            let mut rng = Rng::new(rng.bits(), "stem");
            let (start, phase) = (rng.range(0.0, TAU), rng.range(0.0, TAU));
            let (winding, tall) = (rng.range(-0.09, 0.09), highest * rng.range(0.35, 1.0));
            let leaf = kinds[rng.below(kinds.len())];
            // Leaves in the shade of a trunk are of a deeper green than those of the crown.
            let deep = tree.fresh * vec3(0.52, 0.72, 0.48) * rng.range(0.85, 1.15);
            let way = |above: f32| start + winding * above + 0.22 * libm::sinf(0.9 * above + phase);
            let is_free = |place: Vec3| {
                let ladders = routes.ladders.iter();
                ladders
                    .map(|ladder| ladder.anchor - place)
                    .all(|away| away.with_y(0.0).length_squared() > 1.7)
            };
            // It ends below a place that has to stay free.
            let pieces = 8;
            let place = |piece: usize| {
                let above = tall * piece as f32 / pieces as f32;
                tree.bark(above, heading(way(above)))
            };
            let free = (0..=pieces).take_while(|piece| is_free(place(*piece))).count();
            if free < 3 {
                continue;
            }
            let tall = tall * (free - 1) as f32 / pieces as f32;
            if self.far == 0 {
                let mut stem = [Ring {
                    center: Vec3::ZERO,
                    radius: 0.0,
                    v: 0.0,
                }; 9];
                for (piece, ring) in stem.iter_mut().enumerate().take(free) {
                    let radius = 0.034 * (1.0 - 0.7 * piece as f32 / pieces as f32);
                    *ring = Ring {
                        center: place(piece),
                        radius,
                        v: 0.4 * piece as f32,
                    };
                }
                let light = self.light(1.0);
                parts.at(Layer::Wood).tube(&stem[..free], 3, 1.0, |_, normal| {
                    tint(vec3(0.62, 0.62, 0.36), light * (0.75 + 0.25 * normal.y))
                });
            }
            let count = self.level.climbing / STEMS;
            for index in 0..count {
                let mut rng = Rng::new(rng.bits(), "leaf");
                let share = (index as f32 + rng.range(0.1, 0.9)) / count as f32;
                let above = 0.05 + tall * share;
                let out = heading(way(above));
                let side = if index % 2 == 0 { 1.0 } else { -1.0 };
                let across = aside(out) * side;
                // Larger ones below, and the last ones point upwards.
                let size = rng.range(0.32, 0.70) * (1.15 - 0.55 * share) * self.level.plant_size;
                let up = rng.range(-0.5, 1.1) + share;
                let ahead = (across + Vec3::Y * up + out * rng.range(0.12, 0.4)).normalize();
                // They lie one upon the other, and it is dark below.
                let top = rng.unit();
                let foot = tree.bark(above, out) + out * (0.02 + 0.08 * top);
                let tone = self.light(above) * rng.range(0.85, 1.05) * (0.45 + 0.55 * top);
                let wide = ahead.cross(out).normalize_or(across);
                let geometry = parts.at(Layer::Foliage);
                geometry.shoot(
                    &[foot, foot + ahead * size],
                    wide,
                    1.0,
                    leaf,
                    Cut::Plain,
                    |share, side| {
                        let normal = out + Vec3::Y * 0.6 + wide * (0.35 * side);
                        (normal.normalize(), tint(deep, tone * (0.55 + 0.45 * share)))
                    },
                );
            }
        }
    }

    /// Vines that only decorate: thin strands that hang side by side, aerial roots down to the ground, garlands from branch to branch, and
    /// thick old ones that wind up from the ground.
    pub(crate) fn lianas(&self, parts: &mut Parts) {
        let mut rng = self.rng("lianas");
        let land = &self.forest.land;
        let trees = self.cell.trees.iter().filter(|tree| tree.twigs.is_green());
        let branches: Vec<&Branch> = trees
            .flat_map(|tree| tree.branches.iter())
            .filter(|branch| branch.length > 2.5)
            .collect();
        if branches.is_empty() {
            return;
        }
        let trunks: Vec<(Vec2, f32)> = self
            .cell
            .trees
            .iter()
            .map(|tree| (tree.foot.xz(), tree.radius))
            .collect();
        let count = self.look.lianas as usize;
        for index in 0..count {
            let mut rng = Rng::new(rng.bits(), "liana");
            if index as f32 >= count as f32 * self.level.lianas {
                continue;
            }
            let branch = branches[rng.below(branches.len())];
            let place = rng.range(0.15, 0.95);
            let from = branch.point(place);
            let ground = land.height(from.x, from.z);
            let high = from.y - ground;
            match index % 6 {
                0 | 3 | 4 => {
                    // Roots that have reached the ground stand beside the trunk, out of the way of everybody.
                    let is_root = rng.chance(0.3)
                        && trunks
                            .iter()
                            .any(|(foot, radius)| foot.distance(from.xz()) < radius + 1.5);
                    for strand in 0..2 + rng.below(2) {
                        let from = branch.point((place + rng.range(-0.09, 0.09)).clamp(0.05, 1.0));
                        let drift = rng.heading() * rng.range(0.2, 1.3);
                        // Its end stays above the eye of the camera, not only above the hero.
                        let high = from.y - land.height(from.x + drift.x, from.z + drift.z);
                        let hangs = rng.range(3.0, 14.0).min(high - LOWEST_END);
                        let length = if is_root { high + 0.1 } else { hangs };
                        if length < 2.0 {
                            continue;
                        }
                        let radius = rng.range(0.009, 0.02);
                        // The first one of them is alive.
                        let leaves = if strand == 0 { 0.8 } else { 0.0 };
                        // None hangs like a cable.
                        let (sway, turn) = (
                            heading(rng.range(0.0, TAU)) * rng.range(0.06, 0.24),
                            rng.range(0.0, TAU),
                        );
                        self.liana(
                            |share| {
                                let wave = libm::sinf(7.5 * share + turn) * (4.0 * share).min(1.0);
                                from + drift * (share * share) + sway * wave - Vec3::Y * (length * share)
                            },
                            (radius, if is_root { 0.8 } else { 0.0 }),
                            length,
                            leaves,
                            parts,
                            &mut rng,
                        );
                    }
                }
                1 | 5 => {
                    let to = branches[rng.below(branches.len())].point(rng.range(0.25, 1.0));
                    // It hangs no deeper below its lower end than there is room above the eye of the camera.
                    let low = if from.y < to.y { from } else { to };
                    let room = low.y - land.height(low.x, low.z) - LOWEST_END;
                    let sag =
                        (rng.range(0.10, 0.28) * from.distance(to) + 0.6).min(room + 0.25 * (from.y - to.y).abs());
                    if from.distance(to) > 2.0 && room > 0.0 && sag > 0.3 {
                        let leaves = if rng.chance(0.6) { 1.0 } else { 0.0 };
                        self.liana(
                            |share| from.lerp(to, share) - Vec3::Y * (4.0 * sag * share * (1.0 - share)),
                            (rng.range(0.012, 0.034), 1.0),
                            from.distance(to) + sag,
                            leaves,
                            parts,
                            &mut rng,
                        );
                    }
                }
                _ => {
                    let out = rng.heading() * rng.range(0.6, 2.6);
                    let foot = land.on(vec2(from.x + out.x, from.z + out.z)) - Vec3::Y * 0.2;
                    let (wide, phase) = (rng.range(0.25, 0.6), rng.range(0.0, TAU));
                    self.liana(
                        |share| {
                            // Already bent where it leaves the ground, or it would stand there like a pole.
                            let turn = phase + 6.0 * share;
                            let wound = heading(turn) * (wide * libm::sqrtf(libm::sinf(PI * share).max(0.0)));
                            from.lerp(foot, share) + wound - Vec3::Y * (0.12 * high * libm::sinf(PI * share))
                        },
                        (rng.range(0.028, 0.05), 1.25),
                        1.1 * high,
                        if rng.chance(0.5) { 0.7 } else { 0.0 },
                        parts,
                        &mut rng,
                    );
                }
            }
        }
    }

    /// Draws a vine along a line, unless it hangs in a way, so that nobody takes it for one that holds. It has two radii, at its beginning
    /// and as a share of that at its end, and so many leafy shoots per metre. One that thins out to nothing ends in a leaf if it is alive.
    fn liana(
        &self,
        point: impl Fn(f32) -> Vec3,
        (radius, thin): (f32, f32),
        length: f32,
        leaves: f32,
        parts: &mut Parts,
        rng: &mut Rng,
    ) {
        let routes = &self.forest.routes;
        let is_clear = (0..=10).all(|step| {
            let point = point(step as f32 / 10.0);
            routes.clearance(point) > 1.8 && routes.rope_clearance(point) > 1.2 && !self.is_over_arena(point, LEAF)
        });
        if !is_clear {
            return;
        }
        let ground = self.forest.land.height(point(0.0).x, point(0.0).z);
        let shade = rng.range(0.7, 1.0);
        let (sides, rings) = self.level.liana;
        let sides = if radius < 0.03 { 3 } else { sides };
        let mut tube = [Ring {
            center: Vec3::ZERO,
            radius,
            v: 0.0,
        }; 24];
        let rings = rings.min(tube.len());
        for (i, ring) in tube.iter_mut().enumerate().take(rings) {
            let share = i as f32 / (rings - 1) as f32;
            // A living end is thin, but not cut off.
            let taper = if thin > 0.0 {
                1.0 + (thin - 1.0) * share
            } else {
                1.0 - 0.95 * share.powi(3)
            };
            *ring = Ring {
                center: point(share),
                radius: radius * taper,
                v: share * length / 1.2,
            };
        }
        parts
            .at(Layer::Wood)
            .tube(&tube[..rings], sides, 1.0, |position, normal| {
                let light = self.light(position.y - ground) * (0.8 + 0.2 * normal.y);
                tint(vec3(1.0, 0.88, 0.62), shade * light)
            });
        let fresh = Vec3::from(self.look.leaves.0).lerp(self.look.leaves.1.into(), rng.unit());
        let leaf = if rng.chance(0.5) { Leaf::RoundTwig } else { Leaf::Ficus };
        let has_tip = thin == 0.0 && leaves > 0.0;
        for index in 0..(leaves * length) as usize + usize::from(has_tip) {
            let is_tip = has_tip && index == 0;
            let foot = point(if is_tip { 1.0 } else { rng.range(0.05, 0.95) });
            let way = rng.heading() + Vec3::Y * rng.range(-0.9, 0.3);
            let way = if is_tip { point(1.0) - point(0.95) } else { way };
            let twig = Twig {
                from: foot,
                way: way.normalize_or(Vec3::NEG_Y) * rng.range(0.3, 0.55),
                is_crown: true,
                light: u8::MAX,
            };
            let light = self.light(foot.y - ground);
            self.shoot(
                &twig,
                index,
                leaf,
                fresh,
                light,
                twig.way.with_y(0.0),
                parts.at(Layer::Foliage),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use ts_worldgen::WorldData;

    use super::*;
    use crate::draw::WOOD;
    use crate::forest::Forest;

    /// The lowest corners of everything in a mesh that hangs together.
    fn lowest(geometry: &Geometry) -> Vec<Vec3> {
        let mut leads: Vec<usize> = (0..geometry.positions.len()).collect();
        let lead = |leads: &mut Vec<usize>, mut corner: usize| {
            while leads[corner] != corner {
                leads[corner] = leads[leads[corner]];
                corner = leads[corner];
            }
            corner
        };
        for side in geometry.indices.chunks(3).flat_map(|c| [[c[0], c[1]], [c[1], c[2]]]) {
            let [a, b] = side.map(|corner| lead(&mut leads, corner as usize));
            leads[a] = b;
        }
        let mut low = vec![Vec3::MAX; leads.len()];
        for (corner, position) in geometry.positions.iter().enumerate() {
            let piece = &mut low[lead(&mut leads, corner)];
            if position[1] < piece.y {
                *piece = Vec3::from(*position);
            }
        }
        low.retain(|point| *point != Vec3::MAX);
        low
    }

    /// The camera floats up to 4 m behind the hero and 2 m above. A vine that ended there would stand in the picture like a cable.
    #[test]
    fn no_vine_ends_before_the_camera() {
        let forest = Forest::grow(WorldData::small());
        let mut parts = Parts::default();
        let mut loose = 0;
        for cell in 0..forest.cells.len() {
            parts.clear(Vec3::ZERO);
            forest.draw(cell, WOOD, 0, &mut parts);
            for low in lowest(parts.get(Layer::Wood)) {
                let free = low.y - forest.land.height(low.x, low.z);
                // Nobody stands on the ridge.
                if forest.land.outside(low.xz()) > 0.0 {
                    continue;
                }
                loose += usize::from(free > 1.0);
                assert!(
                    !(1.0..LOWEST_END - 0.5).contains(&free),
                    "one ends {free} m above the ground at {low}"
                );
            }
        }
        assert!(loose > 100, "only {loose} loose ends");
    }
}
