//! Nothing floats: whatever lies or stands around touches the ground wherever somebody can look below it. Measured on what is drawn.

use glam::{Vec2, Vec3, vec2};
use ts_flora::{Forest, Geometry, Layer, Parts, STEPS, Thing};
use ts_worldgen::{Kind, WorldData};

/// The step that draws the things of a cell.
const THINGS: usize = STEPS - 29;
/// Nobody sees so little air below a thing, because leaves and plants lie on the ground.
const HAIR: f32 = 0.05;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Calls `check` for all things of some kinds within the map, with the mesh in which they are drawn.
fn look_at(
    forest: &Forest,
    kinds: &[Kind],
    layer: Layer,
    level: usize,
    mut check: impl FnMut(&Thing, &Geometry),
) -> usize {
    let mut parts = Parts::default();
    let mut count = 0;
    for (cell, trees) in forest.cells.iter().enumerate() {
        let things = trees.things.iter().filter(|thing| kinds.contains(&thing.kind));
        let mut things = things
            .filter(|thing| forest.land.outside(flat(thing.at)) < 0.0)
            .peekable();
        if things.peek().is_none() {
            continue;
        }
        parts.clear(Vec3::ZERO);
        forest.draw(cell, THINGS, level, &mut parts);
        for thing in things {
            count += 1;
            check(thing, parts.get(layer));
        }
    }
    count
}

/// Height above the ground, or above the water that covers it.
fn air(forest: &Forest, point: Vec3) -> f32 {
    let ground = forest.land.height(point.x, point.z);
    let water = forest.land.water(flat(point)).map_or(f32::MIN, |water| water.level);
    point.y - ground.max(water)
}

/// Air below a thing where a plane across it cuts its mesh: in the middle of the strips `aside`, so many metres `ahead`.
fn air_below(forest: &Forest, mesh: &Geometry, thing: &Thing, ahead: f32, aside: [f32; 2]) -> f32 {
    let across = thing.aside().normalize();
    let mut lowest = Vec3::MAX;
    for corners in mesh.indices.chunks(3) {
        let corners = [0, 1, 2].map(|i| Vec3::from(mesh.positions[corners[i] as usize]) - thing.at);
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b])) {
            let (from, to) = (a.dot(thing.ahead) - ahead, b.dot(thing.ahead) - ahead);
            if from * to > 0.0 || (from - to).abs() < 1e-4 {
                continue;
            }
            let point = a.lerp(b, from / (from - to));
            if point.y < lowest.y && (aside[0]..aside[1]).contains(&point.dot(across)) {
                lowest = point;
            }
        }
    }
    assert!(lowest != Vec3::MAX, "nothing is drawn {ahead} m along {thing:?}");
    air(forest, thing.at + lowest)
}

/// Worst place of all, for the message.
#[derive(Default)]
struct Worst(f32, Vec2);

impl Worst {
    fn see(&mut self, air: f32, thing: &Thing) {
        if air > self.0 {
            *self = Self(air, flat(thing.at));
        }
    }
}

/// A wreck weighs as much as three elephants, and a pile of trunks more than that: neither stands on its toes on a slope.
#[test]
fn heavy_things_lie_on_the_ground_with_all_of_their_length() {
    let forest = Forest::grow(WorldData::of_the_game());
    for level in 0..2 {
        let mut worst = [Worst::default(), Worst::default()];
        let wrecks = look_at(&forest, &[Kind::Engine], Layer::Metal, level, |thing, mesh| {
            for step in -6..=6 {
                let ahead = 0.05 * step as f32 * thing.length;
                // Both edges of both tracks.
                for aside in [[-1.55, -1.35], [-0.95, -0.75], [0.75, 0.95], [1.35, 1.55]] {
                    worst[0].see(air_below(&forest, mesh, thing, ahead, aside), thing);
                }
            }
        });
        let piles = look_at(&forest, &[Kind::Pile], Layer::Wood, level, |thing, mesh| {
            for step in -7..=7 {
                let ahead = 0.06 * step as f32 * thing.length;
                for log in [-2.04, 0.0, 2.04] {
                    let aside = [log - 0.6, log + 0.6].map(|aside| aside * thing.size);
                    worst[1].see(air_below(&forest, mesh, thing, ahead, aside), thing);
                }
            }
        });
        let [wreck, pile] = worst;
        println!(
            "level {level}: {wrecks} wrecks with at most {:.2} m of air, {piles} piles with {:.2} m",
            wreck.0, pile.0
        );
        assert!(wrecks > 10 && piles > 20, "{wrecks} wrecks and {piles} piles");
        assert!(
            wreck.0 < HAIR,
            "{:.2} m of air below the tracks at {}",
            wreck.0,
            wreck.1
        );
        assert!(pile.0 < HAIR, "{:.2} m of air below the logs at {}", pile.0, pile.1);
    }
}

