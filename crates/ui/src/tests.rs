//! Plays through the menus without a window and without a graphics card, with the keyboard only and with the pointer only.

use std::time::Duration;

use bevy::audio::AudioPlugin;
use bevy::camera::RenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::MouseButtonInput;
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuSettings;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::UiGlobalTransform;
use bevy::window::{ExitCondition, PrimaryWindow, WindowEvent, WindowResolution};
use bevy::winit::WinitPlugin;
use ts_contracts::{
    AppState, ContractsPlugin, FrameInput, Game, Keep, Loading, MainCamera, Options, Overwrite, Phase, Realm, Respawn,
    SaveTrouble, SavedGame, Saving, course,
};
use ts_core::{Difficulty, HeroId, Progress};

use super::*;
use crate::flow::Pages;
use crate::items::Shine;
use crate::look::GOLD;

/// What the interface has asked the others for.
#[derive(Resource, Default, Debug, PartialEq, Eq)]
struct Asked {
    keeps: usize,
    respawns: usize,
    overwrites: usize,
}

fn listen(
    mut asked: ResMut<Asked>,
    mut keeps: MessageReader<Keep>,
    mut respawns: MessageReader<Respawn>,
    mut overwrites: MessageReader<Overwrite>,
) {
    asked.keeps += keeps.read().count();
    asked.respawns += respawns.read().count();
    asked.overwrites += overwrites.read().count();
}

struct Player(App);

impl Player {
    /// Waits until the title is there.
    fn new(saved: Option<Progress>) -> Self {
        let window = WindowPlugin {
            primary_window: Some(Window {
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            exit_condition: ExitCondition::DontExit,
            ..default()
        };
        let render = RenderPlugin {
            render_creation: WgpuSettings {
                backends: None,
                ..default()
            }
            .into(),
            ..default()
        };
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(window)
                .set(render)
                .disable::<WinitPlugin>()
                .disable::<AudioPlugin>()
                .disable::<bevy::log::LogPlugin>(),
        )
        .add_plugins((ContractsPlugin, UiPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / 60))
        .insert_resource(SavedGame(saved))
        .insert_resource(course().0)
        .init_resource::<Asked>()
        .add_systems(Update, listen.after(ShowSet::Interface));
        app.world_mut().spawn((MainCamera, Camera3d::default()));
        app.finish();
        app.cleanup();
        let mut player = Self(app);
        assert!(!player.0.world().resource::<Loading>().is_done());
        player.wait(1.0);
        assert_eq!(player.state(), AppState::Title);
        player
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0).ceil() as u32 {
            self.0.update();
        }
    }

    /// Moves one key.
    fn key(&mut self, key_code: KeyCode, state: ButtonState) {
        self.0.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        self.0.update();
    }

    /// Presses one key after the other and gives every page time to appear.
    fn press(&mut self, keys: &[KeyCode]) {
        for key_code in keys {
            self.key(*key_code, ButtonState::Pressed);
            self.key(*key_code, ButtonState::Released);
            self.wait(1.0);
        }
    }

    /// Places of the text in the window, in logical pixels.
    fn find(&mut self, words: &str) -> Option<Vec2> {
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>();
        let found = texts
            .iter(world)
            .find(|(text, .., visibility)| text.0 == words && visibility.get());
        found.map(|(_, node, transform, _)| transform.translation * node.inverse_scale_factor())
    }

    fn point(&mut self, place: Vec2) {
        let world = self.0.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        world.write_message(WindowEvent::CursorMoved(CursorMoved {
            window,
            position: place,
            delta: Some(Vec2::ONE),
        }));
        self.0.update();
        self.0.update();
    }

    /// Clicks the middle of a text, as a hand would.
    fn click(&mut self, words: &str) {
        let place = self
            .find(words)
            .unwrap_or_else(|| panic!("nowhere on the screen: {words}"));
        self.point(place);
        self.click_here();
    }

    fn click_here(&mut self) {
        self.tap();
        self.wait(1.0);
    }

