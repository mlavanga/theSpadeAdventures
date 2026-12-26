//! Keys that the player has chosen himself: from the settings and the page of the keys to what the game is told.

use bevy::window::WindowMode;
use ts_contracts::{KeyHeard, Listening, Options};
use ts_core::{Bound, Control};

use super::*;

/// Everything that a key can bring about, in the order in which it happened.
#[derive(Resource, Default, Debug)]
struct Told {
    /// For the hero, the pages and the window
    game: Vec<String>,
    /// Keys that the menus see going down
    menus: Vec<KeyCode>,
    /// Answers for the page of the keys
    heard: Vec<KeyHeard>,
}

impl Told {
    /// Whether nobody has to do anything, except the page of the keys.
    fn is_quiet(&self) -> bool {
        self.game.is_empty() && self.menus.is_empty()
    }
}

fn hear_step(intent: Res<Intent>, mut told: ResMut<Told>, mut went: Local<Vec3>) {
    let mut tell = |is_so: bool, what: String| told.game.extend(is_so.then_some(what));
    tell(intent.go != *went, format!("go {}", intent.go));
    *went = intent.go;
    tell(intent.main, "main".into());
    for (slot, is_asked) in intent.powers.into_iter().enumerate() {
        tell(is_asked, format!("power {slot}"));
    }
    tell(intent.dodge, "dodge".into());
    tell(intent.weapon.is_some(), format!("weapon {:?}", intent.weapon));
    tell(intent.heal, "heal".into());
    tell(intent.travel, "travel".into());
}

fn hear_frame(
    frame: Res<FrameInput>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    mut heard: MessageReader<KeyHeard>,
    mut told: ResMut<Told>,
    mut before: Local<Option<WindowMode>>,
) {
    if frame.toggle_pause {
        told.game.push("pause".into());
    }
    told.game.extend(frame.panel.map(|panel| format!("{panel:?}")));
    let mode = windows.iter().next().map(|window| window.mode);
    if before.is_some() && *before != mode {
        // On or off
        told.game.push("full screen".into());
    }
    *before = mode;
    told.menus.extend(keys.get_just_pressed());
    told.heard.extend(heard.read().cloned());
}

/// As the page of the keys does it: the first key that may be chosen belongs to the control at once, while it is still down, and Esc
/// withdraws the question.
fn settle(mut heard: MessageReader<KeyHeard>, mut listening: ResMut<Listening>, mut options: ResMut<Options>) {
    for KeyHeard { code, label, is_free } in heard.read().cloned() {
        let Some(control) = listening.0 else { continue };
        if is_free || code == "Escape" {
            listening.0 = None;
        }
        if is_free {
            options.0.bind(control, Bound { code, label });
        }
    }
}

/// A game with a window and a camera, so that every control has an effect.
fn whole_game() -> App {
    let mut app = game(Duration::from_millis(16));
    app.init_resource::<Told>()
        .add_systems(FixedUpdate, hear_step.in_set(SimSet::Movement))
        .add_systems(Update, (hear_frame, settle).chain());
    app.world_mut().spawn(Window::default());
    app.world_mut().spawn((MainCamera, Camera::default()));
    go_to(&mut app, AppState::InGame);
    app.update();
    app
}

/// Holds a key for half a second, so that it repeats, lets it go, and says what came of it.
fn press(app: &mut App, key: KeyCode, writes: Key) -> Told {
    *app.world_mut().resource_mut::<Told>() = Told::default();
    send(app, key, writes.clone(), ButtonState::Pressed, false);
    (0..20).for_each(|_| app.update());
    for _ in 0..12 {
        send(app, key, writes.clone(), ButtonState::Pressed, true);
        app.update();
    }
    send(app, key, writes, ButtonState::Released, false);
    (0..3).for_each(|_| app.update());
    std::mem::take(&mut *app.world_mut().resource_mut::<Told>())
}

fn nothing() -> Key {
    Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified)
}

fn letter(sign: &str) -> Key {
    Key::Character(sign.into())
}

fn choose(app: &mut App, control: Control, key: KeyCode) {
    let key = Bound {
        code: format!("{key:?}"),
        label: String::new(),
    };
    app.world_mut().resource_mut::<Options>().0.bind(control, key);
    app.update();
}

fn ask(app: &mut App, control: Control) {
    app.world_mut().resource_mut::<Listening>().0 = Some(control);
    app.update();
}

