//! What the reviewer of E14 has found in the notes: one that had to make way for an urgent one was lost.

// `ts_i18n` looks for words in the code as far as this line.
#[cfg(test)]
use ts_contracts::BossFight;
use ts_i18n::{Key, key};

use super::*;

fn words(name: &str) -> &'static str {
    text(Key::find(name).expect("there is such a text")).into_owned().leak()
}

/// The player has just begun to read what comes next, or what he has been given, when somebody jumps out of the ground.
#[test]
fn a_note_that_had_to_make_way_comes_again() {
    let mut test = Test::new();
    let story = words("storia-compito");
    test.banner("storia-compito");
    test.play(0.5);
    assert!(test.shows(story));
    test.banner("avviso-imboscata");
    test.play(1.0);
    assert!(test.shows(words("avviso-imboscata")) && !test.shows(story));
    assert_eq!(test.comes(20.0, &[story]), [story], "he has seen it for half a second");
}

/// `ts_story` names an arena in the step in which the hero enters it. Its lord wakes up at the same rim and is announced one step later.
#[test]
fn the_name_of_an_arena_is_not_lost_when_its_lord_wakes_up() {
    let mut test = Test::new();
    let place = words("luogo-radura");
    let mut game = test.0.world_mut().resource_mut::<Game>();
    game.0.places_found.push("luogo-radura".into());
    test.0.update();
    test.rise(EnemyKind::Mapinguari, 17.0);
    test.banner(key!("capo-mapinguari-inizio").name());
    test.play(30.0);
    test.set(BossFight(None));
    test.aim(None);
    assert_eq!(
        test.comes(20.0, &[place]),
        [place],
        "it was there for two pictures only"
    );
}

/// It has been there for as long as it would have been with another one waiting.
#[test]
fn a_note_that_has_been_read_does_not_come_again() {
    let mut test = Test::new();
    let story = words("storia-compito");
    test.banner("storia-compito");
    test.play(3.5);
    assert!(test.shows(story));
    test.banner("avviso-imboscata");
    test.play(1.0);
    assert!(test.shows(words("avviso-imboscata")) && !test.shows(story));
    let nothing: [&str; 0] = [];
    assert_eq!(test.comes(20.0, &[story]), nothing);
}

/// The small words above a note come with it.
#[test]
fn a_quest_that_had_to_make_way_is_told_again_as_a_quest() {
    let mut test = Test::new();
    let quest = ["Nuovo incarico", "Cuori di rame"];
    test.game(|game| game.errands.push(errand("ferri", 0, 0)));
    test.play(0.6);
    assert!(quest.into_iter().all(|words| test.shows(words)));
    test.banner("avviso-imboscata");
    test.play(1.0);
    assert!(!quest.into_iter().any(|words| test.shows(words)));
    assert_eq!(test.comes(12.0, &quest), quest);
}

/// While he fights a lord nothing else is told. Then come the last words about the lord, what had to make way for him, and what has happened
/// meanwhile.
#[test]
fn after_a_lord_the_notes_come_in_their_order() {
    let mut test = Test::new();
    let [story, village, place] = ["storia-compito", "luogo-villaggio", "luogo-radura"].map(words);
    let [begin, end] = ["capo-mapinguari-inizio", "capo-mapinguari-fine"].map(words);
    // This one has waited for nearly as long as a fight may keep it.
    test.aim(Some(EnemyKind::TrollDiFango));
    test.game(|game| game.places_found.push("luogo-villaggio".into()));
    test.play(14.9);
    assert!(!test.shows(village));
    test.aim(None);
    test.play(1.0);
    assert!(test.shows(village));
    test.banner("storia-compito");
    test.rise(EnemyKind::Mapinguari, 17.0);
    test.banner(key!("capo-mapinguari-inizio").name());
    test.play(1.0);
    let all = [story, village, place, begin, end];
    assert_eq!(test.comes(20.0, &all), [begin]);
    test.game(|game| game.places_found.push("luogo-radura".into()));
    let nothing: [&str; 0] = [];
    assert_eq!(test.comes(20.0, &all), nothing);
    test.set(BossFight(None));
    test.aim(None);
    test.banner(key!("capo-mapinguari-fine").name());
    assert_eq!(test.comes(30.0, &all), [end, village, story, place]);
}