    /// A click where the pointer is.
    fn tap(&mut self) {
        let world = self.0.world_mut();
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .unwrap();
        for state in [ButtonState::Pressed, ButtonState::Released] {
            self.0
                .world_mut()
                .write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    button: MouseButton::Left,
                    state,
                    window,
                }));
            self.0.update();
        }
    }

    /// The words that are lit.
    fn lit(&mut self) -> Vec<String> {
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &TextColor, &Shine)>();
        let lit = texts.iter(world).filter(|(_, color, _)| color.0 == GOLD);
        lit.map(|(text, ..)| text.0.clone()).collect()
    }

    /// The answer of the store arrives.
    fn find_saved(&mut self, saved: Option<Progress>, trouble: SaveTrouble) {
        self.0.insert_resource(SavedGame(saved)).insert_resource(trouble);
        self.wait(0.5);
    }

    fn get<R: Resource>(&self) -> &R {
        self.0.world().resource::<R>()
    }

    fn state(&self) -> AppState {
        *self.get::<State<AppState>>().get()
    }

    fn phase(&self) -> Phase {
        *self.get::<State<Phase>>().get()
    }

    fn page(&self) -> Option<flow::Page> {
        self.get::<Pages>().top()
    }

    fn game(&self) -> &Progress {
        &self.get::<Game>().0
    }

    /// What happens in the game, decided by others, with time to read the page that comes.
    fn turn(&mut self, phase: Phase) {
        self.0.world_mut().resource_mut::<NextState<Phase>>().set(phase);
        self.wait(3.0);
    }

    /// Seconds until the text can be seen.
    fn time_until(&mut self, words: &str) -> f32 {
        for frame in 0..600 {
            if self.find(words).is_some() {
                return frame as f32 / 60.0;
            }
            self.0.update();
        }
        panic!("it never appears: {words}");
    }

    /// As `ts_input` does it in the game, where Esc is not for the menus.
    fn interrupt(&mut self) {
        self.0.world_mut().resource_mut::<FrameInput>().is_interrupted = true;
        self.0.update();
        self.0.world_mut().resource_mut::<FrameInput>().is_interrupted = false;
        self.wait(0.5);
    }
}

fn saved() -> Progress {
    let mut progress = Progress::new(HeroId::Iara, Difficulty::Medio, 5);
    progress.level = 3;
    progress.seeds_found = 0b1;
    progress
}

use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, KeyP, Space};

#[test]
fn a_new_game_with_the_keyboard_only() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    assert_eq!(player.state(), AppState::MainMenu);
    assert_eq!(player.find("Continua"), None, "there is nothing to go on with");
    player.press(&[Enter]);
    assert_eq!(player.state(), AppState::CharacterSelect);
    player.press(&[ArrowDown, ArrowDown, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Trial));
    // Easy comes first. One step further is medium.
    player.press(&[ArrowDown, Enter]);
    assert_eq!((player.state(), player.phase()), (AppState::InGame, Phase::Running));
    assert_eq!(
        (player.game().hero, player.game().difficulty),
        (HeroId::Iara, Difficulty::Medio)
    );
    assert_eq!(player.get::<Options>().0.difficulty, Difficulty::Medio);
    assert_eq!(player.page(), None, "nothing is in the way");
}

#[test]
fn a_new_game_with_the_pointer_only() {
    let mut player = Player::new(None);
    player.point(Vec2::new(300.0, 500.0));
    player.click_here();
    assert_eq!(player.state(), AppState::MainMenu);
    player.click("Nuova partita");
    player.click("Zeno");
    assert_eq!(player.page(), Some(flow::Page::Trial));
    player.click("Indietro");
    assert_eq!(player.page(), Some(flow::Page::Heroes));
    player.click("Toro");
    player.click("Difficile");
    assert_eq!(player.phase(), Phase::Running);
    assert_eq!(
        (player.game().hero, player.game().difficulty),
        (HeroId::Toro, Difficulty::Difficile)
    );
}

#[test]
fn a_saved_game_goes_on_and_is_not_lost_without_a_question() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, ArrowDown, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Replace));
    // No is the first answer, and Esc says no as well.
    player.press(&[Enter]);
    assert_eq!(player.page(), Some(flow::Page::Menu));
    player.press(&[Enter, Escape]);
    assert_eq!(player.page(), Some(flow::Page::Menu));
    player.press(&[Enter, ArrowRight, Enter]);
    assert_eq!(player.state(), AppState::CharacterSelect);
    player.press(&[Escape]);
    assert_eq!(player.state(), AppState::MainMenu);
    player.press(&[Enter]);
    assert_eq!(player.phase(), Phase::Running);
    assert_eq!(*player.game(), saved());
}

