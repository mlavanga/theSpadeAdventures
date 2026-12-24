//! What the ways cost, printed as a table: the far map of a forest of 700 m, and the search of six pursuers.
//!
//! `cargo run --release -p ts_nav --example cost [picture.svg]`
//!
//! Whatever is measured while something else runs on this machine is indicative only.

#[path = "../tests/support/mod.rs"]
mod support;

use std::fmt::Write;
use std::time::Instant;

use glam::Vec3;
use support::{flat, large, length, vines};
use ts_collision::Mover;
use ts_core::Rng;
use ts_nav::{Answer, Leg};

const SIDE: f32 = 700.0;

fn main() -> std::io::Result<()> {
    let large = large(SIDE);
    let wood = &large.wood;
    println!(
        "{:.0} m, {} capsules, {} floors",
        SIDE,
        wood.solids.capsules().len(),
        wood.solids.floors().len()
    );
    println!("\nlooking at all squares");
    for squares in [1, 3, 8] {
        let mut atlas = wood.atlas();
        let mut times = Vec::new();
        loop {
            let begin = Instant::now();
            let is_ready = atlas.prepare(&wood.ways, &wood.solids, large.inside, squares);
            times.push(begin.elapsed().as_secs_f64() * 1e3);
            if is_ready {
                break;
            }
        }
        print(&format!("{squares} per step"), &mut times);
    }
    let mut ways: Vec<(&str, Vec3, Vec<Leg>)> = Vec::new();
    let questions = [
        ("out of the horseshoe", large.inside, large.behind),
        ("from corner to corner", wood.on(-330.0, 330.0), wood.on(330.0, -330.0)),
        ("up onto the fifth platform", wood.on(200.0, 250.0), large.platforms[4]),
        ("along the platforms", large.platforms[0], large.platforms[9]),
    ];
    for (is_known, title) in [
        (false, "a far way, nothing known"),
        (true, "a far way, everything known"),
    ] {
        println!("\n{title}");
        for squares in [1, 4, u32::MAX] {
            for (name, from, to) in questions {
                let mut atlas = wood.atlas();
                if is_known {
                    atlas.prepare(&wood.ways, &wood.solids, from, u32::MAX);
                }
                atlas.ask(from, to, &[]);
                let mut times = Vec::new();
                let answer = loop {
                    let begin = Instant::now();
                    let answer = atlas.go_on(&wood.ways, &wood.solids, squares);
                    times.push(begin.elapsed().as_secs_f64() * 1e3);
                    if let Some(answer) = answer {
                        break answer;
                    }
                };
                let (Answer::Way(legs) | Answer::Near(legs)) = answer;
                let budget = if squares == u32::MAX {
                    "at once".into()
                } else {
                    format!("{squares} per step")
                };
                print(&format!("{name}, {budget}"), &mut times);
                if is_known && squares == u32::MAX {
                    println!(
                        "    {:.0} m as the crow flies, {:.0} m in {} legs, vines {:?}",
                        flat(to - from).length(),
                        length(from, &legs),
                        legs.len(),
                        vines(&legs)
                    );
                    ways.push((name, from, legs));
                }
            }
        }
    }
    pursue(&large);
    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(path, picture(&large, &ways))?;
    }
    Ok(())
}

