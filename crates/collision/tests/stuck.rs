//! Nothing holds the hero where a way is open. The first controller looked at one contact after the other, and these places
//! caught it. Brute force decides whether a way is open.

mod support;

use std::f32::consts::TAU;
use std::ops::Range;

use glam::{Vec3, vec3};
use support::reference;
use support::runner::Runner;
use support::tile::{known_tile, plain, shaped, shaped_at, tile};
use ts_collision::{Capsule, Ground, Mover, Nearby, STEP_SECONDS, Shape, Solids};
use ts_core::Rng;

const HERO: Shape = Shape::HERO;

/// Falls and comes to rest.
fn dropped(solids: &Solids, nearby: &mut Nearby, place: Vec3) -> Mover {
    let mut mover = Mover::at(HERO, place);
    for _ in 0..360 {
        mover.walk(solids, nearby, Vec3::ZERO);
    }
    mover
}

fn across(heading: Vec3) -> Vec3 {
    vec3(-heading.z, 0.0, heading.x)
}

/// Where the hero is after some steps with the same wish.
fn walked(solids: &Solids, nearby: &mut Nearby, start: &Mover, wish: Vec3, steps: u32) -> Vec3 {
    let mut mover = start.clone();
    for _ in 0..steps {
        mover.walk(solids, nearby, wish);
    }
    mover.feet
}

/// Two steep faces carry the hero together. One of them may lean over him: that must not nail him to the spot.
#[test]
fn a_hero_between_a_bank_and_a_leaning_trunk_can_run_along_them() {
    let steep = 60.0_f32.to_radians().tan();
    let foot = vec3(2.0, -2.0 * steep, 0.0);
    let mut nearby = Nearby::default();
    let mut caught = Vec::new();
    for lean in [-1.0_f32, 0.0, 0.1, 0.5, 1.0, 2.0] {
        // The bank and the trunk leave a level passage.
        let top = foot + vec3(-lean.to_radians().tan(), 1.0, 0.0) * 12.0;
        let solids = shaped(|x, _| -x * steep, vec![Capsule::new(foot - Vec3::Y, top, 0.8)]);
        let start = dropped(&solids, &mut nearby, vec3(0.4, 2.5, 0.0));
        assert!(start.ground.is_some(), "nothing carries the hero: {start:?}");
        for heading in [Vec3::Z, Vec3::NEG_Z] {
            let covered = walked(&solids, &mut nearby, &start, heading * 6.0, 60).distance(start.feet);
            if covered < 5.0 {
                caught.push((lean, heading, covered));
            }
        }
    }
    assert!(caught.is_empty(), "lean, heading and metres in one second: {caught:?}");
}

/// Four places in tiles where a hero who only runs was caught, between a trunk and a bank. Brute force finds a straight way
/// of 1 m there that keeps 9.9 mm of the skin of 10 mm free: its heading in degrees is given.
#[test]
fn a_hero_leaves_where_a_straight_way_is_open() {
    let mut nearby = Nearby::default();
    let mut caught = Vec::new();
    for (seed, feet, degrees) in [
        (5007, vec3(19.363516, 6.103193, -4.6585474), 115.0),
        (5005, vec3(18.586367, 5.4554143, 3.250585), 247.5),
        // Here two triangles of the bank and the trunk touch him.
        (5005, vec3(18.48368, 5.365153, 3.0541742), 237.5),
        (5077, vec3(16.8363, 5.9282, -23.6612), 77.5),
    ] {
        let solids = known_tile(seed, Vec3::ZERO);
        let mut start = Mover::at(HERO, feet);
        for _ in 0..30 {
            start.walk(&solids, &mut nearby, Vec3::ZERO);
        }
        assert!(
            start.ground.is_some() && start.feet.distance(feet) < 0.05,
            "tile {seed} is not the one where {feet} was found: {start:?}"
        );
        let heading = direction(degrees);
        let covered = (walked(&solids, &mut nearby, &start, heading * 6.0, 60) - start.feet).dot(heading);
        if covered < 0.8 {
            caught.push((seed, feet, covered));
        }
    }
    assert!(caught.is_empty(), "tile, place and metres in one second: {caught:?}");
}

