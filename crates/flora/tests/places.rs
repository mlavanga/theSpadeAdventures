//! Two places show what their names announce: water lilies float on a pond, and a ring of mushrooms glows.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3, vec2};
use ts_flora::{Cover, Forest, Geometry, Layer, Parts, STEPS, Thing};
use ts_worldgen::{Kind, Piece, WorldData};

/// The step that draws the things of a cell.
const THINGS: usize = STEPS - 29;
/// From these numbers on a corner of a leaf lies still, has a colour of its own, and glows: see `surface.wesl` of ts_materials.
const LIES: u8 = 16;
const DYED: u8 = 32;
const GLOWS: u8 = 48;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

fn of_kind(forest: &Forest, kind: Kind) -> Vec<(usize, Thing)> {
    let cells = forest.cells.iter().enumerate();
    let things = cells.flat_map(|(cell, all)| all.things.iter().map(move |thing| (cell, *thing)));
    things.filter(|(_, thing)| thing.kind == kind).collect()
}

/// Whatever hangs together in a mesh, by the numbers of its corners.
fn pieces(mesh: &Geometry) -> Vec<Vec<usize>> {
    let mut leads: Vec<usize> = (0..mesh.positions.len()).collect();
    for corners in mesh.indices.chunks(3) {
        // Corners of one leaf follow each other, so the lowest number leads.
        let lead = corners
            .iter()
            .map(|corner| leads[*corner as usize])
            .fold(usize::MAX, usize::min);
        for corner in corners {
            let old = leads[*corner as usize];
            leads
                .iter_mut()
                .filter(|lead| **lead == old)
                .for_each(|own| *own = lead);
        }
    }
    let mut all: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (corner, lead) in leads.into_iter().enumerate() {
        all.entry(lead).or_default().push(corner);
    }
    all.into_values().collect()
}

/// They lie on the water and not on its bottom, not beside it, and so little above it that nobody sees a gap.
#[test]
fn water_lilies_float_on_the_pond_that_is_named_after_them() {
    let forest = Forest::grow(WorldData::of_the_game());
    let land = &forest.land;
    let groups = of_kind(&forest, Kind::WaterLily);
    assert!(groups.len() >= 8, "{} groups", groups.len());
    let place = land
        .data
        .places
        .iter()
        .find(|place| place.name == "luogo-ninfee")
        .unwrap();
    let mut parts = Parts::default();
    for level in 0..3 {
        let (mut white, mut pink, mut leaves) = (0, 0, 0);
        for (cell, group) in &groups {
            let from_middle = flat(group.at).distance(vec2(place.at.0, place.at.1));
            assert!(from_middle < place.radius, "a group {from_middle} m from the middle");
            parts.clear(Vec3::ZERO);
            forest.draw(*cell, THINGS, level, &mut parts);
            let mesh = parts.get(Layer::Foliage);
            let place = |corner: usize| Vec3::from(mesh.positions[corner]);
            let number = |corner: usize| mesh.colors[corner][3];
            // The corners of another group are farther away than its leaves reach.
            let near = |piece: &Vec<usize>| flat(place(piece[0])).distance(flat(group.at)) < group.size + 0.45;
            let nearest = |piece: &Vec<usize>| {
                let to = |thing: &Thing| flat(place(piece[0])).distance_squared(flat(thing.at));
                groups.iter().all(|(_, other)| to(group) <= to(other))
            };
            let own: Vec<_> = pieces(mesh).into_iter().filter(near).filter(nearest).collect();
            let pads: Vec<_> = own
                .iter()
                .filter(|piece| (LIES..DYED).contains(&number(piece[0])))
                .collect();
            assert!((4..=10).contains(&pads.len()), "{} leaves in {group:?}", pads.len());
            leaves += pads.len();
            for pad in pads {
                // The first corner is the middle, the others are the rim.
                let middle = place(pad[0]);
                let reach = pad.iter().map(|corner| flat(place(*corner)).distance(flat(middle)));
                let wide = 2.0 * reach.fold(0.0, f32::max);
                assert!((0.249..0.601).contains(&wide), "a leaf {wide} m wide");
                for corner in pad.iter().map(|corner| place(*corner)) {
                    let water = land.water(flat(corner)).expect("water below every corner");
                    let above = corner.y - water.level;
                    assert!(water.depth > 0.05, "a leaf lies on the shore at {corner}");
                    assert!((0.008..0.055).contains(&above), "a leaf {above} m above the water");
                }
            }
            let petals = own.iter().filter(|piece| (DYED..GLOWS).contains(&number(piece[0])));
            let petals: Vec<usize> = petals.flatten().copied().collect();
            if petals.is_empty() {
                continue;
            }
            let color = |channel: usize| {
                let all = petals.iter().map(|corner| f32::from(mesh.colors[*corner][channel]));
                all.sum::<f32>() / petals.len() as f32
            };
            *(if color(1) > 0.75 * color(0) {
                &mut white
            } else {
                &mut pink
            }) += 1;
            for corner in petals.iter().map(|corner| place(*corner)) {
                let above = corner.y - land.water(flat(corner)).expect("a flower over water").level;
                assert!((0.0..0.2).contains(&above), "a flower {above} m above the water");
            }
        }
        println!(
            "level {level}: {leaves} leaves in {} groups, {white} white and {pink} pink flowers",
            groups.len()
        );
        let flowers = white + pink;
        assert!(white > 0 && pink > 0, "{white} white and {pink} pink ones");
        assert!(
            3 * flowers >= groups.len() && 2 * flowers <= groups.len() + 1,
            "{flowers} flowers"
        );
        assert!(
            (5 * groups.len()..=9 * groups.len()).contains(&leaves),
            "{leaves} leaves"
        );
    }
}

