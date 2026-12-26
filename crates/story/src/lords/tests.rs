//! The words about the lords without a window: arenas far away from the village, and a hero who is put near them.

use ts_contracts::{AppState, MainAction, Phase, Vines};
use ts_core::{Difficulty, EnemyKind, HeroId};

use super::*;
use crate::tests::Test;

/// Metres from the middle of an arena to its edge.
const RADIUS: f32 = 18.0;

/// The course with the arenas of all lords, far away from the village and from each other.
fn with_arenas(realm: &mut Realm, _: &mut Vines) {
    for (bit, lord) in lords().each.iter().enumerate() {
        let center = Vec3::new(500.0 * (bit as f32 + 1.0), 0.0, 0.0);
        let mut place = realm.places.landmarks[0].clone();
        (place.name, place.center, place.radius) = (lord.arena, center, RADIUS);
        realm.places.landmarks.push(place);
    }
}

/// A game in which the hero is past the first lesson.
fn on_the_way() -> Progress {
    let mut game = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    game.place = Some([0.0; 3]);
    game.seconds_played = 600.0;
    ts_quests::begin(&mut game);
    ts_quests::happen(&mut game, ts_quests::Event::Left);
    game
}

fn bosses() -> Vec<EnemyKind> {
    EnemyKind::ALL.iter().copied().filter(|kind| kind.is_boss()).collect()
}

impl Test {
    /// Stands so many metres before the edge of an arena.
    fn near_arena(&mut self, bit: usize, edge: f32) {
        let arenas = self.places().landmarks;
        let arena = arenas.iter().find(|place| place.name == lords().each[bit].arena);
        self.stand(arena.unwrap().center + Vec3::Z * (RADIUS + edge));
    }

    /// The lord with this bit falls, as `ts_enemies` writes it down.
    fn beat(&mut self, bit: usize) {
        self.0.world_mut().resource_mut::<Game>().0.beat(bosses()[bit]);
    }

    /// The lines that nobody has looked at yet.
    fn lines(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.0.world_mut().resource_mut::<crate::tests::Heard>().banners)
    }
}

#[test]
fn whoever_comes_near_an_arena_for_the_first_time_is_warned() {
    let mut test = Test::at(on_the_way(), with_arenas);
    let told = lords();
    for (bit, lord) in told.each.iter().enumerate() {
        test.near_arena(bit, told.near + 5.0);
        test.play(1.0);
        assert_eq!(test.lines(), [""; 0], "that is too far away");
        test.near_arena(bit, told.near - 2.0);
        assert_eq!(test.lines(), lord.before[..1]);
        test.play(told.apart - 0.5);
        assert_eq!(test.lines(), [""; 0], "one after the other");
        test.play(told.apart * lord.before.len() as f32);
        assert_eq!(test.lines(), lord.before[1..]);
        test.play(30.0);
        // He looks around, goes away and comes back.
        test.near_arena(bit, told.near + 50.0);
        test.near_arena(bit, told.near - 2.0);
        test.play(30.0);
        assert_eq!(test.lines(), [""; 0], "once is enough");
    }
}

/// From the first metre to the edge without a stop, and nothing is left to be said when the fight begins.
#[test]
fn whoever_runs_straight_in_hears_every_word() {
    let told = lords();
    for (bit, lord) in told.each.iter().enumerate() {
        // On foot and over the vines: metres per second. `stand` takes a tenth of a second.
        for swift in [6.0, 8.0] {
            let mut test = Test::at(on_the_way(), with_arenas);
            let mut edge = told.near + 10.0;
            while edge > 0.0 {
                test.near_arena(bit, edge);
                edge -= 0.1 * swift;
            }
            assert_eq!(test.lines(), lord.before);
        }
    }
}