fn is_asking(app: &App) -> bool {
    app.world().resource::<Listening>().0.is_some()
}

/// The key that is shown for a control in a game in which nothing was changed.
fn usual(control: Control) -> KeyCode {
    keys::from_dom_code(control.usual()[0]).unwrap_or_else(|| panic!("{control:?} has no key"))
}

#[test]
fn every_control_acts_on_the_key_that_was_chosen_for_it_and_no_longer_on_the_old_one() {
    let mut app = whole_game();
    for control in Control::ALL.iter().copied() {
        let old = usual(control);
        let deed = press(&mut app, old, nothing()).game;
        assert!(!deed.is_empty(), "{control:?} does something");
        choose(&mut app, control, KeyCode::Semicolon);
        assert_eq!(
            press(&mut app, KeyCode::Semicolon, letter("ò")).game,
            deed,
            "{control:?}"
        );
        let rest = press(&mut app, old, nothing()).game;
        if old == KeyCode::Escape {
            assert_eq!(rest, deed, "nobody can lock himself out");
        } else {
            assert!(rest.is_empty(), "the old key of {control:?} still says {rest:?}");
        }
        choose(&mut app, control, old);
        assert!(press(&mut app, KeyCode::Semicolon, letter("ò")).game.is_empty());
        assert_eq!(press(&mut app, old, nothing()).game, deed, "{control:?} is back");
    }
}

#[test]
fn two_controls_that_have_swapped_their_keys_do_each_others_work() {
    let mut app = whole_game();
    let [jump, power] = [KeyCode::Space, KeyCode::Tab].map(|key| press(&mut app, key, nothing()).game);
    choose(&mut app, Control::PotereUno, KeyCode::Space);
    assert_eq!(press(&mut app, KeyCode::Space, nothing()).game, power);
    assert_eq!(press(&mut app, KeyCode::Tab, nothing()).game, jump);
    assert_eq!(
        press(&mut app, KeyCode::KeyQ, nothing()).game,
        power,
        "its second key stays"
    );
    choose(&mut app, Control::Schiva, KeyCode::KeyQ);
    assert_eq!(
        press(&mut app, KeyCode::KeyQ, nothing()).game,
        jump,
        "until somebody needs it"
    );
}

