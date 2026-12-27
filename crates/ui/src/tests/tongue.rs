//! The pages in every language. It counts for the whole process, and the other tests look for Italian words: so whatever changes it gets a process
//! of its own.

use std::process::{Command, Stdio};
use std::sync::Once;

use ts_i18n::{Language, fill_in, keys, speak, text};

use super::*;
use crate::screen::Form;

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

/// What these Italian words of a test are now. Two things with one name in Italian may have two in another language.
pub fn now(words: &str) -> Vec<String> {
    if ts_i18n::language() == Language::It {
        return vec![words.into()];
    }
    let same = keys().filter(|key| fill_in(Language::It, *key, &[]) == words);
    // Some tests ask for words that they have just been given in this language.
    same.map(|key| text(key).into_owned()).chain([words.into()]).collect()
}

#[test]
fn every_page_fits_in_every_language() {
    let tests = [
        "tests::everything_fits_on_every_screen",
        "tests::the_pages_of_the_game_fit_on_every_screen",
        "tests::no_name_touches_the_ends_of_its_slip",
        "tests::touch::every_page_fits_a_small_phone",
        "tests::touch::every_page_fits_a_phone",
        "tests::touch::every_page_fits_a_tablet",
        "tests::touch::every_page_fits_a_small_phone_with_large_texts",
        "tests::touch::every_page_fits_a_phone_with_large_texts",
        "tests::touch::every_page_fits_a_tablet_with_large_texts",
        "tests::touch::bad_news_fit_a_phone",
        "tests::touch::the_loading_page_has_the_form_of_a_phone",
        "tests::touch::every_choice_of_the_pause_is_there_on_every_phone",
    ];
    run(&tests, &[Language::En, Language::Es]);
}

#[test]
fn the_guides_say_what_the_game_says() {
    let tests = [
        "tests::the_guide_calls_everything_by_its_name",
        "pages::powers::tests::the_guide_lists_every_superpower",
    ];
    run(&tests, &[Language::En, Language::Es]);
}

impl Player {
    /// The page does nothing by itself: `ts_app` follows the options.
    fn who_understands(saved: Option<Progress>) -> Self {
        fn follow(options: Res<Options>) {
            speak(options.0.language.unwrap_or(Language::It));
        }
        let mut player = Self::begin(saved);
        player.0.add_systems(First, follow);
        player
    }

    /// Everything that can be read
    fn words(&mut self) -> Vec<String> {
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &InheritedVisibility)>();
        let seen = texts
            .iter(world)
            .filter(|(text, visibility)| visibility.get() && !text.0.is_empty());
        let mut words: Vec<_> = seen.map(|(text, _)| text.0.clone()).collect();
        words.sort();
        words
    }

    fn choose(&mut self, language: Language) {
        self.0.world_mut().resource_mut::<Options>().0.language = Some(language);
        self.wait(0.03);
    }
}

#[test]
fn the_player_chooses_the_language_and_sees_it_at_once() {
    if !is_alone("tests::tongue::the_player_chooses_the_language_and_sees_it_at_once") {
        return;
    }
    let mut player = Player::who_understands(Some(saved()));
    player.wait(1.0);
    player.press(&[Enter]);
    player.click("Opzioni");
    player.click("Lingua");
    let italian = player.words();
    assert!(player.find("Italiano").is_some() && player.settings().language.is_none());
    // The first item are the tabs. After the last language comes the first one.
    player.press(&[ArrowDown]);
    for (language, name, title) in [
        (Language::En, "English", "Options"),
        (Language::Es, "Español", "Opciones"),
        (Language::It, "Italiano", "Opzioni"),
    ] {
        player.press(&[Enter]);
        assert_eq!(player.settings().language, Some(language));
        let words = player.words();
        for wanted in [name, title] {
            assert!(words.iter().any(|word| word == wanted), "{wanted}: {words:?}");
        }
        assert_eq!(words.len(), italian.len(), "{words:?}");
        assert_eq!(words == italian, language == Language::It);
    }
    assert_eq!(player.page(), Some(flow::Page::Options));
}

/// Whatever is open, and whoever has changed it.
#[test]
fn no_page_keeps_a_word_of_another_language() {
    if !is_alone("tests::tongue::no_page_keeps_a_word_of_another_language") {
        return;
    }
    let mut player = Player::who_understands(Some(saved()));
    let mut seen = 0;
    let mut check = |player: &mut Player, name: &str| {
        // These two take their time to come.
        let while_it_comes = if ["defeat", "ending"].contains(&name) {
            3.0
        } else {
            0.03
        };
        let mut all = Language::ALL.iter().map(|language| {
            player.choose(*language);
            player.wait(while_it_comes);
            let changed = player.words();
            // What the same page says if it has never been another one.
            player.0.world_mut().resource_mut::<Pages>().set_changed();
            player.0.world_mut().resource_mut::<Form>().set_changed();
            player.wait(while_it_comes);
            assert_eq!(changed, player.words(), "{name} in {language:?}");
            changed
        });
        let all: [Vec<String>; 3] = std::array::from_fn(|_| all.next().expect("there are three"));
        assert!(
            all[0] != all[1] && all[1] != all[2] && all[0] != all[2],
            "{name}: {all:?}"
        );
        seen += 1;
        player.choose(Language::It);
    };
    check(&mut player, "loading");
    player.wait(1.0);
    check(&mut player, "title");
    for (keys, name) in [
        (&[Enter][..], "menu"),
        (&[ArrowDown, Enter], "question"),
        (&[Escape, ArrowDown, Enter], "options"),
        (&[Escape, ArrowDown, Enter], "superpowers"),
        (&[Escape, ArrowDown, Enter], "controls"),
        (&[Escape, ArrowDown, Enter], "credits"),
        (
            &[Escape, ArrowUp, ArrowUp, ArrowUp, ArrowUp, Enter, ArrowRight, Enter],
            "heroes",
        ),
        (&[Enter], "difficulty"),
    ] {
        player.press(keys);
        check(&mut player, name);
    }
    player.press(&[Enter]);
    assert_eq!(player.phase(), Phase::Running);
    player.accept(&["rami"]);
    player.interrupt();
    check(&mut player, "pause");
    player.press(&[KeyC]);
    check(&mut player, "sheet");
    player.press(&[Escape, KeyM]);
    check(&mut player, "map");
    player.press(&[Escape, Escape]);
    player.hear("storia-inizio", YES_NO);
    player.wait(0.5);
    check(&mut player, "conversation");
    for (phase, name) in [(Phase::Fallen, "defeat"), (Phase::Won, "ending")] {
        player.turn(phase);
        check(&mut player, name);
    }
    assert_eq!(seen, 16);
}