#[test]
fn nobody_is_warned_in_a_fight_nor_of_what_he_knows() {
    let (told, bit) = (lords(), 1);
    let near = told.near - 5.0;
    let quiet = |test: &mut Test, why: &str| {
        test.near_arena(bit, near);
        test.play(15.0);
        assert_eq!(test.lines(), [""; 0], "{why}");
    };
    // Somebody hunts him, or he fights with a lord. After that there is time to read.
    let mut test = Test::at(on_the_way(), with_arenas);
    test.0.insert_resource(Hunted(Some(12.0)));
    quiet(&mut test, "hunted");
    test.0.insert_resource(Hunted(None));
    test.0.insert_resource(BossFight(Some(Entity::PLACEHOLDER)));
    quiet(&mut test, "in a fight with a lord");
    test.0.insert_resource(BossFight(None));
    test.play(0.1);
    assert_eq!(test.lines(), told.each[bit].before[..1]);
    // He turns round after the first line. The rest is there for him when he comes back.
    test.near_arena(bit, near + 100.0);
    test.play(15.0);
    assert_eq!(test.lines(), [""; 0]);
    test.near_arena(bit, near);
    assert_eq!(test.lines(), told.each[bit].before[1..2]);

    let mut test = Test::at(on_the_way(), with_arenas);
    test.near_arena(bit, told.silent - 1.0);
    test.play(15.0);
    assert_eq!(test.lines(), [""; 0], "there he has a lord to look at");
    let mut game = on_the_way();
    game.places_found.push(told.each[bit].arena.into());
    quiet(&mut Test::at(game, with_arenas), "he has been there");
    let mut game = on_the_way();
    game.beat(bosses()[bit]);
    quiet(&mut Test::at(game, with_arenas), "nobody is there any more");
    // The course of the tests of all other crates has no arena.
    let mut test = Test::new(on_the_way());
    test.play(15.0);
    assert_eq!(test.lines(), [""; 0]);
}

#[test]
fn the_forest_speaks_when_a_lord_has_fallen() {
    let told = lords();
    let mut test = Test::at(on_the_way(), with_arenas);
    for bit in [2, 0, 1] {
        let after = &told.each[bit].after;
        test.near_arena(bit, 0.0);
        test.beat(bit);
        test.play(told.pause - 0.5);
        assert_eq!(test.lines(), [""; 0], "first somebody else says that he has fallen");
        test.play(1.0);
        assert_eq!(test.lines(), after[..1]);
        test.play(told.apart * 6.0);
        let mut rest = after[1..].to_vec();
        if bit == 1 {
            rest.push(told.none_left);
        }
        assert_eq!(test.lines(), rest);
    }
    // Another day nobody speaks of it.
    let mut test = Test::at(test.game().clone(), with_arenas);
    test.play(20.0);
    assert_eq!(test.lines(), [""; 0]);
}

/// The hero is far away from the village then, and the compass leads to the next seed.
#[test]
fn with_the_first_seed_mirta_has_more_to_tell() {
    let take = |test: &mut Test, seed: u8| {
        let place = test.places().seeds[usize::from(seed)];
        test.stand(place);
        test.press(MainAction::TakeSeed(seed));
        test.play(20.0);
        let mut lines = test.lines();
        // A seed is worth much experience.
        lines.retain(|line| *line != TALE.level_up.name());
        lines
    };
    let asks = lords().mirta_asks;
    let mut test = Test::new(on_the_way());
    assert_eq!(take(&mut test, 2), ["storia-primo-seme", asks]);
    assert_eq!(take(&mut test, 0), ["storia-secondo-seme"], "once");
    // All of them have fallen already: she has only thanks for him, and he knows that.
    let mut game = on_the_way();
    game.bosses_defeated = 0b111;
    assert_eq!(take(&mut Test::new(game), 1), ["storia-primo-seme"]);
    // A new game, straight to the first seed: that ends the lesson, too.
    let mut test = Test::begin();
    test.play(12.0);
    test.lines();
    assert!(take(&mut test, 1).contains(&asks));
}

/// Then there is nothing else to do in the forest.
#[test]
fn whoever_stays_after_the_ending_is_sent_to_mirta() {
    let asks = lords().mirta_asks;
    let stay = |game: Progress| {
        let mut test = Test::new(game);
        for phase in [Phase::Won, Phase::Running] {
            test.0.world_mut().resource_mut::<NextState<Phase>>().set(phase);
            test.play(0.1);
        }
        test.lines();
        test.play(20.0);
        test.lines()
    };
    let mut game = on_the_way();
    (game.seeds_found, game.is_won) = (0b111, true);
    assert_eq!(stay(game.clone()), ["storia-grazie", asks]);
    // She has asked already.
    let mut mirta = ts_quests::Conversation::begin(&game, ts_core::PersonId::Mirta);
    while mirta.answer(&mut game, 0).is_none() {}
    assert!(ts_quests::open(&game).any(|open| open.quest.name == LORDS));
    assert_eq!(stay(game), ["storia-grazie"]);
}

