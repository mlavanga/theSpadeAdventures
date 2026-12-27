//! What somebody has put down on the map by hand stands where he wants it, and the forest grows around it.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::{Capsule, Mover, Nearby, Shape};
use ts_flora::{Forest, Layer, Parts, STEPS, Thing};
use ts_worldgen::{Kind, Place, Role, WorldData};

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

fn things(forest: &Forest) -> impl Iterator<Item = &Thing> {
    forest.cells.iter().flat_map(|cell| &cell.things)
}

#[test]
fn every_piece_stands_where_it_was_put() {
    let forest = Forest::grow(WorldData::of_the_game());
    let land = &forest.land;
    assert!(land.pieces.len() > 40, "{} pieces", land.pieces.len());
    for piece in &land.pieces {
        let at = Vec2::from(piece.at);
        let thing = things(&forest).find(|thing| thing.kind == piece.kind && flat(thing.at).distance(at) < 0.01);
        let thing = thing.unwrap_or_else(|| panic!("no {:?} at {at}", piece.kind));
        let (size, length) = land.data.sizes[&piece.kind].of(piece);
        assert!(
            (thing.size - size).abs() < 1e-4 && (thing.length - length).abs() < 1e-4,
            "{thing:?}"
        );
        // Where it points, seen from above.
        let (sin, cos) = piece.turn.to_radians().sin_cos();
        let ahead = flat(thing.ahead).normalize();
        assert!(
            ahead.distance(vec2(cos, sin)) < 1e-3,
            "{:?} points to {ahead}",
            piece.kind
        );
        assert!((thing.at.y - land.height(at.x, at.y)).abs() < 1.0, "{thing:?} floats");
    }
}

/// Everything random keeps away from the pieces, and no piece stands before a ladder.
#[test]
fn the_forest_grows_around_the_pieces() {
    let forest = Forest::grow(WorldData::of_the_game());
    let pieces: Vec<&Thing> = forest
        .land
        .pieces
        .iter()
        .filter_map(|piece| things(&forest).find(|thing| flat(thing.at) == Vec2::from(piece.at)))
        .collect();
    let is_piece = |thing: &Thing| pieces.iter().any(|piece| piece.at == thing.at);
    for piece in &pieces {
        let at = flat(piece.at);
        for tree in forest.cells.iter().flat_map(|cell| &cell.trees) {
            let gap = flat(tree.foot).distance(at) - tree.radius - piece.size;
            assert!(gap > 0.0, "a trunk in the {:?} at {at}", piece.kind);
        }
        for thing in things(&forest).filter(|thing| thing.is_solid() && !is_piece(thing)) {
            let gap = flat(thing.at).distance(at) - thing.footprint() - piece.footprint();
            assert!(gap > 0.0, "a {:?} in the {:?} at {at}", thing.kind, piece.kind);
        }
        // A low one may lie below a vine, but nothing stands where somebody climbs down.
        for ladder in &forest.routes.ladders {
            let gap = piece.away(flat(ladder.anchor));
            assert!(gap > 1.2, "the {:?} at {at} is {gap} m from a ladder", piece.kind);
        }
    }
}

/// The capsules of a forest that rise above the ground within a circle.
fn inside(capsules: &[Capsule], center: Vec2, radius: f32, high: f32) -> Vec<Capsule> {
    let touches = |capsule: &&Capsule| {
        let (a, b) = (capsule.segment.a, capsule.segment.b);
        (0..=20).any(|step| {
            let point = a.lerp(b, step as f32 / 20.0);
            flat(point).distance(center) < radius + capsule.radius && point.y - capsule.radius < high
        })
    };
    capsules.iter().filter(touches).copied().collect()
}

