//! What the player makes his own: keys, volumes, a calm view, larger texts. And what he can look up: the superpowers with their ranks.

use ts_contracts::{KeyHeard, Listening, Means};
use ts_core::PowerId;

use super::*;
use crate::pages::effect;

impl Player {
    /// The next key arrives as `ts_input` reports it while the page waits for one.
    fn answers_with(&mut self, code: &str, label: &str, is_free: bool) {
        self.0.world_mut().write_message(KeyHeard {
            code: code.into(),
            label: label.into(),
            is_free,
        });
        self.wait(0.3);
    }

    fn waits_for(&self) -> Option<Control> {
        self.get::<Listening>().0
    }

    pub fn settings(&self) -> &ts_core::Settings {
        &self.get::<Options>().0
    }

    fn sees(&mut self, words: &str) -> bool {
        self.find(words).is_some()
    }

    /// Clicks the button at the lower edge that leaves the page. The key for walking backwards has the same name.
    fn click_back(&mut self) {
        let places = self.places("Indietro");
        assert_eq!(places.len(), 2, "the key and the button");
        let button = places.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        self.point(button);
        self.click_here();
    }
}

#[test]
fn a_key_is_changed_with_the_keys_alone() {
    let mut player = Player::new(None);
    player.press(&[Enter, ArrowDown, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Options));
    // The sections are the first row. There is nothing behind the last one, and the keys are before it.
    player.press(&[ArrowRight, ArrowRight, ArrowRight, ArrowRight, ArrowRight]);
    assert!(player.sees("Lingua · Language"));
    player.press(&[ArrowLeft]);
    assert!(player.sees("Bevi la Linfa"));
    // Third line, then over to the other column
    player.press(&[ArrowDown, ArrowDown, ArrowDown, ArrowRight]);
    assert_eq!(player.lit(), ["Bevi la Linfa"]);
    player.press(&[ArrowRight]);
    assert_eq!(player.lit(), ["Bevi la Linfa"], "there is no third column");
    player.press(&[Enter]);
    assert_eq!(player.waits_for(), Some(Control::Cura));
    assert!(player.sees("Premi un tasto…") && player.sees("Premi il nuovo tasto. Esc annulla."));
    // Without `ts_input` the arrows still arrive here. They mean nothing now.
    player.press(&[ArrowDown, ArrowLeft, Enter]);
    assert_eq!(player.lit(), ["Bevi la Linfa"]);
    assert_eq!(player.waits_for(), Some(Control::Cura));
    player.answers_with("KeyL", "L", true);
    assert_eq!(
        (player.waits_for(), player.settings().code_of(Control::Cura)),
        (None, "KeyL")
    );
    assert!(player.sees("L") && !player.sees("H") && !player.sees("Premi un tasto…"));
    assert_eq!(player.lit(), ["Bevi la Linfa"]);
    // Every page names the key from now on.
    player.press(&[Escape, ArrowDown, ArrowDown, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Controls));
    assert!(player.sees("L") && !player.sees("H"));
    // And with the keys alone everything becomes as it was.
    player.press(&[
        Escape, ArrowUp, ArrowUp, Enter, ArrowRight, ArrowRight, ArrowRight, ArrowUp,
    ]);
    assert_eq!(player.lit(), ["Ripristina i tasti"]);
    player.press(&[Enter]);
    assert_eq!(player.settings().keys.len(), 0);
    assert!(player.sees("H"));
}

#[test]
fn a_key_is_changed_with_the_pointer_alone_and_a_taken_one_swaps() {
    let mut player = Player::new(Some(saved()));
    player.point(Vec2::new(300.0, 500.0));
    player.click_here();
    player.click("Opzioni");
    player.click("Tasti");
    player.click("Schiva");
    assert_eq!(player.waits_for(), Some(Control::Schiva));
    // Another control instead
    player.click("Secondo superpotere");
    assert_eq!(player.waits_for(), Some(Control::PotereDue));
    player.click("Schiva");
    player.answers_with("KeyH", "H", true);
    let settings = player.settings();
    assert_eq!(
        (settings.code_of(Control::Schiva), settings.code_of(Control::Cura)),
        ("KeyH", "Space")
    );
    assert!(player.sees("«Schiva» e «Bevi la Linfa» si sono scambiati i tasti."));
    player.click("Ripristina i tasti");
    assert_eq!(player.settings().code_of(Control::Schiva), "Space");
    assert!(player.sees("Scegli un comando, poi premi il suo nuovo tasto."));
    player.click_back();
    assert_eq!(player.page(), Some(flow::Page::Menu));
}

