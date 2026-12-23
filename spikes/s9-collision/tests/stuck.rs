//! Nothing holds the hero where a way is open. The reviewer wrote the first three tests, and they failed as long as the
//! controller looked at one contact after the other. The others look for more such places, and brute force decides whether a
//! way is open.

mod reference;

use std::f32::consts::TAU;
use std::ops::Range;

use glam::{Vec3, vec3};
use parry3d::shape::Capsule;
use spike_s9_collision::mover::{BODY, Ground, Mover, STEP_SECONDS};
use spike_s9_collision::rng::Rng;
use spike_s9_collision::scene::{Case, Scene};
use spike_s9_collision::sweep::Nearby;
use spike_s9_collision::world::World;

/// A bank of 60 degrees and a trunk that leans over it leave a level passage. The hero comes to rest in it and runs along
/// it for one second.
fn covered_beside_a_trunk(lean: f32, heading: Vec3) -> f32 {
    let steep = 60.0_f32.to_radians().tan();
    let foot = vec3(2.0, -2.0 * steep, 0.0);
    let top = foot + vec3(-lean.to_radians().tan(), 1.0, 0.0) * 12.0;
    let world = World::new(|x, _| -x * steep, vec![Capsule::new(foot - Vec3::Y, top, 0.8)]);
    let mut nearby = Nearby::default();
    let mut mover = Mover::at(vec3(0.4, 2.5, 0.0));
    for _ in 0..600 {
        mover.walk(&world, &mut nearby, Vec3::ZERO);
    }
    assert!(mover.ground.is_some(), "nothing carries the hero: {mover:?}");
    let start = mover.feet;
    for _ in 0..60 {
        mover.walk(&world, &mut nearby, heading * 6.0);
    }
    mover.feet.distance(start)
}

/// Two steep faces carry the hero together. One of them may lean over him: that must not nail him to the spot.
#[test]
fn a_hero_between_a_bank_and_a_leaning_trunk_can_run_along_them() {
    let mut caught = Vec::new();
    for lean in [-1.0, 0.0, 0.1, 0.5, 1.0, 2.0] {
        for heading in [Vec3::Z, Vec3::NEG_Z] {
            let covered = covered_beside_a_trunk(lean, heading);
            if covered < 5.0 {
                caught.push(format!(
                    "trunk leaning over by {lean} degrees: {covered:.2} m towards {heading}"
                ));
            }
        }
    }
    assert!(
        caught.is_empty(),
        "caught in one second at 6 m/s:\n{}",
        caught.join("\n")
    );
}

/// Places in generated tiles where a hero who only runs has been caught, between a trunk and a bank. Brute force finds a
/// straight way of 1 m there that keeps 9.9 mm of the skin of 10 mm free: its heading in degrees and its slope are given.
#[test]
fn a_hero_leaves_where_a_straight_way_is_open() {
    let mut nearby = Nearby::default();
    let mut caught = Vec::new();
    for (seed, feet, degrees, slope) in [
        (5007, vec3(19.363516, 6.103193, -4.6585474), 115.0_f32, 0.05),
        (5005, vec3(18.586367, 5.4554143, 3.250585), 247.5, 0.0),
        // Here two triangles of the bank and the trunk touch him.
        (5005, vec3(18.48368, 5.365153, 3.0541742), 237.5, 0.25),
        (5077, vec3(16.8363, 5.9282, -23.6612), 77.5, 0.5),
    ] {
        let world = World::generate(seed);
        let mut mover = Mover::at(feet);
        for _ in 0..30 {
            mover.walk(&world, &mut nearby, Vec3::ZERO);
        }
        let start = mover.feet;
        let heading = vec3(degrees.to_radians().cos(), 0.0, degrees.to_radians().sin());
        for _ in 0..60 {
            mover.walk(&world, &mut nearby, heading * 6.0);
        }
        let covered = (mover.feet - start).dot(heading);
        if covered < 0.8 {
            caught.push(format!(
                "tile {seed} at {feet}: {covered:.2} m, the open way has a slope of {slope}"
            ));
        }
    }
    assert!(
        caught.is_empty(),
        "caught in one second at 6 m/s:\n{}",
        caught.join("\n")
    );
}

