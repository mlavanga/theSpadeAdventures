//! Whoever has landed on a stone or on a fallen trunk gets down from there by himself, and nobody ever off a platform. Every way is gone with
//! the real body.

mod support;

use glam::{Vec3, vec3};
use support::{DROP, Plan, flat, hills, length, vines};
use ts_collision::{Capsule, Floor, Mover, Nearby, Shape, Solids};
use ts_nav::{Answer, Arrival, Walk, Ways};

/// Falls as fast as the hero.
const BODY: Shape = Shape {
    gravity: 14.0,
    ..Shape::HERO
};

fn level(_: f32, _: f32) -> f32 {
    0.0
}

fn directions(count: u32) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let (sin, cos) = (std::f32::consts::TAU * (i as f32 + 0.3) / count as f32).sin_cos();
        vec3(cos, 0.0, sin)
    })
}

/// A world for somebody who gets down by himself, as the hero does.
fn world(height: fn(f32, f32) -> f32, capsules: Vec<Capsule>, floors: Vec<Floor>) -> (Solids, Ways) {
    let solids = Solids::new(80.0, 81, height, capsules, floors);
    let ways = Ways::new(&solids, BODY).with_drop(DROP);
    (solids, ways)
}

fn on(solids: &Solids, place: Vec3) -> Vec3 {
    place.with_y(solids.ground(place.x, place.z))
}

fn above_ground(solids: &Solids, place: Vec3) -> f32 {
    place.y - solids.ground(place.x, place.z)
}

/// A stone or a stump at a place, so that its top is so high above the ground.
fn stone(at: Vec3, top: f32, radius: f32) -> Capsule {
    let middle = at + Vec3::Y * (top - radius);
    Capsule::new(middle.min(at) - Vec3::Y, middle, radius)
}

/// Comes down right on a place from a little above it, and stands there.
fn land(solids: &Solids, place: Vec3) -> Mover {
    let (mut mover, mut nearby) = (Mover::at(BODY, place + Vec3::Y * 0.05), Nearby::default());
    (0..60).for_each(|_| mover.walk(solids, &mut nearby, Vec3::ZERO));
    assert!(
        mover.ground.is_some(),
        "he does not stand at {place} but falls at {}",
        mover.feet
    );
    mover
}

/// Goes to a place as `ts_player` does it: with [`Walk`] over the corners of the way. In the air nobody steers him, and where he comes down he
/// looks for the way anew. Returns the metres over the ground, and how often he has looked.
fn go(solids: &Solids, ways: &mut Ways, mover: &mut Mover, goal: Vec3) -> (f32, u32) {
    const RUN: f32 = 6.0;
    let (mut nearby, mut walk) = (Nearby::default(), Walk::default());
    let (mut metres, mut looks) = (0.0, 0);
    'looks: loop {
        let from = mover.feet;
        let arrival = ways.find(solids, from, goal, &mut walk.route);
        assert_eq!(arrival, Arrival::There, "from {from} to {goal}: {:?}", walk.route);
        walk.begin();
        looks += 1;
        assert!(looks < 5, "falls again and again, at {from} on the way to {goal}");
        while let Some((way, left)) = walk.ahead(mover.feet)
            && left > 0.1
        {
            let before = mover.feet;
            mover.walk(solids, &mut nearby, way.normalize_or_zero() * RUN);
            metres += flat(mover.feet - before).length();
            assert!(
                walk.idle() < 0.5,
                "stuck at {} on the way from {from} to {goal}: {:?}",
                mover.feet,
                walk.route
            );
            let mut steps = 0;
            while mover.ground.is_none() {
                let before = mover.feet;
                mover.walk(solids, &mut nearby, Vec3::ZERO);
                metres += flat(mover.feet - before).length();
                steps += 1;
                assert!(steps < 200, "falls and falls, at {}", mover.feet);
            }
            if before.y - mover.feet.y > 0.4 {
                continue 'looks;
            }
        }
        return (metres, looks);
    }
}

/// Of 0.8 m and of 1.5 m, and lower and higher ones. One click is enough in every direction.
#[test]
fn a_stone_is_left_in_every_direction() {
    for top in [0.35, 0.45, 0.6, 0.8, 1.0, 1.5, 2.1] {
        for radius in [0.35, 0.7, 1.3] {
            let middle = on(&world(hills, vec![], vec![]).0, vec3(3.2, 0.0, -4.1));
            let (solids, mut ways) = world(hills, vec![stone(middle, top, radius)], vec![]);
            for aside in [Vec3::ZERO, vec3(0.12, 0.0, -0.05)] {
                let start = land(&solids, middle + aside + Vec3::Y * top);
                let height = above_ground(&solids, start.feet);
                assert!(
                    (height - top).abs() < 0.1,
                    "stands {height} m high on a stone of {top} m"
                );
                for way in directions(16) {
                    let goal = on(&solids, start.feet + way * 8.0);
                    assert!(
                        ways.is_clear(&solids, start.feet, goal),
                        "{top} m, {radius} m thick, to {way}"
                    );
                    let mut mover = start.clone();
                    let (metres, looks) = go(&solids, &mut ways, &mut mover, goal);
                    assert!(
                        metres < 8.3 && looks <= 2,
                        "{metres} m and {looks} looks for 8 m to {way}"
                    );
                    assert!(flat(mover.feet - goal).length() < 0.12, "ends at {}", mover.feet);
                    assert!(above_ground(&solids, mover.feet) < 0.1);
                }
            }
        }
    }
}