/// Banks of 51 to 80 degrees and trunks that lean away from the hero or over him, thin and thick, along the grid and not.
#[test]
fn every_passage_between_a_bank_and_a_trunk_is_open() {
    let mut nearby = Nearby::default();
    let (mut stood, mut caught) = (0, Vec::new());
    for bank in [51.0_f32, 60.0, 70.0, 80.0] {
        for lean in [-1.0_f32, 0.0, 0.01, 0.1, 1.0, 5.0, 20.0] {
            for radius in [0.3, 0.8, 2.0] {
                for out in [Vec3::X, vec3(0.8, 0.0, 0.6)] {
                    let steep = bank.to_radians().tan();
                    let foot = (out - Vec3::Y * steep) * (1.2 + radius);
                    let axis = Vec3::Y - out * lean.to_radians().tan();
                    let trunk = Capsule::new(foot - Vec3::Y * 3.0, foot + axis * 14.0, radius);
                    let solids = shaped(|x, z| -vec3(x, 0.0, z).dot(out) * steep, vec![trunk]);
                    let start = dropped(&solids, &mut nearby, out * 0.3 + Vec3::Y * 2.5);
                    if start.ground.is_none() {
                        // Slid past the trunk.
                        continue;
                    }
                    stood += 1;
                    for heading in [across(out), -across(out)] {
                        let covered = walked(&solids, &mut nearby, &start, heading * 6.0, 60).distance(start.feet);
                        if covered < 2.0 {
                            caught.push((bank, lean, radius, heading, covered));
                        }
                    }
                }
            }
        }
    }
    assert!(stood >= 144, "only {stood} heroes stood in a passage");
    assert!(
        caught.is_empty(),
        "{} of {} ways out of {stood} passages are closed: {caught:?}",
        caught.len(),
        2 * stood
    );
}

/// On foot he gets out of a fork to the front and to the back.
#[test]
fn a_hero_walks_out_of_a_fork() {
    let mut nearby = Nearby::default();
    let mut rng = plain(8);
    let mut caught = Vec::new();
    for run in 0..100 {
        // Two trunks that lean apart, both steeper than the limit.
        let fork = Vec3::Y * 3.0;
        let (side, tilt) = (rng.heading(), rng.range(1.4, 3.0));
        let arms =
            [side, -side].map(|out| Capsule::new(fork, fork + (out + Vec3::Y * tilt) * 4.0, rng.range(0.3, 0.8)));
        let solids = shaped(|_, _| 0.0, arms.to_vec());
        let start = dropped(&solids, &mut nearby, fork + Vec3::Y * 6.0 + side * rng.range(-0.3, 0.3));
        assert!(
            start.feet.y > 3.0 && start.ground.is_some(),
            "slipped through the fork: {start:?}"
        );
        for heading in [across(side), -across(side)] {
            let covered = (walked(&solids, &mut nearby, &start, heading * 6.0, 30) - start.feet).dot(heading);
            if covered < 1.0 {
                caught.push((run, heading, covered));
            }
        }
    }
    assert!(
        caught.is_empty(),
        "fork, heading and metres in half a second: {caught:?}"
    );
}

/// Rolling hills of 3 m, at most 25 degrees steep, without a single obstacle. Nothing may stop a runner there. Six different
/// triangles meet at a sample of the terrain.
#[test]
fn a_hero_who_runs_over_open_hills_never_stops_dead() {
    let hills = |x: f32, z: f32| 3.0 * (x * TAU / 40.0).sin() * (z * TAU / 50.0).sin();
    let solids = shaped(hills, Vec::new());
    let mut nearby = Nearby::default();
    let mut rng = plain(1);
    let mut caught = Vec::new();
    for run in 0..200 {
        let heading = rng.heading();
        let place = across(heading) * rng.range(-15.0, 15.0) - heading * 20.0;
        let start = dropped(&solids, &mut nearby, place.with_y(3.1));
        let covered = (walked(&solids, &mut nearby, &start, heading * 6.0, 360) - start.feet).dot(heading);
        if covered < 30.0 {
            caught.push((run, heading, covered));
        }
    }
    assert!(caught.is_empty(), "run, heading and metres of 36: {caught:?}");
}