/// Rolling hills of 3 m, at most 25 degrees steep, without a single obstacle. Nothing may stop a runner there. Six different
/// triangles meet at a sample of the terrain, more than the controller has slides for.
#[test]
fn a_hero_who_runs_over_open_hills_never_stops_dead() {
    let world = World::new(|x, z| 3.0 * (x * TAU / 40.0).sin() * (z * TAU / 50.0).sin(), Vec::new());
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(1);
    let mut caught = Vec::new();
    for run in 0..200 {
        let heading = rng.heading();
        let side = vec3(-heading.z, 0.0, heading.x);
        let start = side * rng.range(-15.0, 15.0) - heading * 20.0;
        let mut mover = Mover::at(vec3(start.x, 3.1, start.z));
        for _ in 0..120 {
            mover.walk(&world, &mut nearby, Vec3::ZERO);
        }
        let start = mover.feet;
        for _ in 0..360 {
            mover.walk(&world, &mut nearby, heading * 6.0);
        }
        let covered = (mover.feet - start).dot(heading);
        if covered < 30.0 {
            caught.push(format!(
                "run {run} towards {heading}: {covered:.1} of 36 m, stands at {}",
                mover.feet
            ));
        }
    }
    assert!(caught.is_empty(), "stopped dead on open ground:\n{}", caught.join("\n"));
}

/// Falls and comes to rest.
fn dropped(world: &World, nearby: &mut Nearby, place: Vec3) -> Mover {
    let mut mover = Mover::at(place);
    for _ in 0..360 {
        mover.walk(world, nearby, Vec3::ZERO);
    }
    mover
}

fn across(heading: Vec3) -> Vec3 {
    vec3(-heading.z, 0.0, heading.x)
}

/// A number from 0 to 1 that belongs to a sample of the terrain.
fn grain(seed: u64, x: f32, z: f32) -> f32 {
    let (x, z) = ((x * 2.0) as i64 as u64, (z * 2.0) as i64 as u64);
    Rng::new(seed ^ x.wrapping_mul(0xA24B_AED4_963E_E407) ^ z.wrapping_mul(0x9FB2_1C65_1E98_DF25)).unit()
}

/// The sharp edge of a ridge at every whole number.
fn tooth(place: f32) -> f32 {
    (place.rem_euclid(1.0) - 0.5).abs()
}

/// Terrain of some shape, stretched until its steepest triangle has a slope of `degrees`.
fn stretched(shape: fn(f32, f32) -> f32, degrees: f32) -> World {
    let ups = World::new(shape, Vec::new());
    let ups = ups.terrain.triangles().filter_map(|triangle| triangle.normal());
    let steepest = ups.map(|normal| normal.y.abs()).fold(1.0, f32::min).acos();
    let factor = degrees.to_radians().tan() / steepest.tan();
    World::new(|x, z| factor * shape(x, z), Vec::new())
}

/// Up to the limit there are no exceptions: neither samples nor creases, ridges and pits take a runner's progress away.
#[test]
fn no_open_ground_below_the_limit_stops_a_runner() {
    let shapes: [(&str, fn(f32, f32) -> f32); 5] = [
        ("hills", |x, z| (x * TAU / 40.0).sin() * (z * TAU / 50.0).sin()),
        ("random heights", |x, z| grain(1, x, z)),
        ("slanting ridges", |x, z| tooth((x + 0.7 * z) / 6.0)),
        ("pyramids", |x, z| -tooth(x / 5.0).max(tooth(z / 5.0))),
        ("pits", |x, z| tooth(x / 5.0).max(tooth(z / 5.0))),
    ];
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(2);
    for (name, shape) in shapes {
        for degrees in [1.0, 20.0, 49.95] {
            let world = stretched(shape, degrees);
            for run in 0..40 {
                let speed = rng.range(1.0, 8.0);
                let mut heading = rng.heading();
                if run % 2 == 1 {
                    // Almost along the grid, so that he crosses one sample after the other.
                    let grid = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][rng.below(4)];
                    heading = (grid + heading * 0.1).normalize();
                }
                let start = across(heading) * rng.range(-15.0, 15.0) - heading * 20.0;
                let above = world.terrain.root_aabb().maxs.y + 0.1;
                let mut mover = dropped(&world, &mut nearby, start.with_y(above));
                // Forty metres in pieces of half a second.
                for _ in 0..(80.0 / speed) as u32 {
                    let before = mover.feet;
                    for _ in 0..30 {
                        mover.walk(&world, &mut nearby, heading * speed);
                    }
                    let share = (mover.feet - before).dot(heading) / (speed * 30.0 * STEP_SECONDS);
                    // The speed counts along the slope: on 50 degrees 64 % of it go forward, and less across a pit.
                    assert!(
                        share > 0.4,
                        "{name} of {degrees} degrees, run {run}: {share:.2} of {speed} m/s towards {heading} at {}",
                        mover.feet
                    );
                }
            }
        }
    }
}