/// It lies across the way, or the way leads along it. From the ground it still is a wall.
#[test]
fn a_fallen_trunk_is_left_to_every_side_wherever_he_stands_on_it() {
    let trunk = Capsule::new(vec3(-7.0, 0.35, 0.0), vec3(7.0, 0.35, 0.0), 0.55);
    let (solids, mut ways) = world(level, vec![trunk], vec![]);
    for x in [-6.8, -3.0, 0.0, 2.6, 6.5] {
        let start = land(&solids, vec3(x, 0.9, 0.0));
        assert!((start.feet.y - 0.9).abs() < 0.02, "{}", start.feet);
        let goals = [
            // Beyond both ends, beside it, close to it on both sides, and far away from it.
            vec3(12.0, 0.0, 0.1),
            vec3(-13.0, 0.0, -0.2),
            vec3(x + 4.0, 0.0, 1.4),
            vec3(x - 4.0, 0.0, -1.4),
            vec3(x, 0.0, 1.1),
            vec3(x + 0.4, 0.0, -1.1),
            vec3(4.0, 0.0, 20.0),
            vec3(-9.0, 0.0, -15.0),
        ];
        for goal in goals {
            let mut mover = start.clone();
            let (metres, _) = go(&solids, &mut ways, &mut mover, goal);
            let straight = flat(goal - start.feet).length();
            // Down at its side he comes a few metres farther than he wants to.
            assert!(metres < 1.1 * straight + 4.0, "{metres} m from {x} to {goal}");
            assert!(flat(mover.feet - goal).length() < 0.12 && mover.feet.y < 0.05);
        }
    }
    // Whoever stands beside it goes around its end, and nobody climbs onto it.
    let mut route = vec![];
    let (from, goal) = (vec3(2.0, 0.0, 1.5), vec3(2.0, 0.0, -1.5));
    assert!(!ways.is_clear(&solids, from, goal));
    assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::There);
    assert!(length_of(from, &route) > 9.0, "{route:?}");
    assert!(route.iter().all(|corner| corner.y < 0.05), "{route:?}");
}

fn length_of(from: Vec3, route: &[Vec3]) -> f32 {
    let mut here = from;
    let pieces = route
        .iter()
        .map(|corner| flat(*corner - std::mem::replace(&mut here, *corner)).length());
    pieces.sum()
}

/// What he stands on lies between two trunks that nobody climbs: he gets down where there is room, and around them.
#[test]
fn a_stone_beside_a_trunk_is_left_where_there_is_room() {
    let pillar = |x: f32, z: f32, radius: f32| Capsule::new(vec3(x, -3.0, z), vec3(x, 30.0, z), radius);
    let stone = Capsule::new(vec3(-0.5, 0.4, 0.0), vec3(0.5, 0.4, 0.0), 0.7);
    let (solids, mut ways) = world(
        level,
        vec![stone, pillar(2.1, 0.0, 1.2), pillar(-0.4, -2.2, 1.3)],
        vec![],
    );
    let start = land(&solids, vec3(0.0, 1.1, 0.0));
    for way in directions(16) {
        let goal = way * 9.0;
        let mut mover = start.clone();
        let (metres, _) = go(&solids, &mut ways, &mut mover, goal);
        assert!(metres < 19.0, "{metres} m to {goal}");
        assert!(flat(mover.feet - goal).length() < 0.12, "ends at {}", mover.feet);
    }
}