/// A fallen trunk may lie across a ditch, but it has to rest on something on both sides of it.
#[test]
fn logs_and_pipes_rest_on_both_ends() {
    let forest = Forest::grow(WorldData::of_the_game());
    for (kind, layer) in [(Kind::Log, Layer::Wood), (Kind::Pipe, Layer::Metal)] {
        let (mut ends, mut middle) = (Worst::default(), Worst::default());
        let count = look_at(&forest, &[kind], layer, 0, |thing, mesh| {
            let below = |share: f32| {
                let aside = [-0.7 * thing.size, 0.7 * thing.size];
                air_below(&forest, mesh, thing, share * thing.length, aside)
            };
            for side in [-1.0, 1.0] {
                let nearest = [0.1, 0.2, 0.3, 0.38, 0.46].map(|share| below(side * share));
                ends.see(nearest.into_iter().fold(f32::MAX, f32::min), thing);
            }
            (-9..=9).for_each(|step| middle.see(below(0.05 * step as f32), thing));
        });
        println!(
            "{count} times {kind:?}: {:.2} m of air at an end, {:.2} m anywhere",
            ends.0, middle.0
        );
        assert!(count > 10, "{count} times {kind:?}");
        assert!(
            ends.0 < HAIR,
            "one end of a {kind:?} is {:.2} m above the ground at {}",
            ends.0,
            ends.1
        );
        assert!(
            middle.0 < 0.4,
            "{:.2} m of air below a {kind:?} at {}",
            middle.0,
            middle.1
        );
    }
}

/// The corners of everything in a mesh that hangs together.
fn pieces(mesh: &Geometry) -> Vec<Vec<Vec3>> {
    fn lead(leads: &mut [usize], mut corner: usize) -> usize {
        while leads[corner] != corner {
            leads[corner] = leads[leads[corner]];
            corner = leads[corner];
        }
        corner
    }
    let mut leads: Vec<usize> = (0..mesh.positions.len()).collect();
    for side in mesh.indices.chunks(3).flat_map(|c| [[c[0], c[1]], [c[1], c[2]]]) {
        let [a, b] = side.map(|corner| lead(&mut leads, corner as usize));
        leads[a] = b;
    }
    let mut pieces = vec![Vec::new(); leads.len()];
    for (corner, position) in mesh.positions.iter().enumerate() {
        pieces[lead(&mut leads, corner)].push(Vec3::from(*position));
    }
    pieces.retain(|piece| !piece.is_empty());
    pieces
}