/// The gap between the trunks is a tenth of a millimetre wider than the hero with his skin. A kilometre from the origin, where
/// the places of the trunks are rounded by almost as much, it has to be three tenths.
#[test]
fn the_hero_passes_a_gap_as_wide_as_himself() {
    let mut nearby = Nearby::default();
    let mut rng = Rng::new(3);
    let places = [(Vec3::ZERO, 1e-4), (vec3(999.7, 0.0, -999.7), 3e-4)];
    for (run, (place, spare)) in (0..100).flat_map(|run| places.map(|place| (run, place))) {
        let gap = 2.0 * (BODY.radius + BODY.skin) + spare;
        let heading = rng.heading();
        let side = across(heading);
        let axis = Vec3::Y + heading * rng.range(-0.2, 0.2);
        let trunks = [side, -side].map(|out| {
            let radius = rng.range(0.3, 2.0);
            let foot = out * (0.5 * gap + radius);
            Capsule::new(foot - axis * 3.0, foot + axis * 10.0, radius)
        });
        let slope = rng.range(-0.7, 0.7);
        let world = World::new(|x, z| slope * vec3(x, 0.0, z).dot(heading), trunks.to_vec()).moved(place);
        let start = place + side * rng.range(-0.2, 0.2) - heading * 3.0;
        let mut mover = dropped(&world, &mut nearby, start.with_y(5.0));
        for _ in 0..240 {
            mover.walk(&world, &mut nearby, heading * 3.0);
        }
        let covered = (mover.feet - start).dot(heading);
        assert!(
            covered > 6.0,
            "run {run}: {covered:.2} m on a slope of {slope}, {mover:?}"
        );
    }
}

/// Banks of 51 to 80 degrees and trunks that lean away from the hero or over him, thin and thick, along the grid and not.
#[test]
fn every_passage_between_a_bank_and_a_trunk_is_open() {
    let mut nearby = Nearby::default();
    let mut stood = 0;
    for bank in [51.0_f32, 60.0, 70.0, 80.0] {
        for lean in [-1.0_f32, 0.0, 0.01, 0.1, 1.0, 5.0, 20.0] {
            for radius in [0.3, 0.8, 2.0] {
                for out in [Vec3::X, vec3(0.8, 0.0, 0.6)] {
                    let steep = bank.to_radians().tan();
                    let foot = (out - Vec3::Y * steep) * (1.2 + radius);
                    let axis = Vec3::Y - out * lean.to_radians().tan();
                    let trunk = Capsule::new(foot - Vec3::Y * 3.0, foot + axis * 14.0, radius);
                    let world = World::new(|x, z| -vec3(x, 0.0, z).dot(out) * steep, vec![trunk]);
                    let start = dropped(&world, &mut nearby, out * 0.3 + Vec3::Y * 2.5);
                    if start.ground.is_none() {
                        // Slid past the trunk.
                        continue;
                    }
                    stood += 1;
                    for heading in [across(out), -across(out)] {
                        let mut mover = start.clone();
                        for _ in 0..60 {
                            mover.walk(&world, &mut nearby, heading * 6.0);
                        }
                        let covered = mover.feet.distance(start.feet);
                        assert!(
                            covered > 2.0,
                            "bank {bank}, trunk {radius} m, leaning by {lean} degrees: {covered:.2} m towards {heading}"
                        );
                    }
                }
            }
        }
    }
    assert!(stood > 100, "only {stood} heroes stood in a passage");
}

/// Whoever runs against a bank or into a corner and gets nowhere stands still. Lines that carry nobody must not tempt him: he
/// would climb them a little, slide back and tremble.
#[test]
fn a_hero_who_gets_nowhere_stands_still() {
    let (mut held, mut trembling) = (0, 0);
    for seed in 5000..5008 {
        let mut scene = Scene::new(Case::Run, seed);
        let places: Vec<Vec3> = (0..9000)
            .flat_map(|_| {
                scene.step();
                scene.movers().map(|hero| hero.feet).collect::<Vec<_>>()
            })
            .collect();
        for half_second in places.windows(31) {
            if half_second[0].distance(half_second[30]) < 0.05 {
                held += 1;
                trembling += u32::from(half_second[29].distance(half_second[30]) > 0.005);
            }
        }
    }
    assert!(held > 5000, "only {held} steps without progress");
    assert!(
        100 * trembling < held,
        "{trembling} of {held} steps without progress tremble"
    );
}

