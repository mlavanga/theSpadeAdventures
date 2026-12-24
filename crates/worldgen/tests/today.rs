//! The map of the game and everything that follows from it, to the bit. A saved game knows where its hero stands, so nobody may move
//! the ground, a place or a platform by accident.

use glam::{Vec2, vec2, vec3};
use ts_core::MAP;
use ts_routes::Routes;
use ts_worldgen::{Land, Look, WorldData};

/// A number that changes with every bit that goes into it.
struct Print(u64);

impl Print {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bits(&mut self, bits: u64) {
        self.0 = (self.0 ^ bits).wrapping_mul(0x0100_0000_01b3);
    }

    fn add(&mut self, numbers: impl IntoIterator<Item = f32>) {
        numbers
            .into_iter()
            .for_each(|number| self.bits(u64::from(number.to_bits())));
    }

    fn spot(&mut self, spot: Option<Vec2>) {
        self.add(spot.map_or([f32::MAX; 2], |spot| spot.to_array()));
    }
}

/// Seed, size and places. Whoever changes them has to raise `ts_core::MAP`, so that a hero of the old map wakes at an altar.
fn map(data: &WorldData) -> u64 {
    let mut print = Print::new();
    print.bits(data.seed);
    print.add([data.side]);
    for place in &data.places {
        place.name.bytes().for_each(|letter| print.bits(u64::from(letter)));
        print.add([place.at.0, place.at.1, place.radius]);
    }
    print.0
}

/// Every sample of the ground.
fn ground(land: &Land) -> u64 {
    let mut print = Print::new();
    let half = 0.5 * land.side();
    for index in 0..land.samples * land.samples {
        let at = vec2((index % land.samples) as f32, (index / land.samples) as f32) - half;
        print.add([land.height(at.x, at.y)]);
    }
    print.0
}

/// Where altars, seeds and pools are.
fn places(land: &Land) -> u64 {
    let mut print = Print::new();
    for site in &land.sites {
        [Some(site.stop), site.altar, site.seed, site.spot]
            .into_iter()
            .for_each(|spot| print.spot(spot));
    }
    for pool in &land.pools {
        print.add([pool.center.x, pool.center.y, pool.radius, pool.level]);
    }
    print.0
}

/// What the land answers to whoever plants something on it. Nobody asks for distances of more than a few metres. Which look prevails where
/// belongs to the map, its colours and its numbers of trees do not: `flora.ron` may change without touching a saved game.
fn answers(land: &Land) -> u64 {
    let number = |look: &Look| land.data.looks.values().position(|other| std::ptr::eq(other, look));
    let number = |look: &Look| number(look).expect("a look of this land") as f32;
    let mut print = Print::new();
    let side = (land.side() / 0.7) as usize;
    for index in 0..side * side {
        let at = vec2((index % side) as f32, (index / side) as f32) * 0.7 - 0.5 * land.side();
        print.add([land.outside(at), land.room(at).min(8.0), land.shore(at).min(8.0)]);
        print.add([number(land.look(at))]);
        // How much of the looks there is, with two numbers for each that no other one has.
        let mixture = land.blend(at, |look| vec3(number(look), number(look) * number(look), 0.0));
        print.add([mixture.x, mixture.y]);
    }
    print.0
}

/// Platforms, vines and ladders.
fn ways(land: &Land) -> u64 {
    let mut print = Print::new();
    let routes = Routes::plan(land);
    for stop in &routes.stops {
        print.add(stop.foot.to_array().into_iter().chain(stop.center.to_array()));
        print.add([stop.trunk, stop.radius]);
    }
    for swing in &routes.swings {
        swing.stops.iter().for_each(|stop| print.bits(*stop as u64));
        print.add(swing.anchor.to_array().into_iter().chain(swing.along.to_array()));
        print.add([swing.length, swing.half]);
    }
    for ladder in &routes.ladders {
        print.bits(ladder.stop as u64);
        print.add(ladder.anchor.to_array().into_iter().chain(ladder.out.to_array()));
        print.add([ladder.length]);
    }
    print.0
}

/// If this fails, the map has changed. Did you want that? Then raise `ts_core::MAP`, so that a hero who was saved on the old map wakes at an
/// altar instead of inside a trunk, and write the numbers that this test prints over the old ones.
#[test]
fn the_map_of_the_game_is_the_same_to_the_bit() {
    let land = Land::new(WorldData::of_the_game());
    let known = [
        ("seed, size and names of places", 0xd4b3_1a8b_6f37_97bb, map(&land.data)),
        ("height of the ground", 0xff77_b863_19c7_fa89, ground(&land)),
        ("altars, seeds and pools", 0x2d4c_23a3_36dd_c078, places(&land)),
        (
            "borders of the looks, room and shores",
            0xb4d2_54ca_3f5c_17b9,
            answers(&land),
        ),
        ("platforms, vines and ladders", 0x69f9_40dc_dd05_4e7e, ways(&land)),
    ];
    let changed = known.iter().filter(|(_, known, now)| known != now);
    let changed: Vec<String> = changed
        .map(|(what, known, now)| format!("{what}: {known:#018x} is now {now:#018x}"))
        .collect();
    assert!(
        changed.is_empty() && MAP == 1,
        "the map number {MAP} is not the one that saved games of number 1 know. Changed:\n{}",
        changed.join("\n"),
    );
}

#[test]
fn a_saved_game_does_not_mind_other_colours() {
    let mut data = WorldData::of_the_game();
    for look in data.looks.values_mut() {
        look.light *= 0.9;
        look.trees *= 1.1;
    }
    let other = Land::new(data);
    assert_eq!(answers(&other), answers(&Land::new(WorldData::of_the_game())));
}