#[test]
fn an_arena_has_five_strong_pillars_and_nothing_else() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let mut nearby = Nearby::default();
    let mut arenas = 0;
    for place in forest.land.data.places.iter().filter(|place| place.role == Role::Arena) {
        arenas += 1;
        let center = place.center();
        let ground = forest.land.height(center.x, center.y);
        let pillars: Vec<&Thing> = things(&forest)
            .filter(|thing| thing.kind == Kind::Pillar && flat(thing.at).distance(center) < Place::ARENA)
            .collect();
        assert_eq!(pillars.len(), 5, "in {}", place.name);
        for capsule in inside(solids.capsules(), center, Place::ARENA, ground + 8.0) {
            let foot = flat(capsule.segment.a);
            let is_pillar = pillars.iter().any(|pillar| flat(pillar.at).distance(foot) < 0.8);
            assert!(is_pillar, "{capsule:?} stands in {}", place.name);
        }
        for pillar in &pillars {
            let at = flat(pillar.at);
            assert!((9.0..11.0).contains(&at.distance(center)), "{at}");
            let others = pillars.iter().filter(|other| other.at != pillar.at);
            let gap = others.map(|other| flat(other.at).distance(at)).fold(f32::MAX, f32::min);
            assert!(gap - 2.0 * 0.7 > 5.0, "only {gap} m to the next one");
            for i in 0..8 {
                // Whoever runs into it stops in front of its bark: a man at 6 m/s, and whatever flies as high as it is.
                let way = Vec2::from_angle(std::f32::consts::TAU * (i as f32 + 0.3) / 8.0);
                let mut hero = Mover::at(Shape::HERO, forest.land.on(at - way * 3.0) + Vec3::Y * 0.05);
                (0..90).for_each(|_| hero.walk(&solids, &mut nearby, vec3(way.x, 0.0, way.y) * 6.0));
                let left = flat(hero.feet).distance(at);
                assert!(
                    (0.9..1.6).contains(&left),
                    "stopped {left} m from the middle of the pillar at {at}"
                );
                for (height, is_free) in [(0.6, false), (3.0, false), (5.2, false), (6.4, true)] {
                    let from = vec3(at.x, pillar.at.y + height, at.y) - vec3(way.x, 0.0, way.y) * 3.0;
                    let reach = solids.probe(&mut nearby, from, vec3(way.x, 0.0, way.y) * 6.0, 0.1);
                    let expected = if is_free { 6.0 } else { 3.0 - 0.7 - 0.1 };
                    assert!(
                        (reach - expected).abs() < 0.1,
                        "{reach} m at {height} m of the pillar at {at}"
                    );
                }
            }
        }
    }
    assert_eq!(arenas, 3);
}

/// Whatever seed somebody takes one day: the lord of an arena is higher than a man, and so is the camera that looks at him.
#[test]
fn no_branch_hangs_low_over_an_arena() {
    let game = WorldData::of_the_game();
    for more in 1..7 {
        let seed = game.seed + more;
        let forest = Forest::grow(WorldData { seed, ..game.clone() });
        let capsules = forest.capsules();
        for center in forest.land.arenas() {
            let ground = forest.land.height(center.x, center.y);
            let pillars = things(&forest).filter(|thing| thing.kind == Kind::Pillar);
            let pillars: Vec<Vec2> = pillars.map(|pillar| flat(pillar.at)).collect();
            for capsule in inside(&capsules, center, Place::ARENA, ground + 8.0) {
                let is_pillar = pillars.iter().any(|at| at.distance(flat(capsule.segment.a)) < 0.8);
                assert!(is_pillar, "{capsule:?} over the arena at {center} with seed {seed}");
            }
        }
    }
}