fn direction(degrees: f32) -> Vec3 {
    vec3(degrees.to_radians().cos(), 0.0, degrees.to_radians().sin())
}

/// Whether the hero gets 60 cm away within two seconds, running straight on in one of 64 directions.
fn leaves(world: &World, nearby: &mut Nearby, start: &Mover) -> bool {
    (0..64).any(|turn| {
        let wish = direction(turn as f32 * 360.0 / 64.0) * 6.0;
        let mut mover = start.clone();
        (0..120).any(|_| {
            mover.walk(world, nearby, wish);
            mover.feet.distance(start.feet) > 0.6
        })
    })
}

/// Looks for a straight way of 60 cm below the slope limit, on which the capsule keeps 9.9 mm of its skin free and the hero
/// can stand everywhere. Returns its direction in degrees and its slope.
fn way_out(world: &World, nearby: &mut Nearby, feet: Vec3) -> Option<(f32, f32)> {
    let directions = (0..72).map(|n| n as f32 * 5.0);
    let mut ways = directions.flat_map(|degrees| (-23..=23).map(move |n| (degrees, n as f32 * 0.05)));
    ways.find(|(degrees, slope)| {
        let way = (direction(*degrees) + Vec3::Y * *slope).normalize() * 0.6;
        (1..=30).all(|n| {
            let place = feet + way * (n as f32 / 30.0);
            let mut mover = Mover::at(place);
            mover.ground = Some(Ground {
                normal: Vec3::Y,
                capsule: None,
            });
            reference::clearance(world, mover.core(), BODY.radius) > f64::from(BODY.skin) - 1e-4 && {
                mover.walk(world, nearby, Vec3::ZERO);
                mover.ground.is_some() && mover.feet.distance(place) < 0.02
            }
        })
    })
}

/// Steep and rough ground full of leaning trunks, roots and low branches: more corners than in any tile.
fn thicket(seed: u64) -> (World, Rng) {
    let mut rng = Rng::new(seed);
    let (steep, along, rough) = (rng.range(0.0, 1.8), rng.heading(), rng.range(0.0, 0.5));
    let shape = rng.below(3);
    let height = |x: f32, z: f32| {
        let place = vec3(x, 0.0, z).dot(along);
        // A slope, the foot of one, or a ravine.
        [place, place.max(0.0), place.abs()][shape] * steep + rough * grain(seed, x, z)
    };
    let solids = (0..6 + rng.below(20)).map(|_| {
        let (x, z) = (rng.range(-4.0, 4.0), rng.range(-4.0, 4.0));
        let foot = vec3(x, height(x, z), z);
        let out = rng.heading();
        let along = (out + Vec3::Y * rng.range(-0.5, 0.5)) * rng.range(1.0, 5.0);
        let low = foot + Vec3::Y * rng.range(0.5, 3.0);
        match rng.below(3) {
            0 => Capsule::new(
                foot - Vec3::Y,
                foot + (Vec3::Y + out * rng.range(0.0, 0.6)) * 8.0,
                rng.range(0.3, 1.5),
            ),
            1 => Capsule::new(foot, foot + along, rng.range(0.1, 0.5)),
            _ => Capsule::new(low, low + along, rng.range(0.2, 1.0)),
        }
    });
    let solids = solids.collect();
    (World::new(height, solids), rng)
}

/// What a search has found.
#[derive(Default)]
struct Search {
    /// Places where a hero stood or did not get on.
    places: u32,
    /// Of these, holes that he cannot leave, but where brute force finds no way either.
    holes: u32,
    missed: Vec<String>,
}

impl Search {
    fn look(&mut self, world: &World, nearby: &mut Nearby, hero: &Mover, name: &str) {
        self.places += 1;
        if hero.ground.is_none() {
            self.missed
                .push(format!("{name}: neither stands nor falls at {}", hero.feet));
        } else if !leaves(world, nearby, hero) {
            self.holes += 1;
            if let Some((degrees, slope)) = way_out(world, nearby, hero.feet) {
                let place = hero.feet;
                self.missed.push(format!(
                    "{name}: held at {place}, a way of slope {slope:.2} leads towards {degrees}"
                ));
            }
        }
    }