#[test]
fn a_pause_offers_everything_and_leaving_saves() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.interrupt();
    assert_eq!(player.phase(), Phase::Paused);
    player.press(&[Escape]);
    assert_eq!(player.phase(), Phase::Running);
    player.interrupt();
    player.press(&[KeyP]);
    assert_eq!(player.phase(), Phase::Running);
    player.interrupt();
    player.press(&[ArrowDown, Space]);
    assert_eq!(player.get::<Asked>().keeps, 1);
    // Superpowers and controls are only read. The way back is Esc or Enter.
    player.click("Superpoteri");
    assert_eq!(player.page(), Some(flow::Page::Powers));
    player.press(&[Enter]);
    player.click("Comandi");
    assert_eq!(player.page(), Some(flow::Page::Controls));
    player.press(&[Escape]);
    assert_eq!(
        (player.page(), player.phase()),
        (Some(flow::Page::Pause), Phase::Paused)
    );
    player.press(&[ArrowDown, Enter]);
    assert_eq!(player.state(), AppState::MainMenu);
    assert_eq!(player.get::<Asked>().keeps, 2);
}

#[test]
fn options_change_with_arrows_and_pointer() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.interrupt();
    player.click("Opzioni");
    assert_eq!(player.page(), Some(flow::Page::Options));
    // The running game is on medium, although the last choice for a new game was easy.
    for (key, difficulty) in [
        (ArrowRight, Difficulty::Difficile),
        (ArrowLeft, Difficulty::Medio),
        (ArrowLeft, Difficulty::Facile),
    ] {
        player.press(&[key]);
        assert_eq!(player.game().difficulty, difficulty);
        assert_eq!(player.get::<Options>().0.difficulty, difficulty);
    }
    player.press(&[ArrowDown, ArrowDown, ArrowDown, ArrowLeft, ArrowLeft]);
    assert!((player.get::<Options>().0.volume - 0.6).abs() < 1e-3);
    player.click("Priorità");
    assert!(!player.get::<Options>().0.is_smooth);
    player.press(&[ArrowUp, Enter]);
    assert_eq!(player.get::<Options>().0.quality, ts_core::Quality::Basso);
    player.click("Schermo intero");
    let world = player.0.world_mut();
    let window = world.query::<&Window>().single(world).unwrap();
    assert_ne!(window.mode, bevy::window::WindowMode::Windowed);
    player.press(&[Escape, Escape]);
    assert_eq!(player.phase(), Phase::Running);
}

#[test]
fn whoever_falls_goes_on_from_the_altar() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.turn(Phase::Fallen);
    assert_eq!(player.page(), Some(flow::Page::Fallen));
    player.press(&[Escape]);
    assert_eq!(player.phase(), Phase::Fallen, "there is only one way on");
    player.press(&[Enter]);
    assert_eq!((player.get::<Asked>().respawns, player.phase()), (1, Phase::Running));
    player.turn(Phase::Fallen);
    player.click("Continua dall'ultimo Altare");
    assert_eq!((player.get::<Asked>().respawns, player.phase()), (2, Phase::Running));
}

#[test]
fn the_ending_lets_the_player_stay_or_go() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.turn(Phase::Won);
    assert_eq!(player.page(), Some(flow::Page::Won));
    player.click("Resta nella foresta");
    assert_eq!(player.phase(), Phase::Running);
    player.turn(Phase::Won);
    player.press(&[Enter]);
    assert_eq!(player.state(), AppState::MainMenu);
    assert_eq!(player.get::<Asked>().keeps, 1);
}

#[test]
fn a_conflict_is_asked_once_and_with_the_game_at_rest() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    let conflict = |player: &mut Player| {
        *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
        player.wait(2.0);
        assert_eq!(
            (player.page(), player.phase()),
            (Some(flow::Page::Conflict), Phase::Paused)
        );
    };
    conflict(&mut player);
    player.press(&[Escape]);
    assert_eq!(player.page(), Some(flow::Page::Conflict), "it needs an answer");
    player.press(&[ArrowRight, Enter]);
    assert_eq!(player.get::<Asked>().overwrites, 1);
    assert_eq!(player.page(), Some(flow::Page::Pause));
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Idle;
    player.press(&[Escape]);
    conflict(&mut player);
    // No is the first answer: whoever is not sure replaces nothing.
    player.press(&[Enter]);
    assert_eq!(player.state(), AppState::MainMenu);
    assert_eq!(
        *player.get::<Asked>(),
        Asked {
            keeps: 0,
            respawns: 0,
            overwrites: 1
        }
    );
}