/// Neither does anything that only decorates: vines, their leaves, the shoots of the trees around and the fronds of the ferns. Only the bushes
/// at its edge reach over it, no higher than to the breast, and the shoots of the branches above, no lower than the pillars are high.
#[test]
fn no_vine_and_no_leaf_hangs_low_over_an_arena() {
    /// The steps that draw the undergrowth and the ground, which lie at the feet, and the things, of which only the pillars are left.
    const AT_THE_FEET: std::ops::Range<usize> = STEPS - 29..STEPS - 13;
    let forest = Forest::grow(WorldData::of_the_game());
    let (land, mut parts) = (&forest.land, Parts::default());
    for center in land.arenas() {
        let ground = land.height(center.x, center.y);
        let cells = 0..forest.cells.len();
        let near = |cell: &usize| land.grid.cell_center(land.grid.cell(*cell)).distance(center) < Place::ARENA + 30.0;
        for cell in cells.filter(near) {
            for step in (0..STEPS).filter(|step| !AT_THE_FEET.contains(step)) {
                parts.clear(Vec3::ZERO);
                forest.draw(cell, step, 0, &mut parts);
                for layer in Layer::ALL {
                    for corner in parts.get(layer).positions.iter().map(|corner| Vec3::from(*corner)) {
                        let (away, high) = (flat(corner).distance(center), corner.y - ground);
                        assert!(
                            away > Place::ARENA || !(1.5..5.2).contains(&high),
                            "{layer:?} of step {step} hangs {high:.1} m above the arena at {center}, {away:.1} m from its middle"
                        );
                    }
                }
            }
        }
    }
}

/// What is seen of a pillar is what is solid, from every side and at every level of detail.
#[test]
fn a_pillar_is_drawn_as_thick_as_it_is() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let grid = forest.land.grid;
    for pillar in things(&forest).filter(|thing| thing.kind == Kind::Pillar) {
        let at = flat(pillar.at);
        let cell = grid.index(grid.cell_at(at)).expect("a cell");
        for level in 0..3 {
            parts.clear(Vec3::ZERO);
            (0..STEPS).for_each(|step| forest.draw(cell, step, level, &mut parts));
            let wood = parts
                .get(Layer::Wood)
                .positions
                .iter()
                .map(|position| Vec3::from(*position));
            let bark: Vec<Vec3> = wood.filter(|point| flat(*point).distance(at) < 1.3).collect();
            let highest = bark.iter().map(|point| point.y - pillar.at.y).fold(f32::MIN, f32::max);
            assert!((5.3..6.8).contains(&highest), "{highest} m high at level {level}");
            for height in [1.5, 3.0, 4.2] {
                let around = bark.iter().filter(|point| (point.y - pillar.at.y - height).abs() < 1.2);
                let away: Vec<f32> = around.map(|point| flat(*point).distance(at)).collect();
                assert!(away.len() >= 5, "no bark at {height} m, level {level}");
                let widest = away.iter().copied().fold(0.0, f32::max);
                assert!(
                    (0.6..0.95).contains(&widest),
                    "{widest} m thick at {height} m, level {level}"
                );
            }
        }
    }
}

/// Who changes the data for a try gets a forest and no panic: a piece in the trunk of a platform or outside of the map is left out.
#[test]
fn a_piece_that_has_no_room_is_left_out() {
    let mut data = WorldData::small();
    let name = data.places[1].name.clone();
    let middle = data.places[1].center();
    let piece = |kind: Kind, at: (f32, f32)| ts_worldgen::Piece {
        kind,
        at,
        turn: 40.0,
        size: 0.5,
    };
    data.pieces.insert(
        name,
        vec![
            piece(Kind::Rock, (0.0, 0.0)),
            piece(Kind::Snag, (9.0, 8.0)),
            piece(Kind::Pillar, (4000.0, 0.0)),
            piece(Kind::Log, (-9.0, -12.0)),
        ],
    );
    let forest = Forest::grow(data);
    assert!(!things(&forest).any(|thing| flat(thing.at).distance(middle) < 0.5));
    assert!(!things(&forest).any(|thing| thing.kind == Kind::Pillar));
    let snag = vec2(9.0, 8.0) + middle;
    assert!(
        forest
            .cells
            .iter()
            .flat_map(|cell| &cell.trees)
            .any(|tree| flat(tree.foot).distance(snag) < 0.01)
    );
    assert!(
        things(&forest)
            .any(|thing| thing.kind == Kind::Log && flat(thing.at).distance(middle + vec2(-9.0, -12.0)) < 0.01)
    );
}

