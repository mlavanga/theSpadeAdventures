//! Ways across a whole forest, each of them gone with the real body.

mod support;

use glam::{Vec3, vec3};
use support::{Plan, RATES, Wood, flat, hills, large, length, vines};
use ts_core::Rng;
use ts_nav::{Answer, Atlas, Circle, Leg, Rates};

fn level(_: f32, _: f32) -> f32 {
    0.0
}

/// Metres that a leg comes close to a place at least, on a straight line.
fn nearest(from: Vec3, legs: &[Leg], place: Vec3) -> f32 {
    let mut here = from;
    let gaps = legs.iter().map(|leg| {
        let (a, b) = (flat(here), flat(leg.to));
        here = leg.to;
        let share = ((flat(place) - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0);
        a.lerp(b, share).distance(flat(place))
    });
    gaps.fold(f32::MAX, f32::min)
}

#[test]
fn a_way_leads_out_of_a_horseshoe_of_700_metres() {
    let mut large = large(700.0);
    let mut atlas = large.wood.atlas();
    let legs = large.wood.way(&mut atlas, large.inside, large.behind);
    assert_eq!(vines(&legs), [], "nothing but walls here");
    // Around both ends of one of the long walls. No way can be shorter than the straight lines between the middles of these ends.
    let [open, closed] = [vec3(150.0, 0.0, 50.0), vec3(-150.0, 0.0, 50.0)];
    let least = flat(open - large.inside).length() + open.distance(closed) + flat(closed - large.behind).length();
    let metres = length(large.inside, &legs);
    assert!((least..1.05 * least).contains(&metres), "{metres} m instead of {least}");
    let gone = large.wood.go(large.inside, &legs);
    assert!(gone < 1.03 * metres, "he ran {gone} m on a way of {metres}");
    // Every corner can be seen from the one before, and none is farther away than a search over half metres reaches.
    for pair in legs.windows(2) {
        assert!(pair[0].to.distance(pair[1].to) < 37.0, "{pair:?}");
    }
}

#[test]
fn a_goal_four_vines_away_names_them_in_their_order() {
    let mut plan = Plan::new(200.0, hills);
    let floors: Vec<usize> = (0..6)
        .map(|i| plan.platform(-30.0 + 16.0 * i as f32, 12.0 + 0.2 * (i % 2) as f32, 0.0))
        .collect();
    let dead_ends = [plan.platform(2.0, 12.0, 16.0), plan.platform(18.0, 12.0, -16.0)];
    // Not in the order in which they are used.
    let third = plan.vine(floors[2], floors[3]);
    let first = plan.vine(floors[1], floors[0]);
    plan.vine(floors[2], dead_ends[0]);
    plan.vine(dead_ends[1], floors[3]);
    let fourth = plan.vine(floors[4], floors[3]);
    let second = plan.vine(floors[1], floors[2]);
    plan.vine(floors[4], floors[5]);
    let ladder = plan.ladder(floors[0], Vec3::NEG_X);
    let foot = plan.links.last().expect("the ladder leads down as well").to;
    plan.plant(3, 60.0, &[foot]);
    let centers: Vec<Vec3> = plan.floors.iter().map(|floor| floor.center).collect();
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let up_there = centers[floors[0]] + Vec3::Z * 2.0;
    let goal = centers[floors[4]] + Vec3::X * 2.0;
    let legs = wood.way(&mut atlas, up_there, goal);
    assert_eq!(vines(&legs), [first, second, third, fourth], "{legs:?}");
    wood.go(up_there, &legs);
    // And back.
    let legs = wood.way(&mut atlas, goal, up_there);
    assert_eq!(vines(&legs), [fourth, third, second, first], "{legs:?}");
    wood.go(goal, &legs);
    // From the ground the ladder comes first. The only one is at the other end.
    let below = wood.on(60.0, 30.0);
    let legs = wood.way(&mut atlas, below, goal);
    assert_eq!(vines(&legs), [ladder, first, second, third, fourth], "{legs:?}");
    wood.go(below, &legs);
    let legs = wood.way(&mut atlas, goal, below);
    assert_eq!(vines(&legs), [fourth, third, second, first, ladder], "{legs:?}");
    wood.go(goal, &legs);
}

#[test]
fn the_way_is_the_same_for_every_number_of_squares_per_step() {
    let large = large(700.0);
    let wood = &large.wood;
    let questions = [
        (large.inside, large.behind),
        (large.inside, large.platforms[4]),
        (large.platforms[1], large.platforms[8]),
        (wood.on(-320.0, 300.0), wood.on(310.0, -290.0)),
    ];
    // The first one would lead through this circle.
    let avoid = [Circle {
        middle: wood.on(0.0, -20.0),
        radius: 23.0,
    }];
    let through = wood.way(&mut wood.atlas(), large.inside, large.behind);
    assert!(nearest(large.inside, &through, avoid[0].middle) < 15.0, "{through:?}");
    let whole: Vec<Answer> = questions
        .iter()
        .map(|(from, to)| wood.ask(&mut wood.atlas(), *from, *to, &avoid, u32::MAX).0)
        .collect();
    for squares in [1, 2, 3, 7, 40, 1000] {
        // One that knows nothing, one that already knows a lot, and one that goes on looking meanwhile.
        let mut steps = 0;
        for (known, meanwhile) in [(0, 0), (3000, 0), (100, 2)] {
            let mut atlas = wood.atlas();
            atlas.prepare(&wood.ways, &wood.solids, large.platforms[0], known);
            for ((from, to), answer) in questions.iter().zip(&whole) {
                atlas.ask(*from, *to, &avoid);
                let found = loop {
                    steps += 1;
                    atlas.prepare(&wood.ways, &wood.solids, *to, meanwhile);
                    if let Some(answer) = atlas.go_on(&wood.ways, &wood.solids, squares) {
                        break answer;
                    }
                };
                assert_eq!(&found, answer, "{squares} squares per step, {known} known before");
            }
        }
        assert!(squares > 40 || steps > 100, "{steps} steps of {squares} squares");
    }
}

#[test]
fn everything_is_known_after_a_while_and_the_start_comes_first() {
    let large = large(700.0);
    let mut atlas = large.wood.atlas();
    let (ways, solids) = (&large.wood.ways, &large.wood.solids);
    assert!(!atlas.prepare(ways, solids, large.inside, 500));
    // The surroundings are known: a short way needs no further look.
    let (from, to) = (large.inside, large.wood.on(-90.0, 20.0));
    let steps = large.wood.ask(&mut atlas, from, to, &[], 1).1;
    assert!(steps < 12, "{steps} steps");
    let mut calls = 0;
    while !atlas.prepare(ways, solids, large.inside, 50) {
        calls += 1;
        assert!(calls < 200);
    }
    // 88 x 88 squares.
    assert_eq!(calls, (88 * 88 - 500) / 50);
    let legs = large.wood.way(&mut atlas, large.inside, large.behind);
    assert_eq!(
        legs,
        large.wood.way(&mut large.wood.atlas(), large.inside, large.behind)
    );
}

/// All over a forest of 700 m with hills, thousands of trunks and roots.
#[test]
fn ways_across_a_forest_are_short_and_can_be_run() {
    let mut large = large(700.0);
    let mut atlas = large.wood.atlas();
    let mut rng = Rng::new(11, "ways");
    let (mut gone, mut straight) = (0.0, 0.0);
    for _ in 0..12 {
        let mut place = || large.wood.on(rng.range(-330.0, 330.0), rng.range(80.0, 330.0));
        let (from, to) = (place(), place());
        if flat(from - to).length() < 60.0 {
            continue;
        }
        // Whoever stands in a trunk does not stand there.
        let mut route = Vec::new();
        large.wood.ways.find(&large.wood.solids, from, from, &mut route);
        let from = route[0];
        let legs = large.wood.way(&mut atlas, from, to);
        gone += large.wood.go(from, &legs);
        straight += flat(from - to).length();
        let end = legs[legs.len() - 1].to;
        assert!(flat(end - to).length() < 4.0, "ends at {end} and not at {to}");
    }
    assert!(straight > 2000.0, "{straight}");
    assert!(gone < 1.06 * straight, "{gone} m for {straight} m as the crow flies");
}

#[test]
fn who_is_up_stays_up_and_nobody_climbs_for_a_short_way() {
    let mut large = large(700.0);
    let mut atlas = large.wood.atlas();
    let on = |i: usize| large.platforms[i];
    let row = large.row.clone();
    let (three, four, five) = (on(3), on(4), on(5));
    let below = [
        large.wood.on(three.x, three.z + 9.0),
        large.wood.on(five.x, five.z + 9.0),
    ];
    let legs = large.wood.way(&mut atlas, three, five);
    assert_eq!(vines(&legs), row[4..=5], "over {four}");
    large.wood.go(three, &legs);
    let legs = large.wood.way(&mut atlas, below[0], below[1]);
    assert_eq!(vines(&legs), []);
    large.wood.go(below[0], &legs);
    // Along the whole row the ladders at both ends are worth it: running is faster than swinging.
    let mut plan = Plan::new(300.0, level);
    let floors: Vec<usize> = (0..9)
        .map(|i| plan.platform(-64.0 + 16.0 * i as f32, 12.0, 0.0))
        .collect();
    let chain: Vec<usize> = floors.windows(2).map(|pair| plan.vine(pair[0], pair[1])).collect();
    let ladders = [floors[0], floors[8]].map(|floor| plan.ladder(floor, Vec3::Z));
    let [from, to] = [floors[0], floors[8]].map(|floor| plan.floors[floor].center - Vec3::Z * 2.0);
    let mut wood = plan.grow();
    let mut by_rates = |vines_count: f32| {
        let rates = Rates {
            vines: vines_count,
            ..RATES
        };
        let mut atlas = Atlas::new(&wood.ways, &wood.solids, wood.links.clone(), rates);
        let legs = wood.way(&mut atlas, from, to);
        wood.go(from, &legs);
        vines(&legs)
    };
    // 47 s over the vines, 29 s over the ground.
    assert_eq!(by_rates(1.0), ladders);
    // 19 s and 25 s, if the time up there counts so little.
    assert_eq!(by_rates(0.3), chain);
}

/// Side by side: water in the way costs half as much again, and more than that nobody goes around it. It never closes a way.
#[test]
fn water_costs_half_as_much_again_and_closes_nothing() {
    // 60 m of water across the way, with dry land beyond its end.
    let pond = |end: f32| move |x: f32, z: f32| (x.abs() < 30.0 && z < end && z > -90.0).then_some(0.6);
    let mut plan = Plan::new(200.0, level);
    plan.trunk(60.0, 60.0, 0.4);
    let mut wood = plan.grow_with_water(pond(12.0));
    let (from, to) = (wood.on(-50.0, 0.0), wood.on(50.0, 0.0));
    let is_dry =
        |legs: &[Leg]| nearest(from, legs, vec3(0.0, 0.0, 11.0)) > 0.5 && nearest(from, legs, Vec3::ZERO) > 11.0;
    let legs = wood.way(&mut wood.atlas(), from, to);
    assert!(is_dry(&legs), "a detour of 5 m is shorter than 30 m more: {legs:?}");
    // Along its shore: 23.3 + 60 + 23.3.
    assert!(length(from, &legs) < 107.0, "{} m", length(from, &legs));
    wood.go(from, &legs);
    // With shallow water it is not worth a single step.
    let shallow = |x: f32, z: f32| pond(12.0)(x, z).map(|_| 0.3);
    let wood = Plan::new(200.0, level).grow_with_water(shallow);
    assert!(length(from, &wood.way(&mut wood.atlas(), from, to)) < 100.5);
    // Around this one it is 159 m, which is more than the 30 m that the water costs.
    let mut wood = Plan::new(200.0, level).grow_with_water(pond(45.0));
    let legs = wood.way(&mut wood.atlas(), from, to);
    assert!(length(from, &legs) < 100.5, "{legs:?}");
    wood.go(from, &legs);
    // An island.
    let island = |x: f32, z: f32| (x * x + z * z > 100.0 && x * x + z * z < 3600.0).then_some(0.9);
    let mut wood = Plan::new(200.0, level).grow_with_water(island);
    let (from, to) = (wood.on(-80.0, 20.0), wood.on(2.0, 1.0));
    let legs = wood.way(&mut wood.atlas(), from, to);
    wood.go(from, &legs);
}

#[test]
fn a_leg_that_does_not_lead_on_is_gone_around() {
    let mut plan = Plan::new(200.0, level);
    // A gap in a wall, and another one farther away.
    plan.wall(vec3(0.0, 0.0, -90.0), vec3(0.0, 0.0, -6.0));
    plan.wall(vec3(0.0, 0.0, 6.0), vec3(0.0, 0.0, 40.0));
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let (from, to) = (wood.on(-30.0, 0.0), wood.on(30.0, 0.0));
    let straight = wood.way(&mut atlas, from, to);
    assert!(length(from, &straight) < 60.5, "{straight:?}");
    // Something that the map knows nothing of stands in the gap, and he is stuck before it. The gap is wide enough to pass beside it.
    let stuck = wood.on(-1.5, 0.0);
    let leg = Leg {
        to: wood.on(5.0, 0.0),
        by: None,
    };
    atlas.close(stuck, leg);
    let legs = wood.way(&mut atlas, stuck, to);
    let aside = nearest(stuck, &legs, wood.on(0.3, 0.0));
    assert!(aside > 0.9, "{aside} m beside it: {legs:?}");
    assert!(length(stuck, &legs) < 36.0, "{legs:?}");
    wood.go(stuck, &legs);
    // The rest of the gap is closed as well.
    for z in [-3.0, -1.5, 1.5, 3.0] {
        atlas.close(
            wood.on(-1.5, z),
            Leg {
                to: wood.on(5.0, z),
                by: None,
            },
        );
    }
    let legs = wood.way(&mut atlas, stuck, to);
    assert!(
        nearest(stuck, &legs, wood.on(0.0, 44.0)) < 4.0,
        "around the end of the wall: {legs:?}"
    );
    wood.go(stuck, &legs);
    // For another goal everything counts as open again.
    let legs = wood.way(&mut atlas, from, to + Vec3::Z * 5.0);
    assert!(length(from, &legs) < 62.0, "{legs:?}");
}

#[test]
fn a_vine_that_does_not_lead_on_is_left_out_in_this_direction() {
    let mut plan = Plan::new(200.0, level);
    let floors: Vec<usize> = [(0.0, 0.0), (16.0, 0.0), (8.0, 14.0)]
        .into_iter()
        .map(|(x, z)| plan.platform(x, 12.0, z))
        .collect();
    let straight = plan.vine(floors[0], floors[1]);
    let around = [plan.vine(floors[0], floors[2]), plan.vine(floors[2], floors[1])];
    let [from, _, to] = [0, 2, 1].map(|floor| plan.floors[floors[floor]].center - Vec3::Z * 2.0);
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let legs = wood.way(&mut atlas, from, to);
    assert_eq!(vines(&legs), [straight]);
    atlas.close(from, legs[0]);
    let legs = wood.way(&mut atlas, from, to);
    assert_eq!(vines(&legs), around);
    wood.go(from, &legs);
    // The way back is another goal, and there the vine is as good as ever.
    assert_eq!(vines(&wood.way(&mut atlas, to, from)), [straight]);
}

/// Somebody stood in the way, or the vine still swayed. Whoever sets out once more tries it again.
#[test]
fn a_new_journey_to_the_same_goal_begins_with_everything_open() {
    let mut plan = Plan::new(200.0, level);
    // The wall is 2.4 m thick on every side, and so is the gap wide.
    plan.wall(vec3(0.0, 0.0, -90.0), vec3(0.0, 0.0, -3.7));
    plan.wall(vec3(0.0, 0.0, 3.7), vec3(0.0, 0.0, 40.0));
    let floors = [-60.0, -44.0].map(|z| plan.platform(-40.0, 12.0, z));
    let vine = plan.vine(floors[0], floors[1]);
    let wood = plan.grow();
    let mut atlas = wood.atlas();
    // Through the gap, and over the vine: both are closed, and stay so as long as he is on this journey.
    let (before, behind) = (wood.on(-30.0, 0.0), wood.on(30.0, 0.0));
    let (here, there) = ([-60.0, -44.0]).map(|z| vec3(-40.0, 12.0, z) + Vec3::X * 2.0).into();
    let straight = wood.way(&mut atlas, before, behind);
    assert!(length(before, &straight) < 60.5, "{straight:?}");
    let (at, to) = (wood.on(-1.5, 0.0), wood.on(5.0, 0.0));
    atlas.close(at, Leg { to, by: None });
    assert!(length(at, &wood.way(&mut atlas, at, behind)) > 60.0);
    assert_ne!(wood.way(&mut atlas, before, behind), straight);
    atlas.forget();
    assert_eq!(wood.way(&mut atlas, before, behind), straight);
    let over = wood.way(&mut atlas, here, there);
    assert_eq!(vines(&over), [vine]);
    atlas.close(here, over[0]);
    assert!(matches!(wood.ask(&mut atlas, here, there, &[], 64).0, Answer::Near(_)));
    atlas.forget();
    assert_eq!(wood.way(&mut atlas, here, there), over);
    // Whoever stops in the middle of a question gets no answer to it later.
    atlas.ask(before, behind, &[]);
    atlas.forget();
    assert!(!atlas.is_looking() && atlas.go_on(&wood.ways, &wood.solids, 64).is_none());
}

#[test]
fn a_circle_is_passed_at_its_edge_except_by_who_begins_or_ends_there() {
    let mut plan = Plan::new(300.0, hills);
    plan.plant(5, 90.0, &[]);
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let (from, to) = (wood.on(-80.0, 3.0), wood.on(80.0, -4.0));
    let lord = Circle {
        middle: wood.on(0.0, 6.0),
        radius: 23.0,
    };
    let there = wood.ask(&mut atlas, from, to, &[], 64).0;
    let Answer::Way(legs) = there else { panic!("{there:?}") };
    assert!(nearest(from, &legs, lord.middle) < 15.0, "right through");
    let around = wood.ask(&mut atlas, from, to, &[lord], 64).0;
    let Answer::Way(legs) = around else {
        panic!("{around:?}")
    };
    let gap = nearest(from, &legs, lord.middle);
    assert!((22.9..25.0).contains(&gap), "{gap} m from its middle");
    assert!(length(from, &legs) < 180.0);
    wood.go(from, &legs);
    // Whoever is in the circle comes out, and whoever wants to get there does.
    for (from, to) in [(lord.middle, to), (from, lord.middle)] {
        let answer = wood.ask(&mut atlas, from, to, &[lord], 64).0;
        assert!(
            matches!(&answer, Answer::Way(legs) if length(from, legs) < 95.0),
            "{answer:?}"
        );
    }
    // But nobody who begins close to its edge runs through its middle.
    let inside = wood.on(-20.0, 6.0);
    let answer = wood.ask(&mut atlas, inside, to, &[lord], 64).0;
    let Answer::Way(legs) = answer else {
        panic!("{answer:?}")
    };
    let gap = nearest(inside, &legs, lord.middle);
    assert!((18.0..20.1).contains(&gap), "{gap} m from its middle");
    wood.go(inside, &legs);
}

/// Like an altar: stones with 1.7 m between them, wherever they stand on the grid. The way in is narrower than the squares of the map.
#[test]
fn a_ring_of_stones_is_entered_and_left() {
    for round in 0..100 {
        let mut plan = Plan::new(80.0, level);
        let middle = vec3(
            4.0 + 0.137 * (round % 8) as f32,
            0.0,
            4.0 + 0.131 * (round / 8 % 8) as f32,
        );
        for i in 0..6 {
            let (sin, cos) = (std::f32::consts::TAU * (i as f32 + 0.1 * (round % 10) as f32) / 6.0).sin_cos();
            plan.trunk(middle.x + 2.2 * cos, middle.z + 2.2 * sin, 0.26);
        }
        // A ladder in the middle of the stones.
        let floor = plan.platform(middle.x, 12.0, middle.z);
        plan.capsules.pop();
        let ladder = plan.vine(floor, floor);
        plan.links.clear();
        let up = middle + Vec3::Y * 12.0;
        for (from, to) in [(middle, up), (up, middle)] {
            plan.links.push(ts_nav::Link {
                from,
                to,
                by: ladder,
                seconds: 4.0,
            });
        }
        let mut wood = plan.grow();
        let mut atlas = wood.atlas();
        let outside = wood.on(-25.0, -20.0);
        for (from, to, over) in [
            (outside, middle, None),
            (middle, outside, None),
            (middle - Vec3::X, middle + Vec3::X, None),
            (outside, up, Some(ladder)),
            (up, outside, Some(ladder)),
        ] {
            let legs = wood.way(&mut atlas, from, to);
            let end = legs[legs.len() - 1].to;
            assert!(
                flat(end - to).length() < 0.1,
                "round {round}: ends at {end} and not at {to}"
            );
            assert_eq!(vines(&legs), Vec::from_iter(over), "round {round}");
            let metres = length(from, &legs);
            assert!(
                metres < 1.1 * flat(to - from).length() + 6.0,
                "round {round}: {metres} m, {legs:?}"
            );
            wood.go(from, &legs);
        }
    }
}

/// A yard of stones with a ladder at one end and a gap at the other, 9 m away: farther than the squares around the ladder's foot.
#[test]
fn a_ladder_in_a_closed_yard_is_found() {
    let mut plan = Plan::new(120.0, level);
    let (low, high) = (vec3(1.0, 0.0, -0.4), vec3(10.6, 0.0, 3.4));
    let mut stones = Vec::new();
    for i in 0..=16 {
        let x = low.x + 0.6 * i as f32;
        stones.extend([(x, low.z), (x, high.z)]);
    }
    stones.extend([0.2, 0.8, 1.4, 2.0, 2.6, 3.2].map(|z| (low.x, z)));
    // The gap is 1.7 m wide, as everywhere in the forest, and lies right between two lines of the grid.
    stones.extend([0.2, 0.83, 3.17].map(|z| (high.x, z)));
    for (x, z) in stones {
        plan.trunk(x, z, 0.32);
    }
    let floor = plan.platform(2.5, 12.0, 1.5);
    plan.capsules.pop();
    let ladder = plan.ladder(floor, Vec3::ZERO);
    let mut wood = plan.grow();
    let (from, up) = (wood.on(-40.0, 1.5), vec3(3.5, 12.0, 1.5));
    let legs = wood.way(&mut wood.atlas(), from, up);
    assert_eq!(vines(&legs), [ladder], "{legs:?}");
    wood.go(from, &legs);
    let legs = wood.way(&mut wood.atlas(), up, from);
    wood.go(up, &legs);
}

/// One floor at the height of the ground must not make the map look everywhere.
#[test]
fn a_deck_does_not_slow_the_search_down() {
    let mut plan = Plan::new(400.0, level);
    let deck = plan.platform(60.0, 0.2, 60.0);
    let mut wood = plan.grow();
    let (from, to) = (wood.on(-150.0, -140.0), wood.on(150.0, 140.0));
    let (answer, steps) = wood.ask(&mut wood.atlas(), from, to, &[], 1);
    let Answer::Way(legs) = answer else {
        panic!("{answer:?}")
    };
    assert!(length(from, &legs) < 412.0, "{legs:?}");
    assert!(steps < 500, "{steps} of 2500 squares");
    let to = wood.solids.floors()[deck].center + Vec3::X * 2.0;
    let legs = wood.way(&mut wood.atlas(), from, to);
    assert_eq!(legs[legs.len() - 1].to, to);
    wood.go(from, &legs);
}

/// He does not stand still while the map looks. When the answer comes he is not where the way begins any more.
#[test]
fn whoever_has_moved_on_meanwhile_leaves_out_what_is_behind_him() {
    let mut plan = Plan::new(200.0, level);
    plan.wall(vec3(0.0, 0.0, -60.0), vec3(0.0, 0.0, 20.0));
    let ends = [plan.platform(60.0, 12.0, 0.0), plan.platform(76.0, 12.0, 0.0)];
    let ladder = plan.ladder(ends[0], Vec3::NEG_X);
    let vine = plan.vine(ends[0], ends[1]);
    let goal = plan.floors[ends[1]].center + Vec3::X * 2.0;
    let wood = plan.grow_with_water(|x, z| (x < -20.0 && z > 5.0 && z < 40.0).then_some(0.7));
    let mut atlas = wood.atlas();
    let from = wood.on(-70.0, 0.0);
    let legs = wood.way(&mut atlas, from, goal);
    assert_eq!(vines(&legs), [ladder, vine]);
    let next = |at: Vec3| atlas.ahead(&wood.ways, &wood.solids, at, &legs);
    assert_eq!(next(from), 0);
    let first = legs.iter().position(|leg| leg.by.is_some()).expect("a ladder");
    assert!(first > 2, "{legs:?}");
    // Next to the end of the wall everything before it is behind him, and what is beyond it is hidden.
    let around = |x: f32| legs.iter().position(|leg| leg.to.x > x).expect("he gets there");
    let at = wood.on(-12.0, 16.0);
    assert!(
        next(at) >= around(-12.0) && legs[next(at)].to.x < 10.0,
        "{} of {legs:?}",
        next(at)
    );
    // Close to the ladder comes the ladder, and never what is behind a vine.
    assert_eq!(next(legs[first - 1].to), first);
    let beyond = wood.on(40.0, 3.0);
    assert!(
        (first - 1..=first).contains(&next(beyond)),
        "{} of {legs:?}",
        next(beyond)
    );
    // He does not cut through water that the way goes around.
    let wet = wood.on(-60.0, 1.0);
    let leg = Leg {
        to: wood.on(-15.0, 41.5),
        by: None,
    };
    let dry = Leg {
        to: wood.on(-15.0, 2.0),
        by: None,
    };
    assert_eq!(atlas.ahead(&wood.ways, &wood.solids, wet, &[dry, leg]), 0);
    assert_eq!(atlas.ahead(&wood.ways, &wood.solids, wet, &[]), 0);
}

/// Between roots that grow into each other nobody gets in. He stops outside, and does not look through the whole forest before.
#[test]
fn a_goal_in_a_closed_hole_ends_beside_it() {
    let mut plan = Plan::new(400.0, level);
    for i in 0..12 {
        let (sin, cos) = (std::f32::consts::TAU * i as f32 / 12.0).sin_cos();
        plan.trunk(60.0 + 3.0 * cos, 3.0 * sin, 0.8);
        // Another ring around it, and nobody gets into the space between the two either.
        plan.trunk(60.0 + 6.4 * cos, 6.4 * sin, 1.7);
    }
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let (from, hole) = (wood.on(-30.0, 10.0), wood.on(60.0, 0.0));
    let (answer, steps) = wood.ask(&mut atlas, from, hole, &[], 4);
    let Answer::Way(legs) = answer else {
        panic!("{answer:?}")
    };
    let end = legs[legs.len() - 1].to;
    // In the notch between two trunks of the outer ring a body stands 7.4 m from the middle.
    assert!((7.3..11.0).contains(&flat(end - hole).length()), "{end}");
    assert!(steps < 60, "{steps} steps");
    wood.go(from, &legs);
    // Whoever has fallen in gets around in there, but not out.
    let aside = hole + Vec3::X;
    let legs = wood.way(&mut atlas, hole, aside);
    assert!(length(hole, &legs) < 1.01, "{legs:?}");
    let (answer, steps) = wood.ask(&mut atlas, hole, from, &[], 4);
    assert!(
        matches!(&answer, Answer::Near(legs) if length(hole, legs) < 2.0),
        "{answer:?}"
    );
    assert!(steps < 20, "{steps} steps");
}

#[test]
fn a_goal_that_nobody_reaches_is_approached() {
    let mut plan = Plan::new(200.0, level);
    let corners = [(20.0, -20.0), (60.0, -20.0), (60.0, 20.0), (20.0, 20.0), (20.0, -20.0)];
    for pair in corners.windows(2) {
        plan.wall(vec3(pair[0].0, 0.0, pair[0].1), vec3(pair[1].0, 0.0, pair[1].1));
    }
    let high = plan.platform(-40.0, 12.0, -40.0);
    let high = plan.floors[high].center + Vec3::X * 2.0;
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let from = wood.on(-60.0, 10.0);
    // Behind walls: to the wall.
    let answer = wood.ask(&mut atlas, from, wood.on(28.0, 2.0), &[], 64).0;
    let Answer::Near(legs) = answer else {
        panic!("{answer:?}")
    };
    let end = legs[legs.len() - 1].to;
    assert!((14.0..17.5).contains(&end.x) && (end.z - 2.0).abs() < 1.5, "{end}");
    wood.go(from, &legs);
    // A platform to which nothing leads: to the ground below it.
    let answer = wood.ask(&mut atlas, from, high, &[], 64).0;
    let Answer::Near(legs) = answer else {
        panic!("{answer:?}")
    };
    let end = legs[legs.len() - 1].to;
    assert!(flat(end - high).length() < 1.5 && end.y < 1.0, "{end}");
    wood.go(from, &legs);
    // From up there to the ground: he stays, at the rim that is nearest.
    let answer = wood.ask(&mut atlas, high, from, &[], 64).0;
    let Answer::Near(legs) = answer else {
        panic!("{answer:?}")
    };
    assert!(legs.len() == 1 && legs[0].to.y == 12.0, "{legs:?}");
    wood.go(high, &legs);
}

/// The map in the menu knows no trunks: any place in the world is a goal.
#[test]
fn a_goal_inside_of_something_or_outside_of_the_world_ends_beside_it() {
    let mut plan = Plan::new(200.0, level);
    plan.trunk(30.0, 0.0, 1.5);
    plan.trunk(-30.0, 40.0, 9.0);
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let from = wood.on(-60.0, -10.0);
    for (goal, reach) in [
        (vec3(30.0, 0.0, 0.2), 2.6),
        (vec3(-30.0, 0.0, 41.0), 11.5),
        (vec3(300.0, 0.0, 10.0), 205.0),
        (vec3(20.0, 0.0, -150.0), 55.0),
    ] {
        let legs = wood.way(&mut atlas, from, goal);
        let end = legs[legs.len() - 1].to;
        assert!(flat(end - goal).length() < reach, "ends at {end} for {goal}");
        wood.go(from, &legs);
    }
}

/// Bridges and stairs: floors that touch, and one that begins on the ground.
#[test]
fn floors_that_touch_are_run_over() {
    let mut plan = Plan::new(200.0, level);
    let up = plan.platform(0.0, 3.0, 0.0);
    // Stairs of small floors, each a quarter of a metre higher.
    for step in 0..12 {
        plan.floors.push(ts_collision::Floor {
            center: vec3(3.0 + 0.8 * (12 - step) as f32, 0.25 * step as f32, 0.0),
            radius: 0.9,
        });
    }
    // A bridge to another platform. Its pieces overlap by more than a quarter of a metre: nobody stands right at a rim.
    for piece in 0..8 {
        plan.floors.push(ts_collision::Floor {
            center: vec3(-3.8 - 1.4 * piece as f32, 3.0, 0.0),
            radius: 1.0,
        });
    }
    let far = plan.platform(-17.5, 3.0, 0.0);
    let vine = {
        let last = plan.platform(-33.5, 3.0, 0.0);
        plan.vine(far, last)
    };
    let goals = [up, far].map(|floor| plan.floors[floor].center + Vec3::Z * 2.0);
    let last = plan.floors[plan.floors.len() - 1].center + Vec3::Z * 2.0;
    let mut wood = plan.grow();
    let mut atlas = wood.atlas();
    let from = wood.on(40.0, 5.0);
    for goal in goals {
        let legs = wood.way(&mut atlas, from, goal);
        assert_eq!(vines(&legs), []);
        assert_eq!(legs[legs.len() - 1].to, goal);
        wood.go(from, &legs);
        let back = wood.way(&mut atlas, goal, from);
        wood.go(goal, &back);
    }
    let legs = wood.way(&mut atlas, from, last);
    assert_eq!(vines(&legs), [vine]);
    wood.go(from, &legs);
    // Something stands on the bridge, and he does not get past it: there is no other way.
    let on_the_bridge = vec3(-8.0, 3.0, 0.0);
    let legs = wood.way(&mut atlas, on_the_bridge, goals[1]);
    atlas.close(on_the_bridge, legs[0]);
    let answer = wood.ask(&mut atlas, on_the_bridge, goals[1], &[], 64).0;
    assert!(matches!(answer, Answer::Near(_)), "{answer:?}");
    // Half a foot over the rim he still stands on the platform.
    let rim = vec3(0.0, 3.0, 3.3);
    let legs = wood.way(&mut wood.atlas(), rim, goals[1]);
    assert!(length(rim, &legs) < 21.0, "{legs:?}");
}

#[test]
fn a_new_question_takes_the_place_of_the_old_one() {
    let large = large(700.0);
    let wood: &Wood = &large.wood;
    let mut atlas = wood.atlas();
    assert!(!atlas.is_looking());
    assert_eq!(atlas.go_on(&wood.ways, &wood.solids, 4), None, "nobody has asked");
    let (from, to) = (large.inside, large.behind);
    atlas.ask(from, to, &[]);
    for _ in 0..20 {
        assert_eq!(atlas.go_on(&wood.ways, &wood.solids, 4), None);
    }
    let near = wood.on(-100.0, 10.0);
    let answer = wood.ask(&mut atlas, from, near, &[], 4).0;
    assert_eq!(answer, wood.ask(&mut wood.atlas(), from, near, &[], 1).0);
    assert_eq!(atlas.go_on(&wood.ways, &wood.solids, 4), None, "an answer comes once");
    // Already there.
    let answer = wood.ask(&mut atlas, near, near, &[], 4).0;
    assert!(
        matches!(&answer, Answer::Way(legs) if length(near, legs) < 0.01),
        "{answer:?}"
    );
}