#[test]
fn the_hero_on_show_stands_on_the_ground_in_front_of_the_camera() {
    let mut player = Player::new(None);
    player.press(&[Enter, Enter, ArrowDown]);
    let world = player.0.world_mut();
    let camera = world
        .query_filtered::<&GlobalTransform, With<MainCamera>>()
        .single(world)
        .unwrap()
        .translation();
    let (figure, place) = world
        .query::<(&ts_contracts::Figure, &Transform)>()
        .single(world)
        .unwrap();
    assert_eq!(figure.hero, HeroId::Toro);
    let place = place.translation;
    assert!(((place - camera).with_y(0.0).length() - 3.5).abs() < 1e-3);
    let ground = world.resource::<Realm>().solids.ground(place.x, place.z);
    assert!((place.y - ground).abs() < 1e-4);
    player.press(&[Escape]);
    let world = player.0.world_mut();
    assert_eq!(world.query::<&ts_contracts::Figure>().iter(world).count(), 0);
}

#[test]
fn everything_fits_on_every_screen() {
    let mut player = Player::new(Some(saved()));
    for (width, height) in [(1280, 720), (1280, 960), (3840, 2160), (2560, 1080), (1024, 768)] {
        let world = player.0.world_mut();
        let image = Image::new_target_texture(
            width,
            height,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        );
        let image = world.resource_mut::<Assets<Image>>().add(image);
        let camera = world
            .query_filtered::<Entity, With<MainCamera>>()
            .single(world)
            .unwrap();
        world
            .entity_mut(camera)
            .insert((RenderTarget::Image(image.into()), IsDefaultUiCamera));
        let size = Vec2::new(width as f32, height as f32);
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
            let world = player.0.world_mut();
            let mut texts = world.query::<(&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>();
            for (text, node, transform, visibility) in texts.iter(world) {
                let half = 0.5 * node.size();
                let place = transform.translation;
                let is_inside = (place - half).cmpge(Vec2::ZERO).all() && (place + half).cmple(size).all();
                assert!(
                    is_inside || !visibility.get(),
                    "{name} in {size}: \"{}\" at {place} with {}",
                    text.0,
                    node.size()
                );
            }
        }
        player.press(&[Escape, Escape]);
        player
            .0
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Title);
        player.wait(0.5);
    }
}

/// Something other than the player opens a page in the middle of the game, where Enter is the key to strike with. The next stroke comes a fifth
/// of a second later, before anybody can have read a word.
fn strike_on(player: &mut Player) {
    player.wait(0.2);
    player.press(&[Enter]);
}

#[test]
fn the_enter_of_a_fight_does_not_skip_the_defeat() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player
        .0
        .world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Fallen);
    strike_on(&mut player);
    assert_eq!(
        (player.get::<Asked>().respawns, player.phase()),
        (0, Phase::Fallen),
        "\"Sei caduta\" was never on the screen"
    );
}

#[test]
fn an_impatient_enter_does_not_skip_the_ending() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Won);
    strike_on(&mut player);
    assert_eq!(player.state(), AppState::InGame, "the epilogue was never on the screen");
}

#[test]
fn the_enter_of_a_fight_does_not_answer_a_conflict() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    strike_on(&mut player);
    assert_eq!(
        player.page(),
        Some(flow::Page::Conflict),
        "nobody has read the question"
    );
    assert_eq!(
        player.get::<Asked>().overwrites,
        0,
        "the game of the other device is lost"
    );
}

/// The page shows the difficulty of the running game, so an arrow has to go on from there and not from the one in the settings.
#[test]
fn the_difficulty_changes_from_the_one_that_is_shown() {
    let mut game = saved();
    game.difficulty = Difficulty::Difficile;
    let mut player = Player::new(Some(game));
    player.press(&[Enter, Enter]);
    player.interrupt();
    player.click("Opzioni");
    assert!(player.find("Difficile").is_some());
    player.press(&[ArrowRight]);
    assert_eq!(player.game().difficulty, Difficulty::Difficile, "nothing is harder");
    player.press(&[ArrowLeft]);
    assert_eq!(player.game().difficulty, Difficulty::Medio, "one step easier");
}