/// Six metres high as in the forest, and lower than what he leaps down from a stone. Neither a way nor a roll leads over the rim, from no place
/// on it, not even with half a foot in the air.
#[test]
fn nobody_gets_off_a_platform() {
    for height in [6.0, 2.4, 1.5, 0.8] {
        let center = vec3(1.0, height, -2.0);
        let floor = Floor { center, radius: 3.2 };
        let (solids, mut ways) = world(level, vec![], vec![floor]);
        // The same without anybody who would get down from a stone. For both everything has to be the same here.
        let mut others = Ways::new(&solids, BODY);
        let (mut route, mut other) = (vec![], vec![]);
        for way in directions(24) {
            for reach in [0.0, 1.5, 2.9, 3.05, 3.1, 3.19] {
                let from = land(&solids, center + way * reach).feet;
                assert!((from.y - height).abs() < 0.02, "{from}");
                for toward in [way, vec3(-way.z, 0.0, way.x)] {
                    let goal = on(&solids, from + toward * 9.0);
                    let title = format!("{height} m high, from {from} to {goal}");
                    assert!(!ways.is_clear(&solids, from, goal), "{title}");
                    let arrival = ways.find(&solids, from, goal, &mut route);
                    assert_eq!(arrival, Arrival::Near, "{title}: {route:?}");
                    for corner in &route {
                        assert!(
                            corner.y == height && flat(corner - center).length() < 3.2,
                            "{title}: {route:?}"
                        );
                    }
                    assert_eq!(arrival, others.find(&solids, from, goal, &mut other), "{title}");
                    assert_eq!(route, other, "{title}");
                    // A roll looks a little ahead in every step.
                    for ahead in [0.1, 0.2, 0.3, 0.45] {
                        let next = from + toward * ahead;
                        let stays = flat(next - center).length() <= 3.2 - ts_nav::RIM;
                        assert_eq!(ways.leads_on(&solids, from, next), stays, "{title}, {ahead} m ahead");
                    }
                }
            }
        }
    }
}

/// What lies up there on a platform is no way down from it either.
#[test]
fn nobody_gets_off_a_platform_over_a_stone_that_lies_on_it() {
    for height in [6.0, 1.2] {
        let center = vec3(0.0, height, 0.0);
        let chest = Capsule::new(center + vec3(2.2, 0.2, -0.5), center + vec3(2.2, 0.2, 0.5), 0.6);
        let (solids, mut ways) = world(level, vec![chest], vec![Floor { center, radius: 3.2 }]);
        let from = land(&solids, center + vec3(2.2, 0.8, 0.0)).feet;
        assert!((from.y - height - 0.8).abs() < 0.02, "{from}");
        let mut route = vec![];
        for way in directions(16) {
            let goal = on(&solids, from + way * 9.0);
            assert!(!ways.is_clear(&solids, from, goal));
            assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::Near);
            for corner in &route {
                assert!(corner.y >= height && flat(corner - center).length() < 3.2, "{route:?}");
            }
            assert!(!ways.leads_on(&solids, from, from + way * 0.3), "a roll to {way}");
        }
    }
}

/// He leaps down from everything up to the height that was asked for, and from nothing higher: neither from a pillar nor over a cliff.
#[test]
fn nobody_leaps_down_from_a_pillar_or_over_a_cliff() {
    let mut route = vec![];
    for (top, gets_down) in [(DROP - 0.05, true), (DROP + 0.05, false), (3.2, false)] {
        let (solids, mut ways) = world(level, vec![stone(Vec3::ZERO, top, 0.7)], vec![]);
        let from = land(&solids, Vec3::Y * top).feet;
        let goal = vec3(7.0, 0.0, 2.0);
        let arrival = ways.find(&solids, from, goal, &mut route);
        assert_eq!(arrival == Arrival::There, gets_down, "from {top} m: {route:?}");
        assert_eq!(route.is_empty(), !gets_down, "from {top} m: {route:?}");
        assert_eq!(ways.leads_on(&solids, from, from + Vec3::X * 0.3), gets_down);
    }
    // Three metres down between two metres. He stands on the ground above it, and beside it on a stone.
    let cliff = |x: f32, _: f32| if x < 0.0 { 3.0 } else { 0.0 };
    let (solids, mut ways) = world(cliff, vec![stone(vec3(-3.0, 3.0, 0.0), 0.8, 0.7)], vec![]);
    for (from, is_up) in [(vec3(-1.6, 3.0, 5.0), false), (vec3(-3.0, 3.8, 0.0), true)] {
        let from = land(&solids, from).feet;
        assert_eq!(above_ground(&solids, from) > 0.5, is_up, "{from}");
        let goal = vec3(8.0, 0.0, 1.0);
        assert!(!ways.is_clear(&solids, from, goal));
        assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::Near);
        assert!(route.iter().all(|corner| corner.x < 0.0), "{route:?}");
    }
    assert!(!ways.leads_on(&solids, vec3(-1.02, 3.0, 5.0), vec3(-0.7, 3.0, 5.0)));
}