/// He may have stopped before the line was said, and older games never had it.
#[test]
fn whoever_goes_on_with_a_seed_is_sent_to_mirta_until_she_has_asked() {
    let asks = lords().mirta_asks;
    let hears = |game: &Progress| {
        let mut test = Test::new(game.clone());
        test.play(40.0);
        test.lines().iter().filter(|line| **line == asks).count()
    };
    let mut game = on_the_way();
    assert_eq!(hears(&game), 0, "without a seed");
    for (seeds, is_won) in [(0b001, false), (0b110, false), (0b111, true)] {
        (game.seeds_found, game.is_won) = (seeds, is_won);
        assert_eq!(hears(&game), 1, "{seeds:03b}");
    }
    let mut mirta = ts_quests::Conversation::begin(&game, ts_core::PersonId::Mirta);
    while mirta.answer(&mut game, 0).is_none() {}
    assert_eq!(hears(&game), 0, "she has asked");
}

/// Whoever has heard her out and said "Più tardi" knows what she wants ("torna quando ti sentirai più forte"). The forest does not tell him on
/// every other day that she has something to ask.
#[test]
fn whoever_has_put_mirta_off_is_not_sent_to_her_whenever_he_goes_on() {
    let mut game = on_the_way();
    game.seeds_found = 0b001;
    let is_sent = |game: &Progress| {
        let mut test = Test::new(game.clone());
        test.play(40.0);
        test.lines().contains(&lords().mirta_asks)
    };
    let put_off = |game: &mut Progress| {
        let mut mirta = ts_quests::Conversation::begin(game, ts_core::PersonId::Mirta);
        let mut has_asked = false;
        loop {
            let later = mirta.answers().iter().position(|answer| *answer == "risposta-dopo");
            has_asked |= later.is_some();
            if mirta.answer(game, later.unwrap_or(0) as u8).is_some() {
                return has_asked;
            }
        }
    };
    // Whoever skips her words has not heard what she wants.
    let mut skipped = game.clone();
    let mut mirta = ts_quests::Conversation::begin(&skipped, ts_core::PersonId::Mirta);
    assert!(mirta.answer(&mut skipped, u8::MAX).is_some());
    assert!(is_sent(&skipped));

    assert!(put_off(&mut game), "she has not asked");
    assert!(!is_sent(&game), "she has asked already");
    assert!(put_off(&mut game), "he can still change his mind");
    // After the ending there is nothing else to do in the forest: she asks once more, and once.
    (game.seeds_found, game.is_won) = (0b111, true);
    assert!(is_sent(&game));
    assert!(put_off(&mut game));
    assert!(!is_sent(&game), "she has asked twice");
}

/// The forest sends him to Mirta only if she has something to ask when he comes, also with all three seeds, which he carries to the Ceiba first.
#[test]
fn nobody_is_sent_to_mirta_for_a_question_that_she_does_not_ask() {
    let mut game = on_the_way();
    let mut in_vain = Vec::new();
    for (seeds, is_won) in [(0b001, false), (0b011, false), (0b111, false), (0b111, true)] {
        (game.seeds_found, game.is_won) = (seeds, is_won);
        let mut test = Test::new(game.clone());
        test.play(40.0);
        let is_sent = test.lines().contains(&lords().mirta_asks);
        let mut visit = game.clone();
        let mut mirta = ts_quests::Conversation::begin(&visit, ts_core::PersonId::Mirta);
        while mirta.answer(&mut visit, 0).is_none() {}
        let has_asked = visit.errands.iter().any(|errand| errand.name == LORDS);
        if is_sent != has_asked {
            in_vain.push((seeds, is_won, is_sent, has_asked));
        }
    }
    assert!(in_vain.is_empty(), "seeds, won, sent, asked: {in_vain:?}");
}

/// What was about to be said belongs to the game that was left.
#[test]
fn another_game_begins_in_silence() {
    let mut test = Test::at(on_the_way(), with_arenas);
    test.near_arena(0, lords().near - 5.0);
    test.beat(1);
    test.play(1.0);
    assert_eq!(test.lines(), lords().each[0].before[..1]);
    let go = |test: &mut Test, state| {
        test.0.world_mut().resource_mut::<NextState<AppState>>().set(state);
        test.play(0.1);
    };
    go(&mut test, AppState::MainMenu);
    test.0.insert_resource(Game(on_the_way()));
    let start = test.places().start;
    test.stand(start);
    go(&mut test, AppState::InGame);
    test.play(20.0);
    assert_eq!(test.lines(), [""; 0]);
    // And there he is warned again.
    test.near_arena(0, lords().near - 5.0);
    assert_eq!(test.lines(), lords().each[0].before[..1]);
}