/// The pointer often lies where a card appears, because "Nuova partita" was there a moment ago.
#[test]
fn a_click_chooses_the_hero_under_a_pointer_that_has_not_moved() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Nuova partita");
    assert_eq!(player.page(), Some(flow::Page::Heroes));
    let here = player.find("Toro").unwrap();
    player.click_here();
    assert_eq!(player.page(), Some(flow::Page::Trial), "the card has been clicked");
    player.press(&[Enter]);
    assert_eq!(
        player.game().hero,
        HeroId::Toro,
        "its card at {here} was under the pointer"
    );
}

/// The second click of a double click, or an impatient Enter, meets the next page while the curtain still hides it.
#[test]
fn nothing_is_chosen_in_the_dark() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    let place = player.find("Nuova partita").unwrap();
    for seconds in [0.1, 0.2, 0.3, 0.4] {
        for is_click in [true, false] {
            player.point(place);
            player.tap();
            player.wait(seconds);
            if is_click {
                player.tap();
            } else {
                player.key(Enter, ButtonState::Pressed);
                player.key(Enter, ButtonState::Released);
            }
            player.wait(1.0);
            assert_eq!(
                player.page(),
                Some(flow::Page::Heroes),
                "nobody has seen the heroes {seconds} s after the first click"
            );
            player.press(&[Escape]);
            assert_eq!(player.page(), Some(flow::Page::Menu));
        }
    }
}

/// A page that comes by itself lets the player read first. Its answers come later, together with the hint that Enter confirms them.
#[test]
fn words_come_first_and_the_answers_with_their_hint_later() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    let ends = [
        (Phase::Fallen, "Sei caduta", "Continua dall'ultimo Altare"),
        (Phase::Won, "Il Cuore della Foresta arde di nuovo", "Torna al menu"),
    ];
    for (phase, words, answer) in ends {
        player.0.world_mut().resource_mut::<NextState<Phase>>().set(phase);
        player.time_until(words);
        assert_eq!(player.find("Conferma"), None, "{phase:?} has nothing to confirm yet");
        assert!(player.time_until(answer) > 0.7, "nobody has read \"{words}\"");
        assert_eq!(player.find("Conferma").is_some(), phase == Phase::Won);
        player.turn(Phase::Running);
    }
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    player.time_until("Un altro dispositivo ha salvato una partita");
    assert_eq!(player.find("Conferma"), None, "the question has no answers yet");
    assert!(player.time_until("No, torna al menu") > 0.7);
    assert!(player.find("Conferma").is_some());
}

/// The arrows and the letters beside them move the hero as well. Whoever still runs when the question comes does not touch its answers.
#[test]
fn a_key_that_is_held_since_the_game_lights_no_other_answer() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.key(KeyCode::KeyW, ButtonState::Pressed);
    player.wait(0.5);
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    for _ in 0..180 {
        player.wait(1.0 / 60.0);
        assert_eq!(player.get::<Pages>().lit(), 0);
    }
    player.key(KeyCode::KeyW, ButtonState::Released);
    player.press(&[ArrowRight]);
    assert_eq!(player.get::<Pages>().lit(), 1, "from now on the keys are for the page");
}

/// An arrow that goes down on a page repeats, also where every step draws the page again.
#[test]
fn a_held_arrow_goes_on_through_a_scale() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    player.press(&[ArrowDown, ArrowDown, ArrowDown]);
    let volume = player.get::<Options>().0.volume;
    player.key(ArrowLeft, ButtonState::Pressed);
    player.wait(0.2);
    let after_one = player.get::<Options>().0.volume;
    assert!((volume - after_one - 0.1).abs() < 0.01, "a short press is one step");
    player.wait(1.3);
    player.key(ArrowLeft, ButtonState::Released);
    assert!(player.get::<Options>().0.volume < volume - 0.35);
}

/// For the player there is one difficulty: what is chosen in the main menu also counts for the saved game.
#[test]
fn the_difficulty_of_the_main_menu_counts_for_the_saved_game() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter]);
    assert!(player.find("Difficoltà: Medio").is_some());
    player.click("Opzioni");
    assert!(
        player.find("Medio").is_some(),
        "the page shows the one of the saved game"
    );
    player.press(&[ArrowRight, Escape]);
    assert!(
        player.find("Difficoltà: Difficile").is_some(),
        "the menu shows what comes"
    );
    player.click("Continua");
    let expected = Progress {
        difficulty: Difficulty::Difficile,
        ..saved()
    };
    assert_eq!(*player.game(), expected);
}

