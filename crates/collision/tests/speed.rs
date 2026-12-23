//! What a step costs. Only a quiet machine gives a number that counts.

mod support;

use std::time::Instant;

use glam::Vec3;
use support::runner::Runner;
use support::tile::{known_tile, plain};
use ts_collision::{Nearby, Shape};

/// One hero who runs through the forest, ten enemies who chase him, and the camera behind him.
#[test]
#[ignore = "a measurement; run it alone with --release and -- --ignored --nocapture"]
fn a_hero_ten_enemies_and_the_camera_take_a_tenth_of_a_millisecond() {
    const STEPS: u32 = 18_000;
    for seed in [1, 2, 3] {
        let solids = known_tile(seed, Vec3::ZERO);
        let mut nearby = Nearby::default();
        let mut hero = Runner::new(&solids, Shape::HERO, plain(seed));
        let mut enemies: Vec<Runner> = (1..=10)
            .map(|number| Runner::new(&solids, Shape::HERO, plain(seed + 1000 * number)))
            .collect();
        let mut free = 0.0;
        let begin = Instant::now();
        for _ in 0..STEPS {
            hero.roam(&solids, &mut nearby);
            for enemy in &mut enemies {
                enemy.chase(&solids, &mut nearby, hero.mover.feet);
            }
            let view = (Vec3::Y * 0.436 - hero.forward * 0.9) * 6.0;
            free += solids.probe(&mut nearby, hero.mover.head(), view, 0.25);
        }
        let each = begin.elapsed().as_secs_f64() * 1e6 / f64::from(STEPS);
        println!("tile {seed}: {each:.1} µs per step");
        assert!(free > 0.0, "the camera sees nothing");
        assert!(each < 100.0, "{each:.1} µs per step");
    }
}
