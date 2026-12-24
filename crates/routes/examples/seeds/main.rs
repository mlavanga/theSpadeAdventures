//! Looks for a seed for the large map: `cargo run -p ts_routes --example seeds -- [how many] [first seed] [map.ron] [ways]`.
//!
//! By default it tries 50 seeds, from the one of the map on, in about a minute. For each of them it lays out the ground and the ways, plants the
//! forest, and prints the worst that it found for every rule. Then it says where rules are broken and which place is nearest to that, and at the
//! end which seeds keep them all. If none does, the place that is named most often is the one to move by 5 to 10 m. `ways` leaves the forest
//! out and takes a few seconds.
//!
//! The map is read from its file while the program runs, so nobody has to compile anything after a change to it.

mod forest;

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use glam::Vec2;
use ts_routes::{Routes, Rule};
use ts_worldgen::{Land, WorldData};

/// Half of this laptop, because others work on it as well.
const THREADS: usize = 4;

struct Wishes {
    data: WorldData,
    count: u64,
    first: u64,
    with_forest: bool,
}

impl Wishes {
    fn read() -> Result<Self, Box<dyn Error>> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // Until the large map is the one of the game.
        let maps = ["crates/worldgen/large.ron", "assets/data/world.ron"].map(|map| root.join(map));
        let mut map: Option<PathBuf> = maps.into_iter().find(|map| map.exists());
        let (mut numbers, mut with_forest) = (Vec::new(), true);
        for word in std::env::args().skip(1) {
            match word.as_str() {
                "ways" => with_forest = false,
                file if file.ends_with(".ron") => map = Some(file.into()),
                number => {
                    let number = number.parse();
                    numbers.push(number.map_err(|_| format!("{word}? Give [how many] [first seed] [map.ron] [ways]"))?);
                }
            }
        }
        let map = map.ok_or("there is no map")?;
        println!("{}", map.display());
        let flora = std::fs::read_to_string(root.join("assets/data/flora.ron"))?;
        let data = WorldData::read(&std::fs::read_to_string(map)?, &flora)?;
        Ok(Self {
            count: numbers.first().copied().unwrap_or(50),
            first: numbers.get(1).copied().unwrap_or(data.seed),
            data,
            with_forest,
        })
    }
}

/// What one seed brings.
struct Trial {
    seed: u64,
    counts: [usize; 3],
    rules: Vec<Rule>,
    /// Milliseconds for the ground and for the ways.
    times: [f32; 2],
}

fn try_out(wishes: &Wishes, seed: u64) -> Trial {
    let data = WorldData {
        seed,
        ..wishes.data.clone()
    };
    let began = Instant::now();
    let land = Land::new(data.clone());
    let ground = began.elapsed().as_secs_f32() * 1000.0;
    let routes = Routes::plan(&land);
    let ways = began.elapsed().as_secs_f32() * 1000.0 - ground;
    let mut rules = routes.rules(&land);
    if wishes.with_forest {
        rules.extend(forest::rules(data));
    }
    Trial {
        seed,
        counts: [routes.stops.len(), routes.swings.len(), routes.ladders.len()],
        rules,
        times: [ground, ways],
    }
}

/// Number in the list of places, and name, of the one that is nearest.
fn nearest(data: &WorldData, at: Vec2) -> String {
    let places = data.places.iter().enumerate();
    let nearest = places.min_by(|(_, a), (_, b)| a.center().distance(at).total_cmp(&b.center().distance(at)));
    nearest.map_or(String::new(), |(index, place)| {
        let role = format!("{:?}", place.role);
        let name = if place.name.is_empty() { &role } else { &place.name };
        format!("{} {name}", index + 1)
    })
}

fn width(rule: &Rule) -> usize {
    rule.name.len().max(7)
}

fn print_table(trials: &[Trial]) {
    let Some(first) = trials.first() else { return };
    print!(
        "{:>10} {:>5} {:>5} {:>7} {:>4}",
        "seed", "stops", "vines", "ladders", "ms"
    );
    first
        .rules
        .iter()
        .for_each(|rule| print!("  {:>width$}", rule.name, width = width(rule)));
    print!("\n{:>10} {:>5} {:>5} {:>7} {:>4}", "", "", "", "", "");
    for rule in &first.rules {
        let limits = match rule.limits {
            (low, f32::INFINITY) => format!(">= {low}"),
            (low, high) if low == high => format!("{low}"),
            (low, high) => format!("{low}-{high}"),
        };
        print!("  {limits:>width$}", width = width(rule));
    }
    println!();
    for trial in trials {
        let [stops, swings, ladders] = trial.counts;
        print!(
            "{:>10} {stops:>5} {swings:>5} {ladders:>7} {:>4.0}",
            trial.seed, trial.times[1]
        );
        for rule in &trial.rules {
            let mark = if rule.holds() { "" } else { "!" };
            // Beyond some metres nobody measures.
            let worst = rule.worst.filter(|(value, _)| *value < 1000.0);
            let worst = worst.map_or("-".into(), |(value, _)| format!("{mark}{value:.2}"));
            print!("  {worst:>width$}", width = width(rule));
        }
        println!();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let wishes = Wishes::read()?;
    let Wishes { data, count, first, .. } = &wishes;
    println!(
        "{} m, {} places. A ! marks what is broken.\n",
        data.side,
        data.places.len()
    );
    let began = Instant::now();
    let next = AtomicU64::new(0);
    let mut trials: Vec<Trial> = std::thread::scope(|scope| {
        let work = || {
            let seeds = std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|index| index < count));
            seeds
                .map(|index| try_out(&wishes, first + index))
                .collect::<Vec<Trial>>()
        };
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        let trials = threads
            .into_iter()
            .map(|thread| thread.join().expect("a seed that makes no forest"));
        trials.flatten().collect()
    });
    let took = began.elapsed().as_secs_f32();
    trials.sort_by_key(|trial| trial.seed);
    print_table(&trials);

    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    for trial in &trials {
        for rule in trial.rules.iter().filter(|rule| !rule.holds()) {
            let Some((value, at)) = rule.worst else { continue };
            let place = nearest(data, at);
            if named.is_empty() {
                println!();
            }
            println!(
                "{}: {}: {value:.2} at ({:.0}, {:.0}), near {place}",
                trial.seed, rule.name, at.x, at.y
            );
            *named.entry(place).or_default() += 1;
        }
    }
    let mut named: Vec<(String, usize)> = named.into_iter().collect();
    named.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (place, times) in named {
        println!("{times} times near {place}");
    }
    let good = trials.iter().filter(|trial| trial.rules.iter().all(Rule::holds));
    let good: Vec<String> = good.map(|trial| trial.seed.to_string()).collect();
    println!("\n{} of {count} seeds keep all rules: {}", good.len(), good.join(", "));
    let fastest = |which: usize| trials.iter().map(|trial| trial.times[which]).fold(f32::MAX, f32::min);
    println!(
        "{took:.0} s with {THREADS} threads. At best the ground of a seed took {:.0} ms and its ways {:.1} ms (indicative).",
        fastest(0),
        fastest(1)
    );
    Ok(())
}