    /// Heroes who fall into thickets, run into a corner and rest there.
    fn in_thickets(&mut self, seeds: Range<u64>) {
        let mut nearby = Nearby::default();
        for seed in seeds {
            let (world, mut rng) = thicket(seed);
            for _ in 0..40 {
                let place = vec3(rng.range(-4.0, 4.0), 0.0, rng.range(-4.0, 4.0));
                let mut hero = Mover::at(place.with_y(world.ground(place) + rng.range(1.0, 9.0)));
                let wish = rng.heading() * rng.range(0.0, 6.0);
                if reference::clearance(&world, hero.core(), BODY.radius) < f64::from(BODY.skin)
                    || reference::height_above_terrain(&world, hero.feet) < 0.0
                {
                    continue;
                }
                for step in 0..600 {
                    hero.walk(&world, &mut nearby, if step < 240 { wish } else { Vec3::ZERO });
                }
                // Out of the thicket nothing holds him, and down a steep slope he slides on and on.
                if hero.feet.with_y(0.0).length() < 12.0 && hero.velocity.length() < 0.5 {
                    self.look(&world, &mut nearby, &hero, &format!("thicket {seed}"));
                }
            }
        }
    }

    /// Heroes who run through generated tiles and do not get on for half a second.
    fn in_tiles(&mut self, seeds: Range<u64>, steps: u32) {
        let mut nearby = Nearby::default();
        for seed in seeds {
            let mut scene = Scene::new(Case::Run, seed);
            let (mut since, mut place) = (0, Vec3::ZERO);
            for step in 0..steps {
                scene.step();
                for hero in scene.movers() {
                    if hero.feet.distance(place) > 0.25 {
                        (since, place) = (step, hero.feet);
                    } else if step == since + 30 {
                        self.look(&scene.world, &mut nearby, hero, &format!("tile {seed}, step {step}"));
                    }
                }
            }
        }
    }

    /// Shares the seeds out to four threads.
    fn spread(seeds: Range<u64>, work: impl Fn(&mut Self, Range<u64>) + Sync) -> Self {
        let share = (seeds.end - seeds.start).div_ceil(4);
        let starts = seeds.step_by(share as usize);
        std::thread::scope(|scope| {
            let work = &work;
            let workers: Vec<_> = starts
                .map(|start| {
                    scope.spawn(move || {
                        let mut search = Self::default();
                        work(&mut search, start..start + share);
                        search
                    })
                })
                .collect();
            let found = workers
                .into_iter()
                .map(|worker| worker.join().expect("no search failed"));
            found.fold(Self::default(), |mut all, search| {
                all.places += search.places;
                all.holes += search.holes;
                all.missed.extend(search.missed);
                all
            })
        })
    }

    fn assert_nothing_missed(&self, name: &str) {
        println!(
            "{name}: {} places, {} of them holes without a way out",
            self.places, self.holes
        );
        assert!(self.missed.is_empty(), "{}", self.missed.join("\n"));
    }
}

#[test]
fn a_hero_is_held_only_where_no_way_leads_out() {
    let mut thickets = Search::spread(0..40, Search::in_thickets);
    // In these, the first controller held a hero beside an open way or left him hanging in the air.
    for seed in [227, 306, 739, 809, 823, 959, 1170] {
        thickets.in_thickets(seed..seed + 1);
    }
    assert!(thickets.places > 500, "only {} heroes stood", thickets.places);
    thickets.assert_nothing_missed("thickets");
    let tiles = Search::spread(5000..5008, |search, seeds| search.in_tiles(seeds, 3600));
    tiles.assert_nothing_missed("tiles");
}

#[test]
#[ignore = "1,200 thickets and 6.5 hours of running through 80 tiles; takes a minute with --release"]
fn a_long_search_finds_no_way_that_a_hero_misses() {
    Search::spread(0..1200, Search::in_thickets).assert_nothing_missed("thickets");
    let tiles = Search::spread(5000..5080, |search, seeds| search.in_tiles(seeds, 17_550));
    tiles.assert_nothing_missed("tiles");
    assert_eq!(tiles.holes, 0, "generated tiles have holes");
}