/// Keys of every kind: those of the game, those of the menus, one that nobody uses, and those that belong to the browser or the system.
fn all_kinds() -> [(KeyCode, Key, &'static str, bool); 13] {
    [
        (KeyCode::Enter, Key::Enter, "", true),
        (KeyCode::Tab, Key::Tab, "", true),
        (KeyCode::Space, Key::Space, "", true),
        (KeyCode::ArrowUp, Key::ArrowUp, "", true),
        (KeyCode::KeyW, letter("w"), "W", true),
        (KeyCode::KeyM, letter("m"), "M", true),
        (KeyCode::KeyF, letter("f"), "F", true),
        (KeyCode::Semicolon, letter("ò"), "Ò", true),
        (KeyCode::Escape, Key::Escape, "", false),
        (KeyCode::F5, Key::F5, "", false),
        (KeyCode::ControlLeft, Key::Control, "", false),
        (KeyCode::AltLeft, Key::Alt, "", false),
        (KeyCode::SuperLeft, Key::Super, "", false),
    ]
}

/// In the running game, in its pause and in the menu: one answer for the page of the keys, and nobody else hears of the key, neither when it
/// goes down nor while it is held nor afterwards.
#[test]
fn a_key_that_is_asked_for_is_only_heard() {
    let mut app = whole_game();
    for place in ["game", "pause", "menu"] {
        match place {
            "pause" => go_to(&mut app, Phase::Paused),
            "menu" => go_to(&mut app, AppState::MainMenu),
            _ => {}
        }
        for (key, writes, label, is_free) in all_kinds() {
            ask(&mut app, Control::Azione);
            let told = press(&mut app, key, writes.clone());
            assert!(told.is_quiet(), "{key:?} in the {place}: {told:?}");
            let [answer] = &told.heard[..] else {
                panic!("{key:?} in the {place}: {told:?}");
            };
            assert_eq!((answer.label.as_str(), answer.is_free), (label, is_free), "{key:?}");
            if key != KeyCode::SuperLeft {
                assert_eq!(answer.code, format!("{key:?}"));
            }
            let is_settled = is_free || key == KeyCode::Escape;
            assert_eq!(is_asking(&app), !is_settled, "{key:?}");
            app.world_mut().resource_mut::<Listening>().0 = None;
            app.update();
            let told = press(&mut app, key, writes);
            assert_eq!((told.heard.len(), told.menus.len()), (0, 1), "{key:?} is itself again");
        }
    }
}

/// A key that is held repeats itself every 30 to 40 ms, so the last repetition often comes in the same frame in which the key goes up.
#[test]
fn an_answer_that_repeats_and_goes_up_within_one_frame_is_only_heard() {
    let mut app = whole_game();
    go_to(&mut app, AppState::MainMenu);
    for (key, writes, ..) in all_kinds() {
        *app.world_mut().resource_mut::<Told>() = Told::default();
        ask(&mut app, Control::Schermo);
        send(&mut app, key, writes.clone(), ButtonState::Pressed, false);
        (0..3).for_each(|_| app.update());
        send(&mut app, key, writes.clone(), ButtonState::Pressed, true);
        send(&mut app, key, writes, ButtonState::Released, false);
        (0..3).for_each(|_| app.update());
        let told = app.world().resource::<Told>();
        assert_eq!(told.heard.len(), 1, "{key:?}: {told:?}");
        assert!(told.is_quiet(), "{key:?}: {told:?}");
        app.world_mut().resource_mut::<Listening>().0 = None;
        app.update();
    }
}

/// Everything that the engine says about the keys, by their place and by what they write: which are down, went down, went up.
fn known(app: &App) -> [Vec<String>; 6] {
    fn names<'a, T: std::fmt::Debug + 'a>(keys: impl Iterator<Item = &'a T>) -> Vec<String> {
        let mut names: Vec<_> = keys.map(|key| format!("{key:?}")).collect();
        names.sort();
        names
    }
    let places = app.world().resource::<ButtonInput<KeyCode>>();
    let signs = app.world().resource::<ButtonInput<Key>>();
    [
        names(places.get_pressed()),
        names(places.get_just_pressed()),
        names(places.get_just_released()),
        names(signs.get_pressed()),
        names(signs.get_just_pressed()),
        names(signs.get_just_released()),
    ]
}

/// A frame may be long, and the keys do not wait for it. However their events fall into frames, the engine knows what it would know if
/// nobody had typed the answer, and the next press of the same key counts again.
#[test]
fn in_whatever_frames_an_answer_comes_the_engine_does_not_hear_of_it() {
    use ButtonState::{Pressed, Released};
    // The answer is held until it repeats. Then comes the same key once more.
    const EVENTS: [(ButtonState, bool); 7] = [
        (Pressed, false),
        (Pressed, true),
        (Pressed, true),
        (Released, false),
        (Pressed, false),
        (Pressed, true),
        (Released, false),
    ];
    const ANSWER: usize = 4;
    let (mut asked, mut other) = (whole_game(), whole_game());
    for cuts in 0..1_u32 << (EVENTS.len() - 1) {
        let ends_a_frame = |event: usize| cuts >> event & 1 == 1 || event == EVENTS.len() - 1;
        // Two presses in one frame are one answer.
        let is_one = !(0..ANSWER).any(ends_a_frame);
        ask(&mut asked, Control::Viaggio);
        other.update();
        for (event, (state, repeat)) in EVENTS.into_iter().enumerate() {
            send(&mut asked, KeyCode::KeyG, letter("g"), state, repeat);
            if event >= ANSWER && !is_one {
                send(&mut other, KeyCode::KeyG, letter("g"), state, repeat);
            }
            if ends_a_frame(event) {
                asked.update();
                other.update();
                assert_eq!(known(&asked), known(&other), "frames {cuts:06b}, after event {event}");
            }
        }
        assert!(!is_asking(&asked));
    }
}

/// Enter opens the question, is held for a while, and goes up. Only then a key can be chosen, and be it Enter again.
#[test]
fn the_key_that_opens_the_question_is_not_the_answer() {
    /// A row of the page of the keys.
    fn open(keys: Res<ButtonInput<KeyCode>>, mut listening: ResMut<Listening>, mut opened: Local<u32>) {
        if listening.0.is_none() && keys.just_pressed(KeyCode::Enter) {
            *opened += 1;
            listening.0 = Some(Control::Azione);
        }
    }
    let mut app = whole_game();
    go_to(&mut app, AppState::MainMenu);
    app.add_systems(Update, open.after(settle));
    for _ in 0..3 {
        let told = press(&mut app, KeyCode::Enter, Key::Enter);
        assert_eq!((told.menus.len(), told.heard.len()), (1, 0));
        assert!(is_asking(&app));
        let told = press(&mut app, KeyCode::Enter, Key::Enter);
        assert_eq!((told.menus.len(), told.heard.len()), (0, 1));
        assert!(!is_asking(&app), "an answer that is held too long does not ask again");
    }
}

/// Whoever changes to another window lets the key go there.
#[test]
fn a_chosen_key_works_even_if_nobody_says_that_it_went_up() {
    let mut app = whole_game();
    ask(&mut app, Control::Azione);
    send(&mut app, KeyCode::Enter, Key::Enter, ButtonState::Pressed, false);
    (0..3).for_each(|_| app.update());
    assert!(!is_asking(&app));
    assert!(app.world().resource::<Told>().is_quiet());
    for _ in 0..2 {
        let told = press(&mut app, KeyCode::Enter, Key::Enter);
        assert_eq!(
            (told.menus.len(), told.heard.len(), told.game.len()),
            (1, 0, 1),
            "{told:?}"
        );
    }
}

/// A page that hangs for a moment, and somebody who hits two keys at once.
#[test]
fn one_question_gets_one_answer() {
    let mut app = whole_game();
    ask(&mut app, Control::Azione);
    for key in [KeyCode::F5, KeyCode::KeyJ, KeyCode::KeyK, KeyCode::Escape] {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            send(&mut app, key, nothing(), state, false);
        }
    }
    app.update();
    let told = app.world().resource::<Told>();
    let heard: Vec<_> = told.heard.iter().map(|key| (key.code.as_str(), key.is_free)).collect();
    assert_eq!(heard, [("F5", false), ("KeyJ", true)]);
    assert!(told.is_quiet(), "{told:?}");
}