#[test]
fn a_key_of_the_browser_is_refused_and_esc_changes_nothing() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    player.click("Tasti");
    let before = player.settings().clone();
    player.click("Mappa");
    player.answers_with("F5", "", false);
    assert!(player.sees("Questo tasto serve al browser o al sistema: scegline un altro."));
    assert_eq!(player.waits_for(), Some(Control::Mappa), "he can press another one");
    player.answers_with("Escape", "", false);
    assert_eq!(player.waits_for(), None);
    assert!(player.sees("Scegli un comando, poi premi il suo nuovo tasto."));
    assert_eq!(player.page(), Some(flow::Page::Options), "this Esc was for the key");
    assert_eq!(*player.settings(), before);
    // A key that nobody has asked for
    player.answers_with("KeyZ", "Z", true);
    assert_eq!(*player.settings(), before);
}

/// Otherwise the game would swallow the next key somewhere else.
#[test]
fn nobody_waits_for_a_key_after_looking_elsewhere() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.interrupt();
    player.click("Opzioni");
    player.click("Tasti");
    let wait = |player: &mut Player| {
        player.click("Mappa");
        assert_eq!(player.waits_for(), Some(Control::Mappa));
    };
    wait(&mut player);
    player.point(Vec2::new(1270.0, 10.0));
    player.click_here();
    assert_eq!(player.waits_for(), None, "a click on nothing");
    wait(&mut player);
    player.click("Suono");
    assert_eq!(player.waits_for(), None, "another section");
    player.click("Tasti");
    wait(&mut player);
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    player.wait(0.5);
    assert_eq!(player.page(), Some(flow::Page::Conflict));
    assert_eq!(player.waits_for(), None, "another page");
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Idle;
    player.wait(2.5);
    player.click("Sì, tieni la mia");
    wait(&mut player);
    player.0.insert_resource(Means::Touch);
    player.wait(0.5);
    assert_eq!(player.waits_for(), None, "somebody has touched the screen");
    assert!(
        player.sees("Visuale calma") && !player.sees("Tasti"),
        "fingers have no keys"
    );
}

#[test]
fn the_options_stand_in_sections() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    let sections = [
        (
            "Gioco",
            &["Difficoltà", "Visuale calma", "Testi", "Consigli dei primi minuti"][..],
        ),
        (
            "Immagine",
            &[
                "Qualità grafica",
                "Priorità",
                "Tremolio della visuale",
                // The key for the whole screen has the same name as the choice above this line.
                "Durante il gioco puoi usare anche il tasto F.",
            ],
        ),
        ("Suono", &["Volume generale", "Musica", "Voci della foresta", "Effetti"]),
        ("Tasti", &["Avanti", "Schiva", "Vai alla meta", "Ripristina i tasti"]),
        ("Lingua", &["Lingua · Language", "Italiano"]),
    ];
    let check = |player: &mut Player, shown: usize| {
        for (index, (name, rows)) in sections.iter().enumerate() {
            assert!(player.sees(name));
            for row in *rows {
                assert_eq!(player.sees(row), index == shown, "{row}");
            }
        }
    };
    check(&mut player, 0);
    let title = player.find("Opzioni").unwrap();
    for shown in [1, 2, 3, 4] {
        player.press(&[ArrowRight]);
        check(&mut player, shown);
        let away = player.find("Opzioni").unwrap().distance(title);
        assert!(away < 1.0, "the title jumps by {away} pixels");
    }
    for shown in [2, 0, 4, 1] {
        player.click(sections[shown].0);
        check(&mut player, shown);
    }
    // Whoever comes back finds the first one.
    player.press(&[Escape]);
    player.click("Opzioni");
    check(&mut player, 0);
}

#[test]
fn every_volume_and_the_calm_view_can_be_set() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    let before = player.settings().clone();
    player.click("Visuale calma");
    assert!(player.settings().is_calm);
    player.click("Immagine");
    assert!(player.sees("Con la visuale calma non trema mai."));
    player.click("Suono");
    player.press(&[ArrowDown, ArrowLeft]);
    for lefts in [2, 3, 4] {
        player.press(&[ArrowDown]);
        player.press(&vec![ArrowLeft; lefts]);
    }
    let now = player.settings();
    let less = [
        (before.volume, now.volume),
        (before.music, now.music),
        (before.ambience, now.ambience),
        (before.effects, now.effects),
    ];
    let steps = less.map(|(before, now)| ((before - now) * 10.0).round() as i32);
    assert_eq!(steps, [1, 2, 3, 4], "each has its own");
}