/// Ribs are thin and stand close together. Whoever runs into a chest or a skull stops at the bone, and gets away again from everywhere.
#[test]
fn nobody_gets_caught_among_the_bones() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let mut nearby = Nearby::default();
    let is_bone = |thing: &&Thing| matches!(thing.kind, Kind::Ribs | Kind::Skull);
    let bones: Vec<&Thing> = things(&forest).filter(is_bone).collect();
    assert_eq!(bones.len(), 5);
    let (mut wrong, mut runs) = (Vec::new(), 0);
    for bone in &bones {
        let (at, kind) = (flat(bone.at), bone.kind);
        for i in 0..24 {
            let way = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 24.0);
            let ahead = vec3(way.x, 0.0, way.y) * 6.0;
            let start = at - way * 5.0;
            // Nobody begins inside of the next chest.
            if bones
                .iter()
                .any(|other| flat(other.at).distance(start) < other.footprint())
            {
                continue;
            }
            runs += 1;
            let mut hero = Mover::at(Shape::HERO, forest.land.on(start) + Vec3::Y * 0.05);
            (0..70).for_each(|_| hero.walk(&solids, &mut nearby, ahead));
            let near = flat(hero.feet);
            let past = (near - at).dot(way);
            // Along the spine there is a way between the ribs.
            let along = way.dot(flat(bone.ahead).normalize()).abs();
            if along < 0.5 && past > 0.5 * bone.size {
                wrong.push(format!("through the {kind:?} at {at} toward {way}, {past} m past it"));
            }
            (0..30).for_each(|_| hero.walk(&solids, &mut nearby, -ahead));
            let gone = (near - flat(hero.feet)).dot(way);
            if gone < 2.0 {
                wrong.push(format!(
                    "caught in the {kind:?} at {at} toward {way}: {gone} m in half a second"
                ));
            }
        }
    }
    assert!(runs > 100, "{runs} runs");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A leap or a vine may end on top of a chest. From there he falls between the ribs or stands on something, and gets away with the keys alone.
#[test]
fn nobody_who_falls_into_a_chest_stays_there() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let mut nearby = Nearby::default();
    let mut wrong = Vec::new();
    let mut tried = 0;
    for bone in things(&forest).filter(|thing| matches!(thing.kind, Kind::Ribs | Kind::Skull)) {
        let ahead = flat(bone.ahead).normalize();
        for (along, across) in (-7..=7).flat_map(|along| (-6..=6).map(move |across| (along, across))) {
            let place = ahead * (along as f32 / 12.0 * bone.length.max(bone.size * 2.0))
                + ahead.perp() * (across as f32 / 10.0 * bone.size);
            let from = forest.land.on(flat(bone.at) + place) + Vec3::Y * (bone.size + 0.8);
            let mut hero = Mover::at(
                Shape {
                    gravity: 14.0,
                    ..Shape::HERO
                },
                from,
            );
            (0..90).for_each(|_| hero.walk(&solids, &mut nearby, Vec3::ZERO));
            tried += 1;
            let far = (0..16).map(|i| {
                let way = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 16.0) * 6.0;
                let mut other = hero.clone();
                (0..90).for_each(|_| other.walk(&solids, &mut nearby, vec3(way.x, 0.0, way.y)));
                flat(other.feet - hero.feet).length()
            });
            let far = far.fold(0.0, f32::max);
            if far < 2.0 {
                let up = hero.feet.y - forest.land.on(flat(hero.feet)).y;
                wrong.push(format!(
                    "{:?} of {:.2} m: {along} along, {across} across, {up:.2} m up, {far:.2} m",
                    bone.kind, bone.size
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried}:\n{}", wrong.len(), wrong.join("\n"));
}
