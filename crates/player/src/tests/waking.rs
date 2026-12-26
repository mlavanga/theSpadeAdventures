//! A game that was saved on another map: the hero wakes at an altar of this one, and not in the middle of a tree.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use ron::Value;
use serde::de::DeserializeOwned;
use ts_collision::Shape;
use ts_contracts::Landmark;
use ts_core::{Errand, MAP};

use super::chase::looks_past;
use super::*;

/// A slope, so that nobody stands at a height that he has guessed.
fn on(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 4.0 + 0.03 * x - 0.02 * z, z)
}

/// The altar in the heart of the Tana. Another one lies in the same part of the forest, farther from its middle.
fn altar_of_the_tana() -> Vec3 {
    on(-107.0, -48.0)
}

/// Another forest than that of the base version. Its three parts have names that the old one knows, too, and altars in them. Around every
/// altar stand six stones.
fn forest(trunks: Vec<Capsule>) -> Realm {
    let altars = vec![on(8.0, 118.0), on(-90.0, -95.0), altar_of_the_tana(), on(120.0, 10.0)];
    let stones = altars.iter().flat_map(|altar| {
        (0..6).map(move |stone| {
            let foot = *altar + Quat::from_rotation_y(TAU * stone as f32 / 6.0) * Vec3::X * 2.2;
            Capsule::new(foot - Vec3::Y, foot + Vec3::Y * 0.9, 0.26)
        })
    });
    let solids = Solids::new(400.0, 201, |x, z| on(x, z).y, stones.chain(trunks).collect(), vec![]);
    let part = |name, center, radius| Landmark { name, center, radius };
    let landmarks = vec![
        part("luogo-villaggio", on(0.0, 120.0), 105.0),
        part("luogo-fangaia", on(110.0, 0.0), 120.0),
        part("luogo-tana", on(-110.0, -55.0), 105.0),
    ];
    let places = Places {
        start: on(0.0, 125.0),
        start_yaw: 0.7,
        heart: on(0.0, 0.0),
        altars,
        landmarks,
        ..default()
    };
    Realm { solids, places }
}

/// The game of version 2 that `ts_save` keeps as a sample, with what its step to version 3 adds.
fn old_game() -> Progress {
    let sample = include_str!("../../../save/samples/v2/save.json");
    let file: BTreeMap<String, Value> = ron::from_str(sample).unwrap();
    let content: BTreeMap<String, Value> = file["content"].clone().into_rust().unwrap();
    fn read<T: DeserializeOwned>(content: &BTreeMap<String, Value>, name: &str) -> T {
        let value = content[name].clone().into_rust();
        value.unwrap_or_else(|error| panic!("{name}: {error}"))
    }
    let content = &content;
    let game = Progress {
        weapon: read(content, "weapon"),
        level: read(content, "level"),
        experience: read(content, "experience"),
        life: read(content, "life"),
        energy: read(content, "energy"),
        place: Some(read(content, "place")),
        altar: Some(read(content, "altar")),
        seeds_found: read(content, "seeds_found"),
        places_found: read(content, "places_found"),
        is_won: read(content, "is_won"),
        enemies_defeated: read(content, "enemies_defeated"),
        errands: vec![Errand {
            name: "passi".into(),
            step: Errand::DONE,
            count: 0,
        }],
        sap: 3,
        // The map of the base version is number 1. As long as this program still has that one, any other number will do.
        map: if MAP == 1 { 0 } else { 1 },
        seconds_played: read(content, "seconds_played"),
        ..Progress::new(HeroId::Iara, Difficulty::Medio, read(content, "seed"))
    };
    assert_eq!(read::<String>(content, "hero"), game.hero.key());
    assert_eq!(read::<String>(content, "difficulty"), game.difficulty.key());
    game
}

fn wake(realm: Realm, game: Progress) -> Play {
    Play::go_on(realm, Vines::default(), game)
}

fn game(play: &Play) -> Progress {
    play.0.world().resource::<Game>().0.clone()
}

/// He stands on the ground, touches nothing, and nothing pushes him away.
fn assert_stands_free(play: &mut Play) {
    let feet = play.feet();
    play.steps(60);
    assert!(play.is_on_ground(), "in the air at {feet}");
    assert!(
        play.feet().distance(feet) < 0.01,
        "slides from {feet} to {}",
        play.feet()
    );
    let solids = &play.0.world().resource::<Realm>().solids;
    let ground = solids.ground(feet.x, feet.z);
    assert!((feet.y - ground).abs() < 0.05, "{} m above the ground", feet.y - ground);
    for solid in solids.capsules_in(feet - Vec3::ONE * 4.0, feet + Vec3::ONE * 4.0) {
        let gap = flat(solid.segment.a - feet).length() - solid.radius - Shape::HERO.radius;
        assert!(gap > 0.05, "{gap} m between him and what stands at {}", solid.segment.a);
    }
}