/// A saved game knows where its hero stands. So whoever adds water lilies moves no trunk, no stone and no other piece.
#[test]
fn water_lilies_stop_nobody_and_move_nothing() {
    let mut data = WorldData::of_the_game();
    let with = Forest::grow(data.clone());
    let is_lily = |piece: &Piece| piece.kind == Kind::WaterLily;
    data.pieces
        .values_mut()
        .for_each(|pieces| pieces.retain(|piece| !is_lily(piece)));
    let without = Forest::grow(data);
    let solid = |forest: &Forest| -> Vec<[Vec3; 2]> {
        let capsules = forest.capsules();
        capsules
            .iter()
            .map(|capsule| [capsule.segment.a, capsule.segment.b])
            .collect()
    };
    assert_eq!(solid(&with), solid(&without));
    let standing = |forest: &Forest| -> Vec<(Kind, Vec3, u64)> {
        let things = forest.cells.iter().flat_map(|cell| &cell.things);
        let things = things.filter(|thing| thing.kind != Kind::WaterLily);
        things.map(|thing| (thing.kind, thing.at, thing.seed)).collect()
    };
    assert_eq!(standing(&with), standing(&without));
    assert!(of_kind(&with, Kind::WaterLily).iter().all(|(_, lily)| !lily.is_solid()));
}

#[test]
fn only_the_ring_of_mushrooms_glows() {
    let forest = Forest::grow(WorldData::of_the_game());
    let land = &forest.land;
    let ring = of_kind(&forest, Kind::Glowcap);
    let place = land
        .data
        .places
        .iter()
        .find(|place| place.name == "luogo-funghi")
        .unwrap();
    assert_eq!(ring.len(), 12);
    for (_, thing) in &ring {
        assert!(flat(thing.at).distance(vec2(place.at.0, place.at.1)) < 7.0, "{thing:?}");
    }
    assert!(
        of_kind(&forest, Kind::Mushroom).len() > 100,
        "the others are still there"
    );
    let mut parts = Parts::default();
    for (level, rules) in land.data.levels.iter().enumerate().take(2) {
        let mut lit = vec![0; ring.len()];
        let mut covered = 0;
        for cell in 0..forest.cells.len() {
            // Whatever else is made of leaves, wherever something glows, and in some other cells.
            let is_ring = ring.iter().any(|(own, _)| *own == cell);
            for step in (0..STEPS).filter(|step| *step == THINGS || is_ring || cell % 97 == 0) {
                parts.clear(Vec3::ZERO);
                forest.draw(cell, step, level, &mut parts);
                let glowing = |mesh: &Geometry| -> Vec<Vec3> {
                    let corners = mesh.positions.iter().zip(&mesh.colors);
                    let corners = corners.filter(|(_, color)| color[3] >= GLOWS);
                    corners.map(|(place, _)| Vec3::from(*place)).collect()
                };
                for corner in glowing(parts.get(Layer::Foliage)) {
                    let reach = |thing: &Thing| flat(thing.at).distance(flat(corner)) - 2.4 * thing.size - 0.05;
                    let own = ring.iter().position(|(_, thing)| reach(thing) < 0.0);
                    lit[own.unwrap_or_else(|| panic!("something glows at {corner}"))] += 1;
                }
                covered += glowing(parts.cover(Cover::Plants)).len();
            }
        }
        assert!(lit.iter().all(|corners| *corners > 50), "level {level}: {lit:?}");
        let shade = if rules.shade.is_some() { lit.iter().sum() } else { 0 };
        assert_eq!(covered, shade, "their shade at level {level}");
    }
}