#[test]
fn larger_texts_are_larger_everywhere() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter]);
    player.click("Opzioni");
    let sizes = |player: &mut Player| {
        ["Testi", "Parole più grandi, sulle pagine e durante il gioco."].map(|words| player.size_of(words).unwrap())
    };
    let [title, note] = sizes(&mut player);
    player.click("Testi");
    assert!(player.settings().has_large_texts && player.sees("Grandi"));
    let [large_title, large_note] = sizes(&mut player);
    assert!(large_note > 1.2 * note, "from {note} to {large_note}");
    assert!(large_title > title && large_title > large_note, "a title stays a title");
    // During the game the whole display grows. On a page it is as large as ever.
    let scale = |player: &Player| player.get::<UiScale>().0;
    assert_eq!(scale(&player), 1.0);
    player.press(&[Escape]);
    player.click("Continua");
    assert_eq!((player.phase(), scale(&player)), (Phase::Running, 1.25));
    player.interrupt();
    assert_eq!(scale(&player), 1.0);
    player.click("Opzioni");
    player.click("Testi");
    assert_eq!(sizes(&mut player), [title, note]);
    player.press(&[Escape, Escape]);
    assert_eq!((player.phase(), scale(&player)), (Phase::Running, 1.0));
}

/// The stored ones arrive late when the server could not be reached at first.
#[test]
fn the_page_shows_options_that_come_from_elsewhere() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    assert!(player.sees("Normali") && !player.sees("Grandi"));
    player.write_larger(true);
    assert!(player.sees("Grandi") && !player.sees("Normali"));
}

#[test]
fn the_hints_of_the_first_minutes_come_back() {
    let mut player = Player::new(None);
    player.0.world_mut().resource_mut::<Options>().0.learnt = vec!["impara-corri".into()];
    player.press(&[Enter]);
    player.click("Opzioni");
    assert!(player.sees("Mostra di nuovo"));
    player.click("Consigli dei primi minuti");
    assert!(player.settings().learnt.is_empty());
    assert!(player.sees("Sono tutti attivi") && !player.sees("Mostra di nuovo"));
}

#[test]
fn every_superpower_shows_what_its_ranks_bring() {
    let mut player = Player::new(Some(Progress { level: 6, ..saved() }));
    player.press(&[Enter]);
    player.click("Superpoteri");
    // It begins with the hero of the player, and with the numbers of his level.
    for words in [
        "Marea Curativa",
        "Spirito dell'Anaconda",
        // The display says "grado II" when it is reached.
        "Grado",
        "II",
        "Dal livello",
        "Vita recuperata",
    ] {
        assert!(player.sees(words), "{words}");
    }
    assert!(player.sees(&effect(PowerId::MareaCurativa, 6)));
    for words in ["35%", "42%", "50%", "15\u{a0}m", "17\u{a0}m", "19\u{a0}m"] {
        assert!(player.sees(words), "{words}");
    }
    let golden = |player: &mut Player, words: &str| {
        let world = player.0.world_mut();
        let mut texts = world.query::<(&Text, &TextColor)>();
        texts
            .iter(world)
            .any(|(text, color)| text.0 == words && color.0 == GOLD)
    };
    assert!(golden(&mut player, "42%"), "his own rank stands out");
    assert!(!golden(&mut player, "35%") && !golden(&mut player, "50%"));
    // The others with the arrows and with the pointer
    player.press(&[ArrowRight]);
    assert!(player.sees("Impulso EMP") && player.sees("Sciame di Lucciole") && !player.sees("Marea Curativa"));
    assert!(player.sees(&effect(PowerId::ImpulsoEmp, 1)), "nobody plays with him");
    player.click("Toro");
    assert!(player.sees("Scossa Tellurica") && player.sees("Corteccia di Ferro"));
    player.click("Ambra");
    assert!(player.sees("Pioggia di Spine") && player.sees("Balzo del Giaguaro"));
    player.press(&[Escape]);
    assert_eq!(player.page(), Some(flow::Page::Menu));
}

