//! The display in every language. It counts for the whole process, and the other tests look for Italian words: so whatever changes it gets a
//! process of its own.

use std::process::{Command, Stdio};
use std::sync::Once;

use ts_contracts::Means;
use ts_i18n::{Language, speak};

use super::fingers::Glass;
use super::*;

/// The language of a process that has been started for one, and nothing in the usual one.
const OWN: &str = "THESPADE_TEST_LANGUAGE";

/// Before anything is written for the first time.
pub fn begin() {
    static FIRST: Once = Once::new();
    FIRST.call_once(|| {
        let own = std::env::var(OWN).ok();
        let mut all = Language::ALL.iter();
        if let Some(language) = all.find(|language| own.as_deref() == Some(language.key())) {
            speak(*language);
        }
    });
}

/// These tests once more, each language in a process of its own, side by side.
fn run(tests: &[&str], languages: &[Language]) {
    let program = std::env::current_exe().expect("this is a program");
    let start = |language: &Language| {
        let mut command = Command::new(&program);
        command.arg("--exact").args(tests).env(OWN, language.key());
        let child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        (*language, child.expect("it starts once more"))
    };
    let running: Vec<_> = languages.iter().map(start).collect();
    let wanted = format!("{} passed", tests.len());
    for (language, child) in running {
        let output = child.wait_with_output().expect("it ends");
        let [said, wrong] = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes));
        assert!(
            output.status.success() && said.contains(&wanted),
            "{language:?}: {said}\n{wrong}"
        );
    }
}

/// Whether this process may change its language. Otherwise the test has now run in one that may.
fn is_alone(test: &str) -> bool {
    if std::env::var_os(OWN).is_none() {
        run(&[test], &[Language::It]);
        return false;
    }
    begin();
    true
}

#[test]
fn everything_has_its_place_in_every_language() {
    let tests = [
        "tests::fingers::no_word_and_no_bar_lies_below_a_button",
        "tests::fingers::the_bar_of_a_lord_has_its_place_on_every_screen",
        "tests::fingers::the_story_leaves_the_line_of_a_journey_free",
        "tests::fingers::the_story_leaves_the_line_of_the_quest_free",
        "tests::fingers::a_hint_leaves_the_story_free_while_an_enemy_is_there",
        "tests::fingers::the_arrow_of_an_enemy_leaves_the_compass_and_his_name_free",
        "tests::fingers::the_box_of_a_hint_is_as_high_as_its_words",
    ];
    run(&tests, &[Language::En, Language::Es]);
}

impl Glass {
    /// Everything that can be read
    fn words(&mut self) -> Vec<String> {
        let seen = self.seen::<Text>();
        let world = self.test.0.world();
        let words = seen
            .into_iter()
            .filter_map(|(entity, _)| world.get::<Text>(entity))
            .map(|text| text.0.clone());
        let mut words: Vec<_> = words.filter(|words| !words.is_empty()).collect();
        words.sort();
        words
    }
}

/// During a pause the player chooses another language and goes on in the middle of a fight, a quest and a journey.
#[test]
fn the_display_changes_its_language_as_a_whole() {
    if !is_alone("tests::tongue::the_display_changes_its_language_as_a_whole") {
        return;
    }
    let scenes: [(&str, fn(&mut Glass)); 3] = [
        ("fight", |glass| glass.busy()),
        ("lord", |glass| {
            glass.test.rise(EnemyKind::ColossoDisboscatore, 9.0);
            glass.test.play(1.0);
        }),
        ("journey", |glass| {
            glass.test.asks("rami", 1, 0);
            glass.test.set(Journey {
                to: Some(course().0.places.heart),
                metres: 363.0,
                ..default()
            });
            glass.test.play(1.0);
        }),
    ];
    for means in [Means::Keys, Means::Touch] {
        for (name, scene) in &scenes {
            let begin = |language| {
                speak(language);
                let mut glass = Glass::new((2560, 1600, 2.0));
                glass.test.set(means);
                scene(&mut glass);
                // They tell what has just happened, in the language of that moment, and are gone after a change.
                glass.test.set(crate::notes::Notes::default());
                glass.test.play(0.5);
                glass
            };
            let nodes = |glass: &mut Glass| {
                let world = glass.test.0.world_mut();
                world.query::<&Node>().iter(world).count()
            };
            let italian = begin(Language::It).words();
            for language in [Language::En, Language::Es] {
                let words = begin(language).words();
                // A lord has the place of the compass, with its words: that leaves his name, what to do, and the level of the hero.
                assert!(words.len() >= 3 && words != italian, "{name}: {words:?}");
                let mut glass = begin(Language::It);
                let before = nodes(&mut glass);
                for (language, words) in [(language, &words), (Language::It, &italian)] {
                    speak(language);
                    glass.test.play(0.1);
                    assert_eq!(glass.words(), *words, "{name} in {language:?} under {means:?}");
                    assert_eq!(nodes(&mut glass), before, "nothing of the old one is left");
                }
            }
        }
    }
}
