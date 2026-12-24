//! What becomes of the ways once the forest is planted around them. The tests of `ts_flora` ask for the same.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::{Capsule, Shape, Solids};
use ts_flora::Forest;
use ts_nav::{Answer, Atlas, Rates, Ways};
use ts_routes::Rule;
use ts_worldgen::WorldData;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Distance between somebody upright and the surface of a capsule.
fn gap(capsule: &Capsule, feet: Vec3, height: f32) -> f32 {
    let (from, to) = (capsule.segment.a, capsule.segment.b);
    let away = |share: f32| {
        let point = from.lerp(to, share);
        point.distance(feet.with_y(point.y.clamp(feet.y, feet.y + height)))
    };
    // Along the axis the distance first falls and then grows, so the nearest point is found by leaving out a third at a time.
    let (mut start, mut end) = (0.0, 1.0);
    for _ in 0..20 {
        let (a, b) = (start + (end - start) / 3.0, end - (end - start) / 3.0);
        if away(a) < away(b) { end = b } else { start = a }
    }
    away(start).min(away(0.0)).min(away(1.0)) - capsule.radius
}

/// Room between somebody who stands or hangs here and everything solid within three metres.
fn room(solids: &Solids, feet: Vec3, height: f32) -> f32 {
    const WIDE: Vec3 = Vec3::splat(3.0);
    let near = solids.capsules_in(feet - WIDE, feet + WIDE + Vec3::Y * height);
    near.map(|capsule| gap(capsule, feet, height)).fold(f32::MAX, f32::min)
}

/// Room for everybody who swings on a vine, all along its way.
fn beside_vines(forest: &Forest, solids: &Solids) -> Vec<(f32, Vec2)> {
    let swings = forest.routes.swings.iter().flat_map(|swing| {
        (-20..=20).map(move |step| {
            let along = swing.half * step as f32 / 20.0;
            let hands = swing.anchor.y - (swing.length * swing.length - along * along).sqrt();
            (swing.anchor + vec3(swing.along.x, 0.0, swing.along.y) * along).with_y(hands - 1.9)
        })
    });
    swings.map(|feet| (room(solids, feet, 1.9), flat(feet))).collect()
}

/// Everything on the ground that somebody wants to get to, the start first.
fn goals(forest: &Forest) -> Vec<Vec3> {
    let land = &forest.land;
    let start = land.data.start();
    let places = std::iter::once(start).chain((0..land.sites.len()).filter(|place| *place != start));
    let places = places.flat_map(|place| {
        let site = &land.sites[place];
        [site.spot, site.altar, site.seed].into_iter().flatten()
    });
    // Whoever wants to climb stands before the ladder.
    let ladders = forest.routes.ladders.iter();
    let ladders = ladders.map(|ladder| flat(ladder.anchor) + ladder.out * 0.6);
    places.chain(ladders).map(|at| land.on(at)).collect()
}

/// Those that nobody reaches from the start without vines. The way finder of the game looks for the ways.
fn out_of_reach(solids: &Solids, goals: &[Vec3]) -> Vec<Vec3> {
    const BESIDE: f32 = 1.5;
    let rates = Rates {
        run: 6.0,
        vines: 1.0,
        water: 1.5,
        deep: 0.35,
    };
    let ways = Ways::new(solids, Shape::HERO);
    let mut atlas = Atlas::new(&ways, solids, Vec::new(), rates);
    let (mut reached, mut left, mut lost) = (goals[..1].to_vec(), goals[1..].to_vec(), Vec::new());
    // Always the goal that is nearest to one that is reached already: short ways are found quickly.
    let nearest = |reached: &[Vec3], goal: Vec3| {
        let nearest = reached.iter().copied();
        nearest
            .min_by(|a, b| a.distance(goal).total_cmp(&b.distance(goal)))
            .unwrap_or(goal)
    };
    while !left.is_empty() {
        let away = |goal: &Vec3| nearest(&reached, *goal).distance(*goal);
        let next = (0..left.len()).min_by(|a, b| away(&left[*a]).total_cmp(&away(&left[*b])));
        let goal = left.swap_remove(next.unwrap_or(0));
        atlas.ask(nearest(&reached, goal), goal, &[]);
        let answer = std::iter::repeat_with(|| atlas.go_on(&ways, solids, 1000)).find_map(|answer| answer);
        match answer {
            Some(Answer::Way(legs)) if legs.last().is_none_or(|leg| leg.to.distance(goal) < BESIDE) => {
                reached.push(goal)
            }
            _ => lost.push(goal),
        }
    }
    lost
}

pub fn rules(data: WorldData) -> Vec<Rule> {
    let forest = Forest::grow(data);
    let (land, solids) = (&forest.land, forest.solids());
    let goals = goals(&forest);
    let sites = land.sites.iter().flat_map(|site| [site.spot, site.altar, site.seed]);
    let sites = sites.flatten().map(|at| (room(&solids, land.on(at), 1.8), at));
    let count = |lost: Vec<Vec2>| [(lost.len() as f32, lost.first().copied().unwrap_or_default())];
    let lost = out_of_reach(&solids, &goals).into_iter().map(flat).collect();
    // Things that would stand in a trunk or before a ladder are left out.
    let things = || forest.cells.iter().flat_map(|cell| &cell.things);
    let pieces = land.pieces.iter().map(|piece| Vec2::from(piece.at));
    let left_out = pieces.filter(|at| !things().any(|thing| flat(thing.at).distance(*at) < 0.01));
    vec![
        Rule::new(
            "solid beside a vine",
            (1.2, f32::INFINITY),
            beside_vines(&forest, &solids),
        ),
        Rule::new("solid at a spot", (0.9, f32::INFINITY), sites),
        Rule::new("not on foot", (0.0, 0.0), count(lost)),
        Rule::new("pieces left out", (0.0, 0.0), count(left_out.collect())),
    ]
}
