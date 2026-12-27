//! The wrecks of the machines look like machines from nearby and not like crates.

use glam::{Vec2, Vec3, vec2};
use ts_flora::{Forest, Geometry, Layer, Parts, STEPS, Thing};
use ts_worldgen::{Kind, WorldData};

/// The step that draws the things of a cell.
const THINGS: usize = STEPS - 29;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Calls `check` for every wreck with the triangles of metal around it.
fn look_at(forest: &Forest, level: usize, mut check: impl FnMut(&Thing, &Geometry, &[[usize; 3]])) -> usize {
    let (mut parts, mut count) = (Parts::default(), 0);
    for (index, cell) in forest.cells.iter().enumerate() {
        for wreck in cell.things.iter().filter(|thing| thing.kind == Kind::Engine) {
            parts.clear(Vec3::ZERO);
            forest.draw(index, THINGS, level, &mut parts);
            let mesh = parts.get(Layer::Metal);
            let is_near = |corner: &usize| flat(Vec3::from(mesh.positions[*corner])).distance(flat(wreck.at)) < 7.0;
            let faces = mesh.indices.chunks(3);
            let faces = faces.map(|face| [face[0], face[1], face[2]].map(|corner| corner as usize));
            let faces: Vec<_> = faces.filter(|face| face.iter().all(is_near)).collect();
            check(wreck, mesh, &faces);
            count += 1;
        }
    }
    count
}

/// Whether the way from one point to another one passes through a triangle.
fn is_hit([a, b, c]: [Vec3; 3], from: Vec3, to: Vec3) -> bool {
    let (way, normal) = (to - from, (b - a).cross(c - a));
    let share = (a - from).dot(normal) / way.dot(normal);
    let at = from + way * share;
    let is_inside = |from: Vec3, to: Vec3| normal.cross(to - from).dot(at - from) >= 0.0;
    (0.0..1.0).contains(&share) && is_inside(a, b) && is_inside(b, c) && is_inside(c, a)
}

/// It was a dark block with a roof. From afar it still is, because nobody sees the difference there.
#[test]
fn one_looks_through_the_cabin() {
    let forest = Forest::grow(WorldData::of_the_game());
    for level in 0..3 {
        let count = look_at(&forest, level, |wreck, mesh, faces| {
            let place = |ahead: f32, aside: f32| {
                wreck.at + wreck.ahead * (ahead - 0.24 * wreck.length) + wreck.up * 2.93 + wreck.aside() * aside
            };
            let corners = |face: &[usize; 3]| face.map(|corner| Vec3::from(mesh.positions[corner]));
            // From the left to the right, between the seat and the panel.
            let is_open = !faces
                .iter()
                .any(|face| is_hit(corners(face), place(0.1, -1.0), place(0.1, 1.0)));
            assert_eq!(is_open, level < 2, "level {level} of {wreck:?}");
        });
        assert!(count > 10, "{count} wrecks");
    }
}

/// Each of them still has some, and none looks new.
#[test]
fn something_of_the_paint_is_left() {
    let forest = Forest::grow(WorldData::of_the_game());
    let (mut yellow, mut red) = (0, 0);
    look_at(&forest, 0, |wreck, mesh, faces| {
        let mut corners: Vec<usize> = faces.iter().flatten().copied().collect();
        corners.sort_unstable();
        corners.dedup();
        // Rust has a third as much blue as red, paint much less.
        let colors = corners.iter().map(|corner| mesh.colors[*corner].map(f32::from));
        let paint: Vec<_> = colors
            .filter(|[red, _, blue, _]| *red > 90.0 && *red > 3.6 * blue)
            .collect();
        assert!(paint.len() > 60, "{} corners with paint on {wreck:?}", paint.len());
        assert!(3 * paint.len() < 2 * corners.len(), "{wreck:?} looks new");
        let green = paint.iter().map(|[red, green, ..]| green / red).sum::<f32>() / paint.len() as f32;
        *(if green > 0.45 { &mut yellow } else { &mut red }) += 1;
    });
    println!("{yellow} yellow and {red} red wrecks");
    assert!(yellow > 5 && red > 3, "{yellow} yellow and {red} red ones");
}

/// The nearest level is the only one with single links, bolts and grilles. It may not cost more than a small tree.
#[test]
fn what_nobody_sees_from_afar_is_only_drawn_nearby() {
    let forest = Forest::grow(WorldData::of_the_game());
    // Beside most of them lies nothing else that is made of metal.
    let count = [0, 1, 2].map(|level| {
        let mut counts = Vec::new();
        look_at(&forest, level, |_, _, faces| counts.push(faces.len()));
        counts.sort_unstable();
        counts[counts.len() / 2]
    });
    println!("triangles of a wreck: {count:?}");
    assert!(count[0] < 2_600 && count[1] < 400 && count[2] < 300, "{count:?}");
}