/// Whoever has not been told to get down stays where he stands, as before: enemies must not begin to leap off things.
#[test]
fn whoever_does_not_get_down_by_himself_stays_on_his_stone() {
    let large = Shape {
        radius: 0.7,
        height: 2.6,
        ..Shape::HERO
    };
    for shape in [Shape::HERO, large] {
        for top in [0.8, 1.5] {
            let solids = Solids::new(80.0, 81, level, vec![stone(Vec3::ZERO, top, 1.3)], vec![]);
            let mut ways = Ways::new(&solids, shape);
            let (from, mut route) = (Vec3::Y * top, vec![]);
            for way in directions(8) {
                assert_eq!(ways.find(&solids, from, way * 6.0, &mut route), Arrival::Near);
                assert!(route.is_empty(), "{route:?}");
                assert!(!ways.is_clear(&solids, from, way * 6.0));
                assert!(!ways.leads_on(&solids, from, from + way * 0.3));
            }
        }
    }
}

/// Nobody gets there, but a test or an old saved game may put him there: inside of a tree there is nothing to get down from. The keys and a click
/// on the ground push him out, as they always did.
#[test]
fn whoever_is_inside_of_a_trunk_does_not_stand_on_top_of_it() {
    let tree = [stone(Vec3::ZERO, 1.9, 1.3), stone(Vec3::ZERO, 12.0, 1.2)];
    let (solids, mut ways) = world(level, tree.to_vec(), vec![]);
    let mut others = Ways::new(&solids, BODY);
    let (from, mut route, mut other) = (Vec3::Y * 1.9, vec![], vec![]);
    for way in directions(8) {
        let goal = way * 6.0;
        assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::Near);
        assert_eq!(others.find(&solids, from, goal, &mut other), Arrival::Near);
        assert_eq!(route, other);
        assert!(!ways.is_clear(&solids, from, goal) && !ways.leads_on(&solids, from, from + way * 0.3));
    }
}

/// A roll goes on over the edge of a stone, and on the ground as far as the ground does.
#[test]
fn a_roll_leads_off_a_stone() {
    let (solids, ways) = world(hills, vec![stone(vec3(0.0, 0.5, 0.0), 1.0, 0.7)], vec![]);
    let from = land(&solids, vec3(0.0, 1.6, 0.0)).feet;
    for way in directions(16) {
        for ahead in [0.1, 0.3, 0.45] {
            assert!(ways.leads_on(&solids, from, from + way * ahead), "{ahead} m to {way}");
            let beside = on(&solids, way * 5.0);
            assert!(ways.leads_on(&solids, beside, beside + way * ahead));
        }
    }
}

/// The far map begins on the stone too: with the leg that leads off it, and not with one from inside of it.
#[test]
fn a_journey_begins_on_a_stone_or_on_a_trunk() {
    for (top, thick) in [(0.8, 0.7), (1.5, 1.4), (2.3, 1.0)] {
        let mut plan = Plan::new(200.0, hills);
        let stand = plan.on(-60.0, 12.0) + Vec3::Y * top;
        plan.capsules.push(Capsule::new(
            stand + vec3(-2.0, -thick, -0.7),
            stand + vec3(2.0, -thick, 0.7),
            thick,
        ));
        // Right beside it, on the side to which he wants.
        let trunk = stand + vec3(1.6, 0.0, -thick - 1.6);
        plan.trunk(trunk.x, trunk.z, 1.2);
        let floors = [plan.platform(30.0, 12.0, -20.0), plan.platform(46.0, 12.0, -20.0)];
        let (ladder, vine) = (plan.ladder(floors[0], Vec3::NEG_X), plan.vine(floors[0], floors[1]));
        let up = plan.floors[floors[1]].center + Vec3::X * 2.0;
        let free = [stand, plan.links[0].from];
        plan.plant(9, 70.0, &free);
        let mut wood = plan.grow();
        let hero = land(&wood.solids, stand);
        let start = hero.feet;
        assert!((above_ground(&wood.solids, start) - top).abs() < 0.1, "{start}");
        let mut atlas = wood.atlas();
        for (to, taken) in [
            (wood.on(70.0, 60.0), vec![]),
            (wood.on(-75.0, -50.0), vec![]),
            (wood.on(-59.0, 9.5), vec![]),
            (up, vec![ladder, vine]),
        ] {
            let legs = wood.way(&mut atlas, start, to);
            assert_eq!(vines(&legs), taken, "{legs:?}");
            let (metres, straight) = (length(start, &legs), flat(to - start).length());
            assert!(metres < 1.15 * straight + 6.0, "{metres} m for {straight} m: {legs:?}");
            // Down from the stone, and on from there.
            let mut hero = hero.clone();
            go(&wood.solids, &mut wood.ways, &mut hero, legs[0].to);
            wood.go(hero.feet, &legs[1..]);
        }
        // Nobody gets from the ground onto the stone. That goal is beside it.
        let from = wood.on(20.0, 40.0);
        let Answer::Way(legs) = wood.ask(&mut atlas, from, start, &[], 64).0 else {
            panic!("no way to the stone")
        };
        let end = legs[legs.len() - 1].to;
        assert!(above_ground(&wood.solids, end) < 0.1, "{end}");
    }
}