#[test]
fn an_old_game_wakes_at_the_altar_of_the_part_that_was_found_last() {
    let old = old_game();
    assert_eq!(old.places_found.last().map(String::as_str), Some("luogo-tana"));
    let mut play = wake(forest(vec![]), old.clone());
    let altar = altar_of_the_tana();
    // Before the first second is over: then the game knows where he stands.
    let now = game(&play);
    assert!(play.feet().distance(altar) < 0.1, "{} instead of {altar}", play.feet());
    assert_stands_free(&mut play);
    let (life, energy, armed) = (play.hero::<Life>(), play.hero::<Energy>(), play.hero::<Hero>());
    assert_eq!((life.share(), energy.now), (1.0, energy.full), "rested");
    assert_eq!((armed.id, armed.held), (HeroId::Iara, 1));
    assert!(
        looks_past(&mut play, on(0.0, 0.0)) < 1.0,
        "looks to the heart of the forest"
    );

    // Only where he is has changed. All that he has done and found stays.
    assert!(
        now.place
            .is_some_and(|place| Vec3::from_array(place).distance(altar) < 0.01)
    );
    let expected = Progress {
        place: now.place,
        altar: now.place,
        life: 1.0,
        energy: 1.0,
        map: MAP,
        seconds_played: now.seconds_played,
        ..old.clone()
    };
    assert_eq!(now, expected);
    assert!(now.seconds_played >= old.seconds_played);

    // After a defeat he gets up right there, too, and the kept game goes on there without being moved again.
    play.0.world_mut().write_message(Respawn);
    play.steps(20);
    assert!(play.feet().distance(altar) < 0.1, "gets up at {}", play.feet());
    play.0.world_mut().write_message(Keep);
    play.steps(1);
    let kept = game(&play);
    let mut again = wake(forest(vec![]), Progress { life: 0.5, ..kept });
    assert!(again.feet().distance(altar) < 0.1, "goes on at {}", again.feet());
    assert!((again.hero::<Life>().share() - 0.5).abs() < 0.01, "as hurt as he was");
}

/// Names that this forest does not know count for nothing.
#[test]
fn the_last_part_that_this_forest_knows_counts() {
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    for (found, altar) in [
        (&["luogo-tana", "luogo-villaggio"][..], Some(on(8.0, 118.0))),
        (&["luogo-tana", "luogo-fangaia", "altrove"], Some(on(120.0, 10.0))),
        (&["altrove"], None),
        (&[], None),
    ] {
        let old = Progress {
            places_found: names(found),
            ..old_game()
        };
        let mut play = wake(forest(vec![]), old);
        // Whoever has found none of them wakes in the village, where a new game begins.
        let place = altar.unwrap_or(on(0.0, 125.0));
        let now = game(&play);
        assert!(play.feet().distance(place) < 0.1, "{found:?}: at {}", play.feet());
        assert_stands_free(&mut play);
        let kept = now.place.map(Vec3::from_array);
        assert_eq!(kept.is_some(), altar.is_some(), "{found:?}");
        assert!(kept.unwrap_or(place).distance(place) < 0.01, "{found:?}: {kept:?}");
        assert_eq!((now.altar, now.map, now.life), (now.place, MAP, 1.0), "{found:?}");
        assert_eq!(play.hero::<Life>().share(), 1.0, "{found:?}");
    }
}

/// Whatever a later forest puts there, he does not wake inside of it.
#[test]
fn he_stands_beside_what_is_in_the_middle_of_an_altar() {
    let altar = altar_of_the_tana();
    let trunk = Capsule::new(altar - Vec3::Y * 2.0, altar + Vec3::Y * 20.0, 0.9);
    let mut play = wake(forest(vec![trunk]), old_game());
    assert_stands_free(&mut play);
    let apart = flat(play.feet() - altar).length();
    assert!((1.2..4.5).contains(&apart), "{apart} m from the middle of the altar");
    let place = game(&play).altar.map(Vec3::from_array);
    assert!(
        place.is_some_and(|place| place.distance(play.feet()) < 0.1),
        "{place:?}"
    );
}