/// A number from 0 to 1 that belongs to a sample of the terrain.
fn grain(seed: u64, x: f32, z: f32) -> f32 {
    let (x, z) = ((x * 2.0) as i64 as u64, (z * 2.0) as i64 as u64);
    plain(seed ^ x.wrapping_mul(0xA24B_AED4_963E_E407) ^ z.wrapping_mul(0x9FB2_1C65_1E98_DF25)).unit()
}

/// The sharp edge of a ridge at every whole number.
fn tooth(place: f32) -> f32 {
    (place.rem_euclid(1.0) - 0.5).abs()
}

/// Terrain of some shape, stretched until its steepest triangle has a slope of `degrees`.
fn stretched(shape: fn(f32, f32) -> f32, degrees: f32) -> Solids {
    let ups = shaped(shape, Vec::new());
    let ups = ups.terrain().triangles().filter_map(|triangle| triangle.normal());
    let steepest = ups.map(|normal| normal.y.abs()).fold(1.0, f32::min).acos();
    let factor = degrees.to_radians().tan() / steepest.tan();
    shaped(|x, z| factor * shape(x, z), Vec::new())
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
    let mut rng = plain(2);
    for (name, shape) in shapes {
        for degrees in [1.0, 20.0, 49.95] {
            let solids = stretched(shape, degrees);
            for run in 0..40 {
                let speed = rng.range(1.0, 8.0);
                let mut heading = rng.heading();
                if run % 2 == 1 {
                    // Almost along the grid, so that he crosses one sample after the other.
                    let grid = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][rng.below(4)];
                    heading = (grid + heading * 0.1).normalize();
                }
                let start = across(heading) * rng.range(-15.0, 15.0) - heading * 20.0;
                let above = solids.terrain().root_aabb().maxs.y + 0.1;
                let mut mover = dropped(&solids, &mut nearby, start.with_y(above));
                // Forty metres in pieces of half a second.
                for _ in 0..(80.0 / speed) as u32 {
                    let before = mover.feet;
                    for _ in 0..30 {
                        mover.walk(&solids, &mut nearby, heading * speed);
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

/// The gap between the trunks is a tenth of a millimetre wider than the hero with his skin. Far from the origin, where the
/// places of the trunks are rounded, it has to be a little more.
#[test]
fn the_hero_passes_a_gap_as_wide_as_himself() {
    let mut nearby = Nearby::default();
    let mut rng = plain(3);
    let places = [(Vec3::ZERO, 1e-4), (vec3(139.7, 0.0, -139.7), 2e-4)];
    for (run, (place, spare)) in (0..100).flat_map(|run| places.map(|place| (run, place))) {
        let gap = 2.0 * (HERO.radius + HERO.skin) + spare;
        let heading = rng.heading();
        let side = across(heading);
        let axis = Vec3::Y + heading * rng.range(-0.2, 0.2);
        let trunks = [side, -side].map(|out| {
            let radius = rng.range(0.3, 2.0);
            let foot = out * (0.5 * gap + radius);
            Capsule::new(foot - axis * 3.0, foot + axis * 10.0, radius)
        });
        let slope = rng.range(-0.7, 0.7);
        let solids = shaped_at(place, |x, z| slope * vec3(x, 0.0, z).dot(heading), trunks.to_vec());
        let start = place + side * rng.range(-0.2, 0.2) - heading * 3.0;
        let mover = dropped(&solids, &mut nearby, start.with_y(5.0));
        let covered = (walked(&solids, &mut nearby, &mover, heading * 3.0, 240) - start).dot(heading);
        assert!(
            covered > 6.0,
            "run {run} at {place}: {covered:.2} m on a slope of {slope}"
        );
    }
}

/// Whoever runs against a bank or into a corner and gets nowhere stands still. Lines that carry nobody must not tempt him: he
/// would climb them a little, slide back and tremble.
#[test]
fn a_hero_who_gets_nowhere_stands_still() {
    let mut nearby = Nearby::default();
    let (mut held, mut trembling) = (0, 0);
    for seed in 5000..5008 {
        let solids = known_tile(seed, Vec3::ZERO);
        let mut hero = Runner::new(&solids, HERO, plain(seed));
        let places: Vec<Vec3> = (0..9000)
            .map(|_| {
                hero.roam(&solids, &mut nearby);
                hero.mover.feet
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

/// A hero who jumps touches the ground for one more moment. The wall that he meets in this moment must not land him again.
#[test]
fn a_wall_does_not_end_a_jump() {
    let mut nearby = Nearby::default();
    let mut rng = plain(9);
    for run in 0..200 {
        let (out, radius, lean) = (rng.heading(), rng.range(0.3, 2.0), rng.range(-0.1, 0.2));
        let trunk = [-3.0, 12.0].map(|up| (Vec3::Y - out * lean) * up - out * radius);
        let slope = rng.heading() * rng.range(0.0, 1.0);
        let solids = shaped(
            |x, z| vec3(x, 0.0, z).dot(slope),
            vec![Capsule::new(trunk[0], trunk[1], radius)],
        );
        let mut mover = dropped(&solids, &mut nearby, out * 1.5 + Vec3::Y * 3.0);
        for _ in 0..60 {
            mover.walk(&solids, &mut nearby, out * -3.0);
        }
        let start = mover.feet.y;
        mover.launch(Vec3::Y * 5.0 - out * rng.range(0.0, 3.0));
        let mut top = start;
        for _ in 0..30 {
            mover.walk(&solids, &mut nearby, Vec3::ZERO);
            let free = reference::clearance(&solids, mover.core(), HERO.radius);
            assert!(free > 0.009, "jump {run}: {free} m left");
            top = mover.feet.y.max(top);
        }
        // 1.23 m without the wall, which takes a little of it where it leans over him.
        assert!(top - start > 1.0, "jump {run}: {:.2} m high", top - start);
    }
}

/// Enemies of every size use the controller of the hero: low and wide, high and heavy, and wider than high.
#[test]
fn bodies_of_every_size_get_around_in_the_forest() {
    for (radius, height) in [(0.35, 1.8), (0.6, 1.3), (0.9, 3.0), (0.7, 0.9)] {
        let shape = Shape { radius, height, ..HERO };
        let (mut nearby, mut reached, mut missed, mut back) = (Nearby::default(), 0, 0, 0);
        for seed in 300..304 {
            let solids = tile(seed);
            let mut body = Runner::new(&solids, shape, Rng::new(seed, "size"));
            let (mut place, mut last) = (body.mover.feet, Vec3::ZERO);
            for step in 0..9000 {
                body.roam(&solids, &mut nearby);
                let way = (body.mover.feet - place).with_y(0.0);
                // Whoever trembles goes back what he has just come.
                back += u32::from(way.length() > 0.01 && last.length() > 0.01 && way.dot(last) < 0.0);
                (place, last) = (body.mover.feet, way);
                if step % 8 == 0 {
                    let free = reference::clearance(&solids, body.mover.core(), radius);
                    assert!(
                        free > 0.009,
                        "{radius} m wide in tile {seed}, step {step}: {free} m left"
                    );
                }
            }
            reached += body.reached;
            missed += body.missed;
        }
        // Nobody looks for a way around the embankment here, so every size reaches only four or five goals in ten.
        assert!(
            3 * reached > missed,
            "{radius} m wide: {reached} goals, {missed} given up"
        );
        assert!(back < 360, "{radius} m wide: went back {back} times in 36,000 steps");
    }
}

fn direction(degrees: f32) -> Vec3 {
    vec3(degrees.to_radians().cos(), 0.0, degrees.to_radians().sin())
}

/// Whether the hero gets 60 cm away within two seconds, running straight on in one of 64 directions.
fn leaves(solids: &Solids, nearby: &mut Nearby, start: &Mover) -> bool {
    (0..64).any(|turn| {
        let wish = direction(turn as f32 * 360.0 / 64.0) * 6.0;
        let mut mover = start.clone();
        (0..120).any(|_| {
            mover.walk(solids, nearby, wish);
            mover.feet.distance(start.feet) > 0.6
        })
    })
}

/// Looks for a straight way of 60 cm below the slope limit, on which the capsule keeps 9.9 mm of its skin free and the hero
/// can stand everywhere. Returns its direction in degrees and its slope.
fn way_out(solids: &Solids, nearby: &mut Nearby, feet: Vec3) -> Option<(f32, f32)> {
    let directions = (0..72).map(|n| n as f32 * 5.0);
    let mut ways = directions.flat_map(|degrees| (-23..=23).map(move |n| (degrees, n as f32 * 0.05)));
    ways.find(|(degrees, slope)| {
        let way = (direction(*degrees) + Vec3::Y * *slope).normalize() * 0.6;
        (1..=30).all(|n| {
            let place = feet + way * (n as f32 / 30.0);
            let mut mover = Mover::at(HERO, place);
            mover.ground = Some(Ground {
                normal: Vec3::Y,
                capsule: None,
            });
            reference::clearance(solids, mover.core(), HERO.radius) > f64::from(HERO.skin) - 1e-4 && {
                mover.walk(solids, nearby, Vec3::ZERO);
                mover.ground.is_some() && mover.feet.distance(place) < 0.02
            }
        })
    })
}

/// Steep and rough ground full of leaning trunks, roots and low branches: more corners than in any tile.
fn thicket(seed: u64) -> (Solids, Rng) {
    let mut rng = plain(seed);
    let (steep, along, rough) = (rng.range(0.0, 1.8), rng.heading(), rng.range(0.0, 0.5));
    let shape = rng.below(3);
    let height = |x: f32, z: f32| {
        let place = vec3(x, 0.0, z).dot(along);
        // A slope, the foot of one, or a ravine.
        [place, place.max(0.0), place.abs()][shape] * steep + rough * grain(seed, x, z)
    };
    let capsules = (0..6 + rng.below(20)).map(|_| {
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
    let capsules = capsules.collect();
    (shaped(height, capsules), rng)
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
    fn look(&mut self, solids: &Solids, nearby: &mut Nearby, hero: &Mover, name: &str) {
        self.places += 1;
        if hero.ground.is_none() {
            self.missed
                .push(format!("{name}: neither stands nor falls at {}", hero.feet));
        } else if !leaves(solids, nearby, hero) {
            self.holes += 1;
            if let Some((degrees, slope)) = way_out(solids, nearby, hero.feet) {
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
            let (solids, mut rng) = thicket(seed);
            for _ in 0..40 {
                let place = vec3(rng.range(-4.0, 4.0), 0.0, rng.range(-4.0, 4.0));
                let ground = solids.ground(place.x, place.z);
                let mut hero = Mover::at(HERO, place.with_y(ground + rng.range(1.0, 9.0)));
                let wish = rng.heading() * rng.range(0.0, 6.0);
                if reference::clearance(&solids, hero.core(), HERO.radius) < f64::from(HERO.skin)
                    || reference::height_above_terrain(&solids, hero.feet) < 0.0
                {
                    continue;
                }
                for step in 0..600 {
                    hero.walk(&solids, &mut nearby, if step < 240 { wish } else { Vec3::ZERO });
                }
                // Out of the thicket nothing holds him, and down a steep slope he slides on and on.
                if hero.feet.with_y(0.0).length() < 12.0 && hero.velocity.length() < 0.5 {
                    self.look(&solids, &mut nearby, &hero, &format!("thicket {seed}"));
                }
            }
        }
    }

    /// Heroes who run through tiles and do not get on for half a second.
    fn in_tiles(&mut self, seeds: Range<u64>, steps: u32) {
        let mut nearby = Nearby::default();
        for seed in seeds {
            let solids = known_tile(seed, Vec3::ZERO);
            let mut hero = Runner::new(&solids, HERO, plain(seed));
            let (mut since, mut place) = (0, Vec3::ZERO);
            for step in 0..steps {
                hero.roam(&solids, &mut nearby);
                if hero.mover.feet.distance(place) > 0.25 {
                    (since, place) = (step, hero.mover.feet);
                } else if step == since + 30 {
                    self.look(&solids, &mut nearby, &hero.mover, &format!("tile {seed}, step {step}"));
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