/// Several stand together, and the ground below them is not level.
#[test]
fn every_mushroom_has_its_foot_in_the_ground() {
    let forest = Forest::grow(WorldData::of_the_game());
    let kinds = [
        (Kind::Mushroom, Layer::Stone, 101),
        // Those that glow are made like leaves.
        (Kind::Glowcap, Layer::Foliage, 12),
    ];
    for ((kind, layer, least), (level, together)) in kinds.into_iter().flat_map(|kind| [(kind, (0, 5)), (kind, (1, 3))])
    {
        let mut worst = Worst::default();
        let count = look_at(&forest, &[kind], layer, level, |thing, mesh| {
            let reach = 0.35 * 4.0 * thing.size + 0.04 + 0.2 * thing.size;
            // Both rings of a stem, and nothing else is drawn with so few corners.
            let stems = pieces(mesh).into_iter().filter(|piece| {
                piece.len() == 12
                    && piece
                        .iter()
                        .all(|corner| flat(*corner).distance(flat(thing.at)) < reach + 0.01)
            });
            let mut stems = stems.peekable();
            assert!(stems.peek().is_some(), "no stem at level {level} of {thing:?}");
            let mut seen = 0;
            for stem in stems {
                seen += 1;
                let foot = stem.into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).expect("a corner");
                worst.see(air(&forest, foot), thing);
            }
            assert!(seen >= together, "{seen} stems at level {level} of {thing:?}");
        });
        println!("level {level}: {count} times {kind:?}, at most {:.2} m of air", worst.0);
        assert!(count >= least, "{count} groups");
        assert!(
            worst.0 < 0.01,
            "{:.2} m of air below a mushroom at {}",
            worst.0,
            worst.1
        );
    }
}

/// No light falls through below a trunk, neither on a slope nor far away.
#[test]
fn trees_stand_in_the_ground_all_around() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    for level in 0..3 {
        let (mut worst, mut count) = ((f32::MIN, Vec3::ZERO), 0);
        for (index, cell) in forest.cells.iter().enumerate() {
            parts.clear(Vec3::ZERO);
            forest.draw(index, 0, level, &mut parts);
            let pieces = pieces(parts.get(Layer::Wood));
            for tree in cell
                .trees
                .iter()
                .filter(|tree| forest.land.outside(flat(tree.foot)) < 0.0)
            {
                let high = |piece: &&Vec<Vec3>| piece.iter().any(|corner| corner.y > tree.foot.y + 0.5 * tree.height);
                let near = |piece: &&Vec<Vec3>| {
                    let mut low = piece.iter().filter(|corner| corner.y < tree.foot.y + 0.5);
                    low.any(|corner| flat(*corner).distance(flat(tree.foot)) < 2.0 * tree.radius + 0.2)
                };
                let Some(trunk) = pieces.iter().filter(high).find(near) else {
                    panic!("no trunk is drawn at {} at level {level}", tree.foot);
                };
                count += 1;
                let lowest = trunk.iter().map(|corner| corner.y).fold(f32::MAX, f32::min);
                for corner in trunk.iter().filter(|corner| corner.y < lowest + 0.02) {
                    let air = air(&forest, *corner);
                    if air > worst.0 {
                        worst = (air, *corner);
                    }
                }
            }
        }
        println!(
            "level {level}: {count} trees, the nearest to the light is {:.2} m deep",
            -worst.0
        );
        assert!(count > 1000, "{count} trees");
        assert!(
            worst.0 < 0.0,
            "{:.2} m of air below a trunk at {}, level {level}",
            worst.0,
            worst.1
        );
    }
}

/// The bark of a stump goes down into the ground on every side, also where the ground falls away.
#[test]
fn stumps_stand_in_the_ground_all_around() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut worst = Worst::default();
    let count = look_at(&forest, &[Kind::Stump], Layer::Wood, 0, |thing, mesh| {
        let own = pieces(mesh).into_iter().filter(|piece| {
            piece
                .iter()
                .all(|corner| flat(*corner).distance(flat(thing.at)) < 1.51 * thing.size)
        });
        let mut corners: Vec<Vec3> = own.flatten().collect();
        assert!(!corners.is_empty(), "nothing is drawn of {thing:?}");
        let lowest = corners.iter().map(|corner| corner.y).fold(f32::MAX, f32::min);
        corners.retain(|corner| corner.y < lowest + 0.01);
        assert!(corners.len() > 8, "a ring in the ground");
        corners
            .iter()
            .for_each(|corner| worst.see(air(&forest, *corner), thing));
    });
    println!("{count} stumps, at most {:.2} m of air", worst.0);
    assert!(count > 100, "{count} stumps");
    assert!(
        worst.0 < 0.0 + f32::EPSILON,
        "{:.2} m of air below a stump at {}",
        worst.0,
        worst.1
    );
}