/// Without a saved game it is the first suggestion for the new one.
#[test]
fn the_difficulty_of_the_main_menu_is_suggested_for_a_new_game() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Opzioni");
    player.press(&[ArrowRight, Escape]);
    player.click("Nuova partita");
    player.press(&[Enter, Enter]);
    assert_eq!(player.game().difficulty, Difficulty::Medio);
}

/// The saved game comes from the store, which may be slow. The light stays on the words that the player has chosen.
#[test]
fn the_light_stays_on_its_words_when_the_saved_game_arrives() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    assert_eq!(player.lit(), ["Nuova partita"]);
    player.find_saved(Some(saved()), SaveTrouble::None);
    assert_eq!(player.lit(), ["Continua"], "nobody has touched anything yet");
    for (keys, words) in [
        (&[ArrowDown][..], "Opzioni"),
        (&[ArrowDown, ArrowUp], "Nuova partita"),
        (&[ArrowUp], "Esci"),
    ] {
        player.find_saved(None, SaveTrouble::None);
        player.press(&[Escape]);
        player.0.world_mut().resource_mut::<Pages>().light(1);
        player.press(keys);
        assert_eq!(player.lit(), [words]);
        player.find_saved(Some(saved()), SaveTrouble::None);
        assert_eq!(player.lit(), [words]);
    }
    // The same with the pointer. It rests where the words were.
    player.find_saved(None, SaveTrouble::None);
    let place = player.find("Nuova partita").unwrap();
    player.point(place);
    player.find_saved(Some(saved()), SaveTrouble::None);
    assert_eq!(player.lit(), ["Nuova partita"]);
    // Enter does what is lit, and the arrows go round.
    player.press(&[ArrowUp, ArrowUp, ArrowDown]);
    assert_eq!(player.lit(), ["Continua"]);
    player.press(&[ArrowDown, ArrowDown, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Options));
}

#[test]
fn a_saved_game_that_cannot_be_read_is_explained() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    let titles = [
        "La partita salvata è rovinata",
        "La partita salvata è di una versione più recente",
    ];
    assert_eq!(titles.map(|title| player.find(title)), [None, None]);
    player.find_saved(None, SaveTrouble::Lost);
    assert!(player.find(titles[0]).is_some());
    // A new game takes its place and is saved as always.
    player.press(&[Enter]);
    assert_eq!(player.page(), Some(flow::Page::Heroes));
    player.press(&[Escape]);

    // The one before has taken its place.
    player.find_saved(Some(saved()), SaveTrouble::Restored);
    assert!(player.find("Continua").is_some());
    let note = "L'ultimo salvataggio era rovinato: questa è la copia precedente. Forse mancano gli ultimi minuti.";
    assert!(player.find(note).is_some());
    player.find_saved(Some(saved()), SaveTrouble::None);
    assert_eq!(player.find(note), None);

    // A newer version of the game has written it.
    player.find_saved(None, SaveTrouble::TooNew);
    assert!(player.find(titles[1]).is_some() && player.find("Continua").is_none());
    player.click("Nuova partita");
    assert!(
        player.find("Vuoi giocare senza salvare?").is_some(),
        "this game will not be saved"
    );
    player.press(&[Enter]);
    assert_eq!(player.page(), Some(flow::Page::Menu), "no is the first answer");
    player.press(&[Enter, ArrowRight, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Heroes));
}

/// `ts_net` says it with the type of `ts_contracts`, as it does with the saved game. In the running game nobody writes another one.
#[test]
fn the_menu_hears_from_the_store_why_nothing_goes_on() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.0.insert_resource(ts_contracts::SaveTrouble::Lost);
    player.wait(0.5);
    assert!(player.find("La partita salvata è rovinata").is_some());
}