/// Six bodies run after a seventh through the forest for a minute. Each of them asks for a new way four times per second.
fn pursue(large: &support::Large) {
    const EVERY: usize = 15;
    println!("\nsix pursuers, each with a new way four times per second (indicative)");
    let wood = &large.wood;
    let mut ways = ts_nav::Ways::new(&wood.solids, ts_collision::Shape::HERO);
    let mut rng = Rng::new(5, "pursuit");
    let mut nearby = ts_collision::Nearby::default();
    let mut hero = Mover::at(ts_collision::Shape::HERO, wood.on(0.0, 200.0));
    let mut pursuers: Vec<Mover> = (0..6)
        .map(|_| {
            let place = hero.feet + rng.heading() * rng.range(8.0, 30.0);
            Mover::at(ts_collision::Shape::HERO, wood.on(place.x, place.z))
        })
        .collect();
    let mut routes = vec![Vec::new(); 6];
    let mut goal = hero.feet;
    let (mut route, mut single, mut together) = (Vec::new(), Vec::new(), Vec::new());
    for step in 0..60 * 60 {
        if step % 120 == 0 || flat(goal - hero.feet).length() < 2.0 {
            let place = wood.on(rng.range(-200.0, 200.0), rng.range(100.0, 320.0));
            goal = hero.feet + flat(place - hero.feet).clamp_length_max(30.0);
            ways.find(&wood.solids, hero.feet, goal, &mut route);
        }
        let mut all = 0.0;
        for (number, (pursuer, route)) in pursuers.iter_mut().zip(&mut routes).enumerate() {
            if step % EVERY == number {
                let begin = Instant::now();
                ways.find(&wood.solids, pursuer.feet, hero.feet, route);
                let time = begin.elapsed().as_secs_f64() * 1e3;
                single.push(time);
                all += time;
            }
            run(wood, pursuer, &mut nearby, route, 6.4);
        }
        together.push(all);
        run(wood, &mut hero, &mut nearby, &mut route, 6.0);
    }
    print("one search", &mut single);
    print("one step with all of them", &mut together);
}

fn run(wood: &support::Wood, mover: &mut Mover, nearby: &mut ts_collision::Nearby, route: &mut Vec<Vec3>, speed: f32) {
    while route
        .first()
        .is_some_and(|corner| flat(corner - mover.feet).length() < 0.2)
    {
        route.remove(0);
    }
    let wish = route.first().map_or(Vec3::ZERO, |corner| {
        flat(corner - mover.feet).normalize_or_zero() * speed
    });
    mover.walk(&wood.solids, nearby, wish);
}

fn print(name: &str, times: &mut [f64]) {
    times.sort_by(f64::total_cmp);
    let (count, all) = (times.len(), times.iter().sum::<f64>());
    println!(
        "  {name:<44} {count:>6} times {all:>9.2} ms, on average {:>7.3} ms, 99 of 100 below {:>7.3} ms, at most {:>7.3} ms",
        all / count as f64,
        times[(count * 99 / 100).min(count - 1)],
        times[count - 1]
    );
}

/// The forest from above with the ways.
fn picture(large: &support::Large, ways: &[(&str, Vec3, Vec<Leg>)]) -> String {
    let half = 0.5 * SIDE;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1400\" height=\"1400\" viewBox=\"{} {} {SIDE} {SIDE}\">\n\
         <rect x=\"{}\" y=\"{}\" width=\"{SIDE}\" height=\"{SIDE}\" fill=\"#e8efe0\"/>\n",
        -half, -half, -half, -half
    );
    let mut line = |a: Vec3, b: Vec3, color: &str, width: f32| {
        let _ = writeln!(
            svg,
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{color}\" stroke-width=\"{width:.2}\" stroke-linecap=\"round\"/>",
            a.x, a.z, b.x, b.z
        );
    };
    for capsule in large.wood.solids.capsules() {
        line(capsule.segment.a, capsule.segment.b, "#5b4632", 2.0 * capsule.radius);
    }
    for floor in large.wood.solids.floors() {
        line(floor.center, floor.center, "#c9a227", 2.0 * floor.radius);
    }
    for ((_, from, legs), color) in ways.iter().zip(["#d62828", "#1d4ed8", "#9333ea", "#0f766e"]) {
        let mut here = *from;
        for leg in legs {
            line(here, leg.to, color, if leg.by.is_some() { 0.6 } else { 1.0 });
            line(leg.to, leg.to, color, 2.4);
            here = leg.to;
        }
    }
    svg + "</svg>\n"
}