/// Whoever gives F to "Attacca, afferra, parla" gets Enter for the full screen. In the menus it confirms all the same.
#[test]
fn on_a_page_enter_and_the_arrows_never_change_the_full_screen() {
    let keys = [
        KeyCode::Enter,
        KeyCode::NumpadEnter,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ];
    for key in keys {
        let mut app = whole_game();
        choose(&mut app, Control::Schermo, key);
        assert_eq!(
            press(&mut app, key, nothing()).game,
            ["full screen"],
            "{key:?} in the forest"
        );
        for (state, phase) in [
            (AppState::InGame, Some(Phase::Paused)),
            (AppState::InGame, Some(Phase::Talking)),
            (AppState::MainMenu, None),
        ] {
            go_to(&mut app, state);
            if let Some(phase) = phase {
                go_to(&mut app, phase);
            }
            let told = press(&mut app, key, nothing());
            assert!(told.game.is_empty(), "{key:?} on a page, {phase:?}: {told:?}");
            assert_eq!(told.menus, [key], "the page has to hear it");
        }
    }
    // Any other key does it everywhere.
    let mut app = whole_game();
    go_to(&mut app, Phase::Paused);
    assert_eq!(press(&mut app, KeyCode::KeyF, letter("f")).game, ["full screen"]);
}

/// Whoever gives F to the roll gets Space for the full screen, and whoever runs with E, S, D and F gets one of W, A, S and D. On every page Space
/// confirms and those four move the light, just as Enter and the arrows do (`WAYS` and `use_keys` in crates/ui/src/items.rs).
#[test]
fn on_a_page_space_and_the_four_letters_do_not_change_the_full_screen_either() {
    let mut wrong = Vec::new();
    for (control, key) in [
        (Control::Schiva, KeyCode::Space),
        (Control::Avanti, KeyCode::KeyW),
        (Control::Sinistra, KeyCode::KeyA),
        (Control::Indietro, KeyCode::KeyS),
        (Control::Destra, KeyCode::KeyD),
    ] {
        let mut app = whole_game();
        // The two change places.
        choose(&mut app, control, KeyCode::KeyF);
        go_to(&mut app, Phase::Paused);
        let told = press(&mut app, key, nothing());
        assert_eq!(told.menus, [key], "the page has to hear it");
        if !told.game.is_empty() {
            wrong.push((key, told.game));
        }
    }
    assert!(wrong.is_empty(), "on the page of the pause: {wrong:?}");
}