/// A newer version has written the saved game, so this one stores nothing. What is played all the same can be continued until the program ends
/// (`ts_net`), and no page promises more.
#[test]
fn whoever_plays_without_saving_reads_it_everywhere() {
    let lost = "Questa partita non è salvata: se chiudi il gioco, andrà persa.";
    let promises = ["Quando esci, la partita viene salvata.", "Salva"];
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.find_saved(None, SaveTrouble::TooNew);
    player.press(&[Enter, ArrowRight, Enter, Enter, Enter]);
    assert_eq!(player.phase(), Phase::Running);
    let game = player.game().clone();
    player.interrupt();
    assert!(player.find(lost).is_some());
    assert_eq!(promises.map(|words| player.find(words)), [None, None]);
    player.click("Torna al menu");
    player.find_saved(Some(game.clone()), SaveTrouble::TooNew);
    assert!(player.find(lost).is_some());
    player.click("Nuova partita");
    assert!(player.find("Vuoi iniziare un'altra partita?").is_some());
    assert_eq!(player.find("Sovrascrivere il salvataggio esistente?"), None);
    // No is the first answer, and the game goes on.
    player.press(&[Enter, ArrowUp, Enter]);
    assert_eq!((player.phase(), player.game()), (Phase::Running, &game));

    // The newer version may also come while somebody plays, on another device. The next attempt to save finds it.
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.interrupt();
    assert!(promises.iter().all(|words| player.find(words).is_some()));
    player.find_saved(Some(saved()), SaveTrouble::TooNew);
    assert_eq!(promises.map(|words| player.find(words)), [None, None]);
    assert!(player.find(lost).is_some());
}

/// One seed lies up in the trees. The hint about ladders is gone after some seconds, and whoever looks for it finds it here.
#[test]
fn the_controls_and_the_guide_say_how_to_climb() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Comandi");
    assert_eq!(player.page(), Some(flow::Page::Controls));
    let world = player.0.world_mut();
    let mut texts = world.query::<(&Text, &InheritedVisibility)>();
    let ladders = texts
        .iter(world)
        .filter(|(text, is_seen)| is_seen.get() && text.0.contains("scala di liane") && text.0.contains("sali"));
    assert_eq!(ladders.count(), 1);
    let guide = include_str!("../../../GUIDA.md");
    let mut rows = guide.lines().filter(|line| line.starts_with("| Clic"));
    assert!(rows.any(|row| row.contains("scala di liane") && row.contains("sali")));
}

/// Another source of pictures, sounds or letters has to be named as soon as one of its files is listed.
#[test]
fn the_credits_name_everybody_whose_files_are_used() {
    let mut player = Player::new(None);
    player.press(&[Enter]);
    player.click("Riconoscimenti");
    assert_eq!(player.page(), Some(flow::Page::Credits));
    let world = player.0.world_mut();
    let thanks: Vec<String> = world.query::<&Text>().iter(world).map(|text| text.0.clone()).collect();
    // File, author, address, checksum, licence, use. The tables below it say more about some of the sources.
    let table = include_str!("../../../assets/LICENSES.md").lines();
    let rows = table.map(|line| line.split('|').collect::<Vec<_>>());
    let mut count = 0;
    for row in rows.filter(|row| row.len() == 8 && row[1].starts_with(" `")) {
        let author = row[2].split([',', ';', '(']).next().unwrap().trim();
        assert!(thanks.iter().any(|text| text.contains(author)), "{author}: {thanks:?}");
        count += 1;
    }
    assert!(count > 40, "{count}");
}

/// The engine paints a pixel on a stop between two others twice: a dark line in the ground.
#[test]
fn every_ground_is_painted_in_one_piece() {
    let mut player = Player::new(Some(saved()));
    let check = |player: &mut Player| {
        let world = player.0.world_mut();
        let mut count = 0;
        for BackgroundGradient(layers) in world.query::<&BackgroundGradient>().iter(world) {
            for layer in layers {
                let stops = match layer {
                    Gradient::Linear(gradient) => gradient.stops.len(),
                    Gradient::Radial(gradient) => gradient.stops.len(),
                    Gradient::Conic(gradient) => gradient.stops.len(),
                };
                assert_eq!(stops, 2, "{layer:?}");
                count += 1;
            }
        }
        count
    };
    check(&mut player);
    for keys in [&[Enter][..], &[ArrowDown, Enter, ArrowRight, Enter], &[Escape, Enter]] {
        player.press(keys);
        check(&mut player);
    }
    player.interrupt();
    check(&mut player);
    for phase in [Phase::Fallen, Phase::Won] {
        player.turn(phase);
        assert_eq!(
            check(&mut player),
            1,
            "the light or the dark that rises behind {phase:?}"
        );
    }
}