/// In larger letters some of them need one more line for what they do.
#[test]
fn the_title_stays_where_it_is_whoever_is_shown() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Superpoteri");
    for is_large in [false, true] {
        player.write_larger(is_large);
        let places = ["Ambra", "Toro", "Iara", "Zeno"].map(|hero| {
            player.click(hero);
            player.find("Superpoteri").unwrap()
        });
        let away = places.map(|place| place.distance(places[0]).round() as i32);
        assert_eq!(away, [0; 4], "so far away is the title for each hero");
    }
}

#[test]
fn texts_name_the_keys_of_the_player() {
    let mut player = Player::new(None);
    let mut options = player.0.world_mut().resource_mut::<Options>();
    for (control, code) in [
        (Control::Azione, "KeyJ"),
        (Control::PotereUno, "KeyU"),
        (Control::Schermo, "KeyB"),
    ] {
        let label = code[3..].into();
        let code = code.into();
        options.0.bind(control, Bound { code, label });
    }
    player.press(&[Enter]);
    player.click("Comandi");
    for (words, is_there) in [
        ("J", true),
        ("U", true),
        ("B", true),
        ("Invio", false),
        ("Tab", false),
        ("F", false),
    ] {
        assert_eq!(player.sees(words), is_there, "{words}");
    }
    player.press(&[Escape]);
    player.click("Opzioni");
    player.click("Immagine");
    assert!(player.sees("Durante il gioco puoi usare anche il tasto B."));
    player.press(&[Escape]);
    player.click("Superpoteri");
    assert!(player.sees("U"));
    player.press(&[Escape]);
    player.click("Nuova partita");
    let bow = "Colpisce da lontano. Tieni premuto J per tenderlo: il tiro carico trapassa i nemici.";
    assert!(player.sees(bow) && player.sees("U"));
}

/// `ts_core::Control` promises it: "In the menus the arrows, Enter and Esc always work as well, so nobody can lock himself out."
#[test]
fn in_the_menus_enter_and_the_arrows_always_work() {
    let mut player = play();
    // Two quests, or else no arrow does anything on the sheet.
    player.accept(&["rami"]);
    let mut wrong = Vec::new();
    for (key, control, page) in [
        (ArrowDown, Control::Mappa, flow::Page::Pause),
        (ArrowDown, Control::Scheda, flow::Page::Pause),
        (ArrowDown, Control::Pausa, flow::Page::Pause),
        (Enter, Control::Pausa, flow::Page::Pause),
        (KeyCode::NumpadEnter, Control::Pausa, flow::Page::Pause),
        (ArrowUp, Control::Mappa, flow::Page::Pause),
        (ArrowLeft, Control::Scheda, flow::Page::Pause),
        (ArrowRight, Control::Pausa, flow::Page::Pause),
        (ArrowDown, Control::Azione, flow::Page::Talk),
        // The page of the key itself
        (ArrowDown, Control::Scheda, flow::Page::Sheet),
        (ArrowDown, Control::Mappa, flow::Page::Map),
    ] {
        // What the key does with the usual keys, and what it does once this control has it
        let [usual, own] = [false, true].map(|is_own| {
            let mut options = player.0.world_mut().resource_mut::<Options>();
            options.0.keys.clear();
            if is_own {
                let (code, label) = (format!("{key:?}"), String::new());
                options.0.bind(control, Bound { code, label });
            }
            match page {
                flow::Page::Talk => {
                    player.hear("storia-inizio", YES_NO);
                    player.wait(0.5);
                }
                flow::Page::Sheet => player.ask_for(Panel::Sheet),
                flow::Page::Map => player.ask_for(Panel::Map),
                _ => {
                    player.interrupt();
                    // On "Opzioni", because "Riprendi" does the same as the key of the pause
                    player.0.world_mut().resource_mut::<Pages>().light(4);
                    player.wait(0.3);
                }
            }
            let before = (player.page(), player.lit(), Vec::new());
            assert_eq!(before.0, Some(page));
            player.press(&[key]);
            let after = (player.page(), player.lit(), player.answers());
            // There is nothing to choose on the map.
            assert!(
                is_own || page == flow::Page::Map || after != before,
                "{key:?} proves nothing"
            );
            let world = player.0.world_mut();
            world.resource_mut::<NextState<Phase>>().set(Phase::Running);
            player.wait(0.5);
            after
        });
        if own != usual {
            wrong.push(format!(
                "{control:?} on {key:?}, {page:?}: {own:?} instead of {usual:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
