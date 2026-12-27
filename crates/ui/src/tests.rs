//! Plays through the menus without a window and without a graphics card, with the keyboard only and with the pointer only.

use std::time::Duration;

use bevy::audio::AudioPlugin;
use bevy::camera::RenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::MouseButtonInput;
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuSettings;
use bevy::text::TextLayoutInfo;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::UiGlobalTransform;
use bevy::window::{ExitCondition, PrimaryWindow, WindowEvent, WindowResolution};
use bevy::winit::WinitPlugin;
use ts_contracts::{
    Answer, AppState, Body, ContractsPlugin, Follow, FrameInput, Game, GoalAt, Hero, Journey, Keep, Landmark, Loading,
    MainCamera, Options, Overwrite, Panel, Person, Phase, Realm, Respawn, SaveTrouble, SavedGame, Saving, Speech, Talk,
    Travel, course,
};
use ts_core::{Bound, Control, Difficulty, Errand, HeroId, PersonId, Progress};

use super::*;
use crate::flow::Pages;
use crate::items::Shine;
use crate::look::GOLD;
use crate::map::Map;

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

/// What the pages have told the story.
#[derive(Resource, Default, Debug)]
struct Told {
    answers: Vec<Answer>,
    follows: Vec<Follow>,
    travels: Vec<Travel>,
}

fn note(
    mut told: ResMut<Told>,
    mut answers: MessageReader<Answer>,
    mut follows: MessageReader<Follow>,
    mut travels: MessageReader<Travel>,
) {
    told.answers.extend(answers.read());
    told.follows.extend(follows.read());
    told.travels.extend(travels.read());
}

mod own;
mod tongue;
mod touch;

struct Player(App);

impl Player {
    /// Waits until the title is there.
    fn new(saved: Option<Progress>) -> Self {
        let mut player = Self::begin(saved);
        assert!(!player.get::<Loading>().is_done());
        player.wait(1.0);
        assert_eq!(player.state(), AppState::Title);
        player
    }

    /// The program has just started. Nothing has been drawn yet.
    fn begin(saved: Option<Progress>) -> Self {
        tongue::begin();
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
        .insert_resource(Map::small())
        .init_resource::<Asked>()
        .init_resource::<Told>()
        .add_systems(Update, (listen, note).after(ShowSet::Interface));
        app.world_mut().spawn((MainCamera, Camera3d::default()));
        app.finish();
        app.cleanup();
        Self(app)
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

    /// Place of the text in the window, in logical pixels.
    fn find(&mut self, words: &str) -> Option<Vec2> {
        self.places(words).first().copied()
    }

    /// Every place where this text stands, in no order.
    fn places(&mut self, words: &str) -> Vec<Vec2> {
        let words = tongue::now(words);
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>();
        let seen = texts
            .iter(world)
            .filter(|(text, .., visibility)| visibility.get() && words.contains(&text.0));
        seen.map(|(_, node, transform, _)| transform.translation * node.inverse_scale_factor())
            .collect()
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
            let input = MouseButtonInput {
                button: MouseButton::Left,
                state,
                window,
            };
            // A real window sends both: this one for `ButtonInput`, and that one for the pointers of the engine.
            let world = self.0.world_mut();
            world.write_message(input);
            world.write_message(WindowEvent::MouseButtonInput(input));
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

    /// The key of this page, while the game runs.
    fn ask_for(&mut self, panel: Panel) {
        self.0.world_mut().resource_mut::<FrameInput>().panel = Some(panel);
        self.0.update();
        self.0.world_mut().resource_mut::<FrameInput>().panel = None;
        self.wait(0.5);
    }

    /// Mirta says something, as `ts_story` does it.
    fn hear(&mut self, text: &'static str, answers: &[&'static str]) {
        self.0.insert_resource(Talk(Some(Speech {
            who: PersonId::Mirta,
            text,
            answers: answers.to_vec(),
        })));
        if self.phase() != Phase::Talking {
            self.0
                .world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(Phase::Talking);
        }
    }

    /// Everything is drawn into a picture of this size from now on.
    fn look_at(&mut self, (width, height): (u32, u32)) {
        let world = self.0.world_mut();
        let format = bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb;
        let image = Image::new_target_texture(width, height, format, None);
        let image = world.resource_mut::<Assets<Image>>().add(image);
        let camera = world
            .query_filtered::<Entity, With<MainCamera>>()
            .single(world)
            .unwrap();
        world
            .entity_mut(camera)
            .insert((RenderTarget::Image(image.into()), IsDefaultUiCamera));
        self.0.update();
    }

    /// All words have the room that their lines need.
    fn check_that_all_is_written(&mut self, name: &str) {
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &TextLayoutInfo, &InheritedVisibility)>();
        let seen = texts
            .iter(world)
            .filter(|(text, .., visibility)| visibility.get() && !text.0.is_empty());
        for (text, node, letters, _) in seen {
            let [has, needs] = [node.size().y, letters.size.y];
            assert!(
                has > 1.0 && has > needs - 2.0,
                "{name}: \"{}\" has {has} of {needs} pixels",
                text.0
            );
        }
    }

    /// No words that can be seen reach over the edge of the picture.
    fn check_that_all_fits(&mut self, name: &str, (width, height): (u32, u32)) {
        self.check_that_all_is_written(name);
        let size = Vec2::new(width as f32, height as f32);
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>();
        let mut count = 0;
        for (text, node, transform, _) in texts.iter(world).filter(|(.., visibility)| visibility.get()) {
            let half = 0.5 * node.size();
            let place = transform.translation;
            let is_inside = (place - half).cmpge(Vec2::ZERO).all() && (place + half).cmple(size).all();
            assert!(
                is_inside,
                "{name} in {size}: \"{}\" at {place} with {}",
                text.0,
                node.size()
            );
            count += 1;
        }
        assert!(count > 1, "{name} shows nothing");
    }

    fn write_larger(&mut self, has_large_texts: bool) {
        let mut options = self.0.world_mut().resource_mut::<Options>();
        options.0.has_large_texts = has_large_texts;
        self.wait(0.1);
    }

    /// The answers that the story has got since the last look.
    fn answers(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.0.world_mut().resource_mut::<Told>().answers)
    }

    /// The quests that the player has chosen for the compass since the last look.
    fn follows(&mut self) -> Vec<Follow> {
        std::mem::take(&mut self.0.world_mut().resource_mut::<Told>().follows)
    }

    /// These quests are open, and the others are finished.
    fn accept(&mut self, open: &[&str]) {
        let errands = ts_quests::quests().iter().map(|quest| Errand {
            name: quest.name.into(),
            step: if open.contains(&quest.name) { 0 } else { Errand::DONE },
            count: 0,
        });
        self.0.world_mut().resource_mut::<Game>().0.errands = errands.collect();
    }
}

fn saved() -> Progress {
    let mut progress = Progress::new(HeroId::Iara, Difficulty::Medio, 5);
    progress.level = 3;
    progress.seeds_found = 0b1;
    progress
}

use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, KeyM, KeyP, Space};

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
    // The controls are only read. The way back is Esc or Enter.
    player.click("Superpoteri");
    assert_eq!(player.page(), Some(flow::Page::Powers));
    player.press(&[Escape]);
    for back in [Escape, Enter] {
        player.click("Comandi");
        assert_eq!(player.page(), Some(flow::Page::Controls));
        player.press(&[back]);
    }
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
    player.press(&[ArrowDown]);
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
    player.click("Immagine");
    player.click("Priorità");
    assert!(!player.get::<Options>().0.is_smooth);
    player.press(&[ArrowUp, Enter]);
    assert_eq!(player.get::<Options>().0.quality, ts_core::Quality::Basso);
    player.click("Schermo intero");
    let world = player.0.world_mut();
    let window = world.query::<&Window>().single(world).unwrap();
    assert_ne!(window.mode, bevy::window::WindowMode::Windowed);
    player.press(&[ArrowUp, ArrowLeft, ArrowLeft]);
    assert!((player.get::<Options>().0.camera_shake - 0.4).abs() < 1e-3);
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

/// What `ts_net` says at the end of a frame, whenever the other computer has answered.
fn refuse(player: &mut Player) {
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
}

/// Over a slow network the answer comes at any moment. The question was asked once, and gone if something cleared the pages in the next frames:
/// from then on nothing was saved, and nobody said so.
#[test]
fn the_question_about_another_device_stays_until_it_is_answered() {
    let ways: [(&str, fn(&mut Player), &str, AppState); 2] = [
        (
            "to the menu",
            |player| player.interrupt(),
            "Torna al menu",
            AppState::MainMenu,
        ),
        (
            "to the altar",
            |player| player.turn(Phase::Fallen),
            "Continua dall'ultimo Altare",
            AppState::InGame,
        ),
    ];
    for (way, begin, choice, state) in ways {
        for frames in [0, 4, 8, 12, 16, 40] {
            let mut player = Player::new(Some(saved()));
            player.press(&[Enter, Enter]);
            begin(&mut player);
            let place = player.find(choice).unwrap_or_else(|| panic!("nowhere: {choice}"));
            player.point(place);
            player.tap();
            for _ in 0..frames {
                player.0.update();
            }
            refuse(&mut player);
            player.wait(4.0);
            assert_eq!(
                (player.state(), player.page()),
                (state, Some(flow::Page::Conflict)),
                "{way}, {frames} frames after the choice"
            );
            assert_eq!(player.get::<Asked>().respawns, usize::from(state == AppState::InGame));
            // Whoever says what he wants is not asked again.
            player.press(&[ArrowRight, Enter]);
            player.wait(1.0);
            assert_eq!(player.get::<Asked>().overwrites, 1);
            assert_ne!(player.page(), Some(flow::Page::Conflict), "{way}: it is answered");
        }
    }
    // The pause ends in the same frame.
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player.interrupt();
    player.key(Escape, ButtonState::Pressed);
    refuse(&mut player);
    player.key(Escape, ButtonState::Released);
    player.wait(2.0);
    assert_eq!(
        (player.page(), player.phase()),
        (Some(flow::Page::Conflict), Phase::Paused)
    );
}

/// Nobody tells of a defeat twice. If the pause for the question took its place, the hero lay dead in a game that went on.
#[test]
fn a_defeat_comes_before_the_question_about_another_device() {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    // As `ts_combat` does it: in a step of the simulation, when the phase of this frame has begun and nobody has asked yet.
    let fall = |mut next: ResMut<NextState<Phase>>| next.set(Phase::Fallen);
    player.0.add_systems(FixedUpdate, fall.run_if(run_once));
    refuse(&mut player);
    player.wait(3.0);
    assert_eq!(
        (player.page(), player.phase()),
        (Some(flow::Page::Conflict), Phase::Fallen)
    );
    player.press(&[ArrowRight, Enter]);
    assert_eq!(player.page(), Some(flow::Page::Fallen));
    player.wait(3.0);
    player.press(&[Enter]);
    assert_eq!((player.get::<Asked>().respawns, player.phase()), (1, Phase::Running));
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
    let screens = [
        (1280, 720, false),
        (1280, 960, false),
        (3840, 2160, false),
        (2560, 1080, false),
        (1024, 768, false),
        // For players who want larger texts
        (1280, 720, true),
        (915, 412, true),
    ];
    for (width, height, has_large_texts) in screens {
        player.look_at((width, height));
        player.write_larger(has_large_texts);
        for (keys, name) in [
            (&[Enter][..], "menu"),
            (&[ArrowDown, Enter], "question"),
            (&[Escape, ArrowDown, Enter], "options, game"),
            (&[ArrowRight], "options, picture"),
            (&[ArrowRight], "options, sound"),
            (&[ArrowRight], "options, keys"),
            (&[ArrowRight], "options, language"),
            (&[Escape, ArrowDown, Enter], "superpowers"),
            (&[ArrowRight], "superpowers of another one"),
            (&[ArrowRight], "superpowers of a third one"),
            (&[ArrowLeft, ArrowLeft, ArrowLeft], "superpowers of the first one"),
            (&[Escape, ArrowDown, Enter], "controls"),
            (&[Escape, ArrowDown, Enter], "credits"),
            (
                &[Escape, ArrowUp, ArrowUp, ArrowUp, ArrowUp, Enter, ArrowRight, Enter],
                "heroes",
            ),
            (&[Enter], "difficulty"),
        ] {
            player.press(keys);
            player.check_that_all_fits(name, (width, height));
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
    player.press(&[ArrowDown, ArrowRight]);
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
    player.click("Suono");
    player.press(&[ArrowDown]);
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
    player.press(&[ArrowDown, ArrowRight, Escape]);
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
    player.press(&[ArrowDown, ArrowRight, Escape]);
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

/// The guide in the language of this process.
pub fn guide() -> &'static str {
    tongue::begin();
    match ts_i18n::language() {
        ts_i18n::Language::It => include_str!("../../../GUIDA.md"),
        ts_i18n::Language::En => include_str!("../../../GUIDE.md"),
        ts_i18n::Language::Es => include_str!("../../../GUIA.md"),
    }
}

/// Word for word, so that nobody looks for a page or an enemy that has another name in the game. `tongue` runs this in every language.
#[test]
fn the_guide_calls_everything_by_its_name() {
    let guide = guide();
    let is_named = |key: ts_i18n::Key| {
        let name = ts_i18n::text(key);
        assert!(guide.contains(name.trim_end_matches('.')), "{}: {name}", key.name());
    };
    let mut count = 0;
    for key in ts_i18n::keys() {
        let name = key.name();
        let is_in_the_guide = match name.split('-').collect::<Vec<_>>()[..] {
            ["eroe" | "persona", _] | ["eroe" | "persona", _, "ruolo"] | ["arma" | "dono", _] => true,
            // These three have no body yet.
            ["nemico", enemy] => !["pianta_carnivora", "torretta_laser", "troll_di_pietra"].contains(&enemy),
            ["difficolta", _] | ["difficolta", _, "nota"] => true,
            _ => false,
        };
        if is_in_the_guide {
            is_named(key);
            count += 1;
        }
    }
    assert!(count > 30, "{count}");
    for name in [
        "luogo-tana",
        "luogo-cantiere",
        "luogo-fangaia",
        "luogo-radura",
        "luogo-piazzale",
        "luogo-trono",
        "menu-nuova",
        "menu-continua",
        "menu-superpoteri",
        "menu-comandi",
        "opzioni-titolo",
        "opzioni-tasti",
        "opzioni-lingua",
        "opzione-calma",
        "opzione-consigli",
        "opzione-consigli-ancora",
        "opzione-ritmo",
        "opzione-fluidita",
        "opzione-qualita",
        "invio-afferra",
    ] {
        is_named(ts_i18n::Key::find(name).unwrap_or_else(|| panic!("{name}")));
    }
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

use KeyCode::{KeyC, KeyK, KeyS, KeyW};

/// The words and the answers of these tests are texts of the menus: what the village really says belongs to `ts_quests`.
const YES_NO: &[&str] = &["opzione-si", "opzione-no"];
const GO_ON: &[&str] = &["menu-continua"];

fn play() -> Player {
    let mut player = Player::new(Some(saved()));
    player.press(&[Enter, Enter]);
    player
}

#[test]
fn a_conversation_with_the_keyboard_only() {
    let mut player = play();
    player.hear("storia-inizio", YES_NO);
    player.wait(0.5);
    assert_eq!(player.page(), Some(flow::Page::Talk));
    let shown = [
        "Mirta",
        "la Custode dei Semi",
        "Il Cuore della Foresta si sta spegnendo.",
        "Sì",
        "No",
    ];
    assert!(shown.iter().all(|words| player.find(words).is_some()));
    assert_eq!(player.lit(), ["Sì"], "the usual answer comes first");
    for (keys, answer) in [
        (&[Enter][..], Answer(0)),
        (&[Space], Answer(0)),
        (&[ArrowDown, Enter], Answer(1)),
        (&[ArrowDown, ArrowUp, Space], Answer(0)),
        (&[KeyS, Enter], Answer(1)),
        (&[KeyW, Enter], Answer(1)),
        (&[Escape], Answer::SKIP),
    ] {
        // The next page. Its first answer is lit, whichever was chosen on the one before.
        player.hear("storia-compito", YES_NO);
        player.wait(0.5);
        assert_eq!(player.lit(), ["Sì"]);
        player.press(keys);
        assert_eq!(player.answers(), [answer], "{keys:?}");
        assert_eq!(player.phase(), Phase::Talking, "only the story ends it");
        player.hear("storia-inizio", YES_NO);
        player.wait(0.5);
    }
    player.turn(Phase::Running);
    assert_eq!(player.page(), None);
}

#[test]
fn a_conversation_with_the_pointer_only() {
    let mut player = play();
    player.hear("storia-inizio", YES_NO);
    player.wait(0.5);
    player.click("No");
    assert_eq!(player.answers(), [Answer(1)]);
    player.click("Sì");
    assert_eq!(player.answers(), [Answer(0)]);
    player.click("Salta");
    assert_eq!(player.answers(), [Answer::SKIP]);
    // Whoever has something to choose has to hit it. Otherwise a click anywhere goes on, as on the title.
    let elsewhere = Vec2::new(300.0, 200.0);
    player.point(elsewhere);
    player.click_here();
    assert_eq!(player.answers(), []);
    player.hear("storia-compito", GO_ON);
    player.wait(0.5);
    player.click_here();
    assert_eq!(player.answers(), [Answer(0)]);
    player.click("Continua");
    assert_eq!(player.answers(), [Answer(0)], "once");
    player.click("Salta");
    assert_eq!(player.answers(), [Answer::SKIP]);
}

/// Enter has opened the conversation, or gone on to the next page. Pressed twice it does not skip words that nobody can have read.
#[test]
fn a_double_press_skips_no_page() {
    let mut player = play();
    for text in ["storia-inizio", "storia-compito"] {
        player.hear(text, GO_ON);
        player.wait(0.15);
        player.point(Vec2::new(300.0, 200.0));
        player.tap();
        player.key(Enter, ButtonState::Pressed);
        player.key(Enter, ButtonState::Released);
        assert_eq!(player.answers(), [], "{text}");
        player.wait(0.3);
        player.press(&[Enter]);
        assert_eq!(player.answers(), [Answer(0)], "{text}");
    }
}

/// Whoever has begun to talk with a key of his own goes on with it.
#[test]
fn the_key_that_talks_goes_on() {
    let mut player = play();
    let key = Bound {
        code: format!("{KeyK:?}"),
        label: "K".into(),
    };
    let world = player.0.world_mut();
    world.resource_mut::<Options>().0.bind(Control::Azione, key);
    player.press(&[KeyK]);
    assert_eq!(player.page(), None, "outside of a conversation it belongs to the hero");
    player.hear("storia-inizio", YES_NO);
    player.wait(0.5);
    for (key, answer) in [(KeyK, Answer(0)), (Enter, Answer(0)), (Escape, Answer::SKIP)] {
        player.press(&[key]);
        assert_eq!(player.answers(), [answer], "{key:?}");
    }
    player.turn(Phase::Paused);
    player.press(&[KeyK]);
    assert_eq!(
        player.page(),
        Some(flow::Page::Pause),
        "in the menus only Enter chooses"
    );
}

/// The fight or a conversation ends the running game in the very frame in which the player wants a pause: then nothing is left to pause.
#[test]
fn a_pause_does_not_take_the_place_of_what_has_just_begun() {
    for phase in [Phase::Talking, Phase::Fallen] {
        let mut player = play();
        let begin = move |input: Res<FrameInput>, mut next: ResMut<NextState<Phase>>| {
            if input.panel.is_some() {
                next.set(phase);
            }
        };
        player.0.add_systems(Update, begin.before(ShowSet::Interface));
        player.ask_for(Panel::Sheet);
        assert_eq!(player.phase(), phase);
    }
}

/// What is said knows the hero and the keys that the player uses.
#[test]
fn the_village_calls_the_hero_by_name() {
    let mut player = play();
    player.hear("fine-grazie", GO_ON);
    player.wait(0.5);
    let words = "La Compagnia delle Spade ha mantenuto la promessa. Grazie, Iara.";
    assert!(player.find(words).is_some());
}

/// The game is saved after every step of a quest, so the other device can be found out in the middle of a sentence.
#[test]
fn a_conflict_interrupts_a_conversation_and_gives_it_back() {
    let mut player = play();
    player.hear("storia-inizio", YES_NO);
    player.wait(0.5);
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Conflict;
    player.wait(2.0);
    assert_eq!(player.page(), Some(flow::Page::Conflict));
    player.press(&[ArrowRight, Enter]);
    assert_eq!(player.get::<Asked>().overwrites, 1);
    assert_eq!((player.page(), player.answers()), (Some(flow::Page::Talk), vec![]));
    player.press(&[ArrowDown, Enter]);
    assert_eq!(player.answers(), [Answer(1)]);
}

#[test]
fn the_sheet_opens_over_the_game_and_leads_straight_back() {
    let mut player = play();
    let is_open = |player: &Player| (player.page(), player.phase()) == (Some(flow::Page::Sheet), Phase::Paused);
    for back in [KeyC, Escape, Enter, Space] {
        player.ask_for(Panel::Sheet);
        assert!(is_open(&player), "{:?}", player.page());
        player.press(&[back]);
        assert_eq!((player.page(), player.phase()), (None, Phase::Running), "{back:?}");
    }
    player.ask_for(Panel::Sheet);
    player.click("Riprendi");
    assert_eq!((player.page(), player.phase()), (None, Phase::Running));
    // Esc still leads to the menu of the pause, and from there the sheet is one page further.
    player.interrupt();
    assert_eq!(player.page(), Some(flow::Page::Pause));
    player.click("Eroe e incarichi");
    for back in [KeyC, Escape, Enter] {
        assert!(is_open(&player), "{:?}", player.page());
        player.press(&[back]);
        assert_eq!(player.page(), Some(flow::Page::Pause), "{back:?}");
        player.press(&[KeyC]);
    }
    player.click("Indietro");
    assert_eq!(player.page(), Some(flow::Page::Pause));
    // The key that the player has chosen, and no other one.
    let key = Bound {
        code: format!("{KeyK:?}"),
        label: "K".into(),
    };
    player
        .0
        .world_mut()
        .resource_mut::<Options>()
        .0
        .bind(Control::Scheda, key);
    player.press(&[KeyC]);
    assert_eq!(player.page(), Some(flow::Page::Pause));
    player.press(&[KeyK]);
    assert!(is_open(&player));
}

/// The compass leads to the quest that is chosen on the sheet. Whatever it does not show can be chosen, also when nothing else is left: once
/// the story is told, no other way leads there. Whoever chooses the one that it shows already goes on playing.
#[test]
fn a_quest_is_followed_from_the_sheet() {
    let story = ts_i18n::Key::find("incarico-semi").map_or("incarico-semi".into(), ts_i18n::text);
    let title = |name| match name {
        "rami" => "Voci tra i rami",
        "ferri" => "Cuori di rame",
        _ => &*story,
    };
    let mut player = play();
    // Whether the story is told, the open quests and what the compass shows. If there is a choice: what is lit first, and what is chosen.
    for (is_told, open, follows, choice) in [
        (false, &[][..], None, None),
        (false, &["rami"], None, Some(["semi", "rami"])),
        (false, &["rami"], Some("rami"), Some(["rami", "semi"])),
        // Now the compass shows whatever is left.
        (true, &["rami"], None, None),
        (true, &["rami"], Some("ferri"), None),
        (true, &["rami"], Some("rami"), None),
        (true, &["rami", "ferri"], None, Some(["rami", "ferri"])),
        (true, &["rami", "ferri"], Some("ferri"), Some(["ferri", "rami"])),
    ] {
        for way in ["keys", "pointer"] {
            let case = format!("{way}, told: {is_told}, open: {open:?}, followed: {follows:?}");
            player.accept(open);
            let mut game = player.0.world_mut().resource_mut::<Game>();
            (game.0.is_won, game.0.follows) = (is_told, follows.map(String::from));
            player.ask_for(Panel::Sheet);
            let lit = choice.map(|[lit, _]| title(lit));
            assert_eq!(player.lit(), Vec::from_iter(lit), "{case}");
            assert_eq!(player.find("Scegli").is_some(), choice.is_some(), "{case}");
            if let Some([_, chosen]) = choice {
                if way == "pointer" {
                    player.click(title(chosen));
                } else {
                    player.press(&[ArrowDown, Enter]);
                }
                assert_eq!(player.follows(), [Follow(chosen)], "{case}");
                // The story does it, and the marker is seen to move.
                let follows = Some(chosen).filter(|name| *name != ts_quests::SEEDS);
                player.0.world_mut().resource_mut::<Game>().0.follows = follows.map(String::from);
                player.wait(0.2);
                let [marker, words] =
                    ["Indicato dalla bussola", title(chosen)].map(|words| player.find(words).unwrap());
                assert!((marker.y - words.y).abs() < 4.0, "{case}: {marker} beside {words}");
            }
            let is_alone = open.len() + usize::from(!is_told) == 1;
            assert_eq!(player.find("Scegli").is_none(), is_alone, "{case}");
            match choice {
                _ if way == "keys" => player.press(&[Enter]),
                Some([_, chosen]) if !is_alone => player.click(title(chosen)),
                _ => player.click("Riprendi"),
            }
            assert_eq!((player.page(), player.phase()), (None, Phase::Running), "{case}");
            assert_eq!(player.follows(), [], "{case}");
        }
    }
}

#[test]
fn the_sheet_tells_what_the_hero_has() {
    let mut game = saved();
    (game.experience, game.sap, game.life, game.energy) = (40, 2, 0.5, 1.0);
    let mut player = Player::new(Some(game));
    player.press(&[Enter, Enter]);
    player.ask_for(Panel::Sheet);
    assert_eq!(player.lit(), [""; 0], "the compass shows the only quest already");
    let effect = |level| pages::effect(HeroId::Iara.powers()[1], level);
    let (now, last) = (effect(3), effect(ts_rules::MAX_LEVEL));
    assert_ne!(now, last);
    for words in [
        "Il tuo eroe",
        "Iara",
        "Livello 3",
        "Esperienza",
        "40 su 100",
        // Two levels more than 90 and 130.
        "52 su 104",
        "143 su 143",
        "Fiale di Linfa: 2 su 3",
        "Bastone delle Maree",
        "Falce di Luna",
        "Marea Curativa",
        "Spirito dell'Anaconda",
        &now,
        "Ancora nessun dono: al villaggio qualcuno ha bisogno di te.",
    ] {
        assert!(player.find(words).is_some(), "{words}");
    }
    // What somebody asks him to do, and what he has got for it.
    player.accept(&["rami"]);
    player.wait(0.1);
    for (words, is_there) in [
        ("Voci tra i rami", true),
        ("Cuori di rame", false),
        ("Cuore di Rame", true),
        ("Ancora nessun dono: al villaggio qualcuno ha bisogno di te.", false),
    ] {
        assert_eq!(player.find(words).is_some(), is_there, "{words}");
    }
    // The last level leads nowhere.
    player.0.world_mut().resource_mut::<Game>().0.level = ts_rules::MAX_LEVEL;
    player.wait(0.1);
    assert!(player.find("Livello 20").is_some());
    assert!(player.find(&last).is_some(), "his superpowers have grown");
    let world = player.0.world_mut();
    let mut texts = world.query::<&Text>();
    assert!(!texts.iter(world).any(|text| text.0 == "Esperienza"));
}

/// Pictures of `everything_fits_on_every_screen` show what comes before the game. These pages lie over it.
/// The names of the large forest, some of them long ones, at places that lie close together. Whatever has no text yet shows its name.
fn many_places() -> Vec<Landmark> {
    let zones = [
        ("luogo-villaggio", (0.0, 50.0)),
        ("luogo-fangaia", (-50.0, 6.0)),
        ("luogo-cantiere", (50.0, 6.0)),
        ("luogo-tana", (0.0, -50.0)),
        ("luogo-ceiba", (0.0, 0.0)),
    ];
    let names = [
        "Lo Stagno delle Ninfee",
        "Il Cerchio dei Funghi",
        "Le Palafitte dei Giunchi",
        "Il Bosco Sommerso",
        "Il Deposito dei Tronchi",
        "La Galleria dei Bozzoli",
        "La Conca delle Lucciole",
        "La Torre di Guardia",
    ];
    let landmark = |name, (x, z), radius| Landmark {
        name,
        center: Vec3::new(x, 0.0, z),
        radius,
    };
    let places = names.iter().enumerate().map(|(index, name)| {
        let (row, column) = (index / 4, index % 4);
        landmark(name, (column as f32 * 48.0 - 72.0, row as f32 * 96.0 - 48.0), 18.0)
    });
    zones
        .map(|(name, at)| landmark(name, at, 105.0))
        .into_iter()
        .chain(places)
        .collect()
}

impl Player {
    /// The place of a point of the world in the window, by the sheet of the map.
    fn on_the_map(&mut self, at: Vec3) -> Vec2 {
        let world = self.0.world_mut();
        let chart = world.resource::<Map>().chart(world.resource::<Realm>());
        let mut papers = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<pages::map::Paper>>();
        let (node, transform) = papers.single(world).expect("the map is open");
        let place = transform.translation + (chart.share(at) - 0.5) * node.size();
        place * node.inverse_scale_factor()
    }

    /// Sizes of the letters of a text that can be seen.
    fn size_of(&mut self, words: &str) -> Option<f32> {
        let world = self.0.world_mut();
        let mut texts = world.query::<(&Text, &TextFont)>();
        let font = texts.iter(world).find(|(text, _)| text.0 == words)?.1.font_size;
        match font {
            FontSize::Px(size) => Some(size),
            _ => None,
        }
    }

    fn travels(&mut self) -> Vec<Travel> {
        std::mem::take(&mut self.0.world_mut().resource_mut::<Told>().travels)
    }
}

#[test]
fn the_map_opens_over_the_game_and_leads_straight_back() {
    let mut player = play();
    let is_open = |player: &Player| (player.page(), player.phase()) == (Some(flow::Page::Map), Phase::Paused);
    for back in [KeyM, Escape, Enter, Space] {
        player.ask_for(Panel::Map);
        assert!(is_open(&player), "{:?}", player.page());
        assert!(player.find("La mappa").is_some());
        player.press(&[back]);
        assert_eq!((player.page(), player.phase()), (None, Phase::Running), "{back:?}");
    }
    player.interrupt();
    player.click("Mappa");
    assert!(is_open(&player));
    player.press(&[KeyM]);
    assert_eq!(player.page(), Some(flow::Page::Pause));
    player.press(&[KeyM]);
    assert!(is_open(&player));
    player.click("Indietro");
    assert_eq!(player.page(), Some(flow::Page::Pause));
}

/// A name is the reward for having been there. Zones are written larger than the places in them.
#[test]
fn only_places_that_were_found_have_names_on_the_map() {
    let mut player = play();
    let mut realm = course().0;
    realm.places.landmarks = many_places();
    player.0.insert_resource(realm);
    let (zone, place) = ("Il Villaggio Sospeso", "Il Bosco Sommerso");
    player.ask_for(Panel::Map);
    assert_eq!((player.find(zone), player.find(place)), (None, None));
    assert!(player.find("Luogo sconosciuto").is_some());
    assert!(player.find("Luoghi scoperti: 0 su 8").is_some());
    player.press(&[Escape]);

    let found = &mut player.0.world_mut().resource_mut::<Game>().0.places_found;
    *found = vec!["luogo-villaggio".into(), place.into()];
    player.ask_for(Panel::Map);
    let (large, small) = (player.size_of(zone).unwrap(), player.size_of(place).unwrap());
    assert!(large > 1.3 * small, "{large} and {small}");
    assert!(player.find("Luoghi scoperti: 1 su 8").is_some());
    // Next to its place, which it does not cover.
    let center = many_places()
        .iter()
        .find(|landmark| landmark.name == place)
        .unwrap()
        .center;
    let far = player.on_the_map(center).distance(player.find(place).unwrap());
    assert!((8.0..90.0).contains(&far), "{far}");
    player.press(&[Escape]);

    player.0.world_mut().resource_mut::<Game>().0.places_found =
        many_places().iter().map(|landmark| landmark.name.into()).collect();
    player.ask_for(Panel::Map);
    assert_eq!(player.find("Luogo sconosciuto"), None, "nothing is unknown any more");
    for landmark in &many_places()[5..] {
        assert!(player.find(landmark.name).is_some(), "{}", landmark.name);
    }
}

/// Whether a name stands in one line or in two, some paper is left at both ends of its slip. "Los Palafitos de" had none.
#[test]
fn no_name_touches_the_ends_of_its_slip() {
    let mut player = play();
    let names: Vec<&str> = ts_i18n::keys()
        .map(|key| key.name())
        .filter(|name| name.starts_with("luogo-"))
        .collect();
    assert!(names.len() > 20, "{names:?}");
    let mut realm = course().0;
    // So close together that many of them need two lines.
    let place = |(index, name): (usize, &&'static str)| Landmark {
        name,
        center: Vec3::new((index % 5) as f32 * 22.0 - 44.0, 0.0, (index / 5) as f32 * 30.0 - 60.0),
        radius: 18.0,
    };
    realm.places.landmarks = names.iter().enumerate().map(place).collect();
    player.0.insert_resource(realm);
    player.0.world_mut().resource_mut::<Game>().0.places_found = names.iter().map(|name| (*name).into()).collect();
    player.ask_for(Panel::Map);
    let words: Vec<String> = names
        .iter()
        .filter_map(|name| ts_i18n::Key::find(name))
        .map(|key| ts_i18n::text(key).into_owned())
        .collect();
    let world = player.0.world_mut();
    let mut texts = world.query::<(&Text, &ComputedNode, &TextLayoutInfo, &ChildOf)>();
    let (mut lines, mut tight) = ([0, 0], Vec::new());
    for (text, node, letters, slip) in texts.iter(world) {
        let slip = world.get::<ComputedNode>(slip.parent()).expect("it lies on something");
        if !words.contains(&text.0) {
            continue;
        }
        let has_two = letters.size.y > 1.8 * 1.2 * 14.0 / node.inverse_scale_factor();
        lines[usize::from(has_two)] += 1;
        let left = 0.5 * (slip.size.x - letters.size.x) * node.inverse_scale_factor();
        if left < 3.5 {
            tight.push(format!("{} has {left:.1} pixels", text.0));
        }
    }
    println!("{lines:?} names in one line and in two, tight: {tight:?}");
    assert!(lines[0] + lines[1] >= words.len() && lines[1] > 2, "{lines:?}");
    assert!(tight.is_empty(), "{tight:?}");
}

#[test]
fn a_click_on_the_map_sends_the_hero_there() {
    let mut player = play();
    let places = [
        Vec3::new(-41.0, 0.0, 17.0),
        Vec3::new(12.0, 0.0, -60.0),
        Vec3::new(0.0, 0.0, 0.0),
    ];
    // Without journeys a click does nothing at all.
    let travels = |player: &mut Player, travels| player.0.world_mut().resource_mut::<Map>().travels = travels;
    travels(&mut player, false);
    player.ask_for(Panel::Map);
    let place = player.on_the_map(places[0]);
    player.point(place);
    player.click_here();
    assert_eq!((player.page(), player.travels().len()), (Some(flow::Page::Map), 0));
    player.press(&[Escape]);

    travels(&mut player, true);
    for (size, at) in [(None, places[0]), (None, places[1]), (Some((1920, 1080)), places[2])] {
        if let Some(size) = size {
            player.look_at(size);
        }
        // Also from the menu of the pause, which is closed, too.
        player.interrupt();
        player.press(&[KeyM]);
        if size.is_none() {
            let place = player.on_the_map(at);
            player.point(place);
            player.click_here();
            let travels = player.travels();
            let [Travel(to)] = travels[..] else {
                panic!("{at}: {travels:?}")
            };
            assert!(to.distance(at) < 0.5, "{to} instead of {at}");
        } else {
            player.press(&[Escape, Escape]);
        }
        assert_eq!((player.page(), player.phase()), (None, Phase::Running));
    }
}

/// One picture per world, however often the map is opened, and nothing of it while the game loads.
#[test]
fn the_map_is_painted_once() {
    let mut player = play();
    let pictures = |player: &Player| {
        let images = player.get::<Assets<Image>>().iter();
        images.filter(|(_, image)| image.width() == Map::SMALL).count()
    };
    let mut frames = 0;
    while player.get::<Map>().picture.is_none() {
        player.0.update();
        frames += 1;
        assert!(frames < 6000, "it is never finished");
    }
    let (first, count) = (player.get::<Map>().picture.clone(), pictures(&player));
    for _ in 0..3 {
        player.ask_for(Panel::Map);
        player.press(&[Escape]);
    }
    assert_eq!(player.get::<Map>().picture, first);
    assert_eq!((count, pictures(&player)), (1, 1));
}

/// The hero and his goal stand exactly where they are, and he looks where he looks. People who stand together have one sign.
#[test]
fn the_map_shows_who_and_what_is_where() {
    let mut player = play();
    let (feet, goal) = (Vec3::new(-30.0, 0.0, -20.0), Vec3::new(71.0, 0.0, 66.0));
    let body = Body::new(ts_collision::Shape::HERO, feet, 1.2);
    let ahead = body.forward().xz();
    let hero = Hero {
        id: HeroId::Iara,
        held: 0,
    };
    let world = player.0.world_mut();
    world.spawn((hero, body));
    for (id, x) in [(PersonId::Mirta, 20.0), (PersonId::Ambra, 21.0)] {
        let does = Default::default();
        world.spawn((Person { id, does }, Transform::from_xyz(x, 0.0, 30.0)));
    }
    world.insert_resource(GoalAt(Some(goal)));
    world.insert_resource(Journey {
        to: Some(goal),
        metres: 130.0,
        route: vec![feet, Vec3::X * 40.0, goal],
        is_looking: false,
    });
    player.ask_for(Panel::Map);
    for words in ["Sei qui", "La tua meta", "Abitanti del villaggio", "Altare"] {
        assert!(player.find(words).is_some(), "{words}");
    }
    let places = [feet, goal, Vec3::new(20.0, 0.0, 30.0), Vec3::X * 40.0].map(|at| player.on_the_map(at));
    let world = player.0.world_mut();
    let paper = world
        .query_filtered::<Entity, With<pages::map::Paper>>()
        .single(world)
        .unwrap();
    let mut signs = world.query::<(&ComputedNode, &UiGlobalTransform, &ChildOf)>();
    let signs: Vec<_> = signs
        .iter(world)
        .filter(|(.., child)| child.parent() == paper)
        .map(|(node, transform, _)| (transform.translation * node.inverse_scale_factor(), node.size().x))
        .collect();
    let near = |place: Vec2, far: f32, least: f32| {
        let there = signs
            .iter()
            .filter(|(at, size)| at.distance(place) < far && *size > least);
        there.count()
    };
    let [hero, goal, people, corner] = places;
    assert_eq!((near(hero, 1.0, 25.0), near(goal, 1.0, 25.0)), (1, 1), "{signs:?}");
    let large: Vec<_> = signs.iter().filter(|(_, size)| *size > 15.0).collect();
    assert_eq!(
        near(people, 3.0, 15.0),
        1,
        "one sign for two people at {people}: {large:?}"
    );
    assert!(near(corner, 11.0, 0.0) > 0, "the way leads round its corner");
    // Up on the screen is where Y becomes less.
    let mut turned = world.query::<&UiTransform>();
    let arrows = turned.iter(world).map(|turned| turned.rotation * Vec2::NEG_Y);
    assert!(arrows.into_iter().any(|arrow| arrow.distance(ahead) < 0.01), "{ahead}");
    player.press(&[Escape]);
}

#[test]
fn the_pages_of_the_game_fit_on_every_screen() {
    let mut player = play();
    let mut realm = course().0;
    realm.places.landmarks = many_places();
    player.0.insert_resource(realm);
    player.0.world_mut().resource_mut::<Game>().0.places_found =
        many_places().iter().map(|landmark| landmark.name.into()).collect();
    for (width, height, has_large_texts) in [
        (1280, 720, false),
        (1280, 960, false),
        (3840, 2160, false),
        (2560, 1080, false),
        (1024, 768, false),
        (1280, 720, true),
        (915, 412, true),
    ] {
        let size = (width, height);
        player.look_at(size);
        player.write_larger(has_large_texts);
        player.interrupt();
        player.check_that_all_fits("pause", size);
        player.press(&[KeyC]);
        player.check_that_all_fits("sheet", size);
        player.press(&[Escape, KeyM]);
        player.check_that_all_fits("map", size);
        player.press(&[Escape, Escape]);
        for (text, answers) in [("partita-recente-testo", GO_ON), ("partita-recente-testo", YES_NO)] {
            player.hear(text, answers);
            player.wait(0.5);
            player.check_that_all_fits("conversation", size);
        }
        player.turn(Phase::Running);
    }
}

impl Player {
    /// The hero stands here.
    fn stand(&mut self, feet: Vec3) {
        let hero = Hero {
            id: HeroId::Iara,
            held: 0,
        };
        let body = Body::new(ts_collision::Shape::HERO, feet, 0.0);
        self.0.world_mut().spawn((hero, body));
    }

    /// Middles and widths of everything that lies on the sheet of the map.
    fn on_the_paper(&mut self) -> Vec<(Vec2, f32)> {
        let world = self.0.world_mut();
        let paper = world
            .query_filtered::<Entity, With<pages::map::Paper>>()
            .single(world)
            .expect("the map is open");
        let mut nodes = world.query::<(&ComputedNode, &UiGlobalTransform, &ChildOf)>();
        nodes
            .iter(world)
            .filter(|(.., child)| child.parent() == paper)
            .map(|(node, transform, _)| {
                let share = node.inverse_scale_factor();
                (transform.translation * share, node.size().x * share)
            })
            .collect()
    }
}

/// Signs make room for the hero, for his goal and for his way. In the forest of 700 m that is up to 34 m, and nothing shows where the altar
/// really is.
#[test]
fn a_click_on_the_sign_of_an_altar_leads_to_the_altar() {
    let mut player = play();
    let altar = player.get::<Realm>().places.altars[0];
    player.stand(altar + Vec3::X * 3.0);
    player.0.world_mut().resource_mut::<Map>().travels = true;
    player.ask_for(Panel::Map);
    // Nobody else has a sign of this size here.
    let signs = player.on_the_paper();
    let altars: Vec<_> = signs.iter().filter(|(_, size)| (size - 22.0).abs() < 0.5).collect();
    let [(sign, _)] = altars[..] else { panic!("{signs:?}") };
    player.point(*sign);
    player.click_here();
    let travels = player.travels();
    let [Travel(to)] = travels[..] else {
        panic!("{travels:?}")
    };
    let far = (to - altar).with_y(0.0).length();
    assert!(far < 2.0, "the hero goes {far} m past the altar");
}

/// The sign of a place that nobody has found yet and the name of one that was found stand for these places, too.
#[test]
fn a_click_on_a_question_mark_or_a_name_leads_to_the_place() {
    let mut player = play();
    let mut realm = course().0;
    realm.places.landmarks = many_places();
    player.0.insert_resource(realm);
    player.0.world_mut().resource_mut::<Map>().travels = true;
    let places: Vec<Landmark> = many_places()
        .into_iter()
        .filter(|landmark| !landmark.is_zone())
        .collect();
    let (found, unknown) = (&places[3], &places[5]);
    player.0.world_mut().resource_mut::<Game>().0.places_found = vec![found.name.into()];
    player.stand(unknown.center + Vec3::X * 2.0);
    for place in [found, unknown] {
        player.ask_for(Panel::Map);
        let at = player.on_the_map(place.center);
        let click = if place.name == found.name {
            player.find(place.name).unwrap()
        } else {
            let mut signs = player.on_the_paper();
            signs.retain(|(_, size)| (size - 20.0).abs() < 0.5);
            assert_eq!(signs.len(), places.len() - 1);
            signs.sort_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
            signs[0].0
        };
        assert!(click.distance(at) > 4.0, "{}: this proves nothing", place.name);
        player.point(click);
        player.click_here();
        let travels = player.travels();
        let [Travel(to)] = travels[..] else {
            panic!("{}: {travels:?}", place.name)
        };
        assert_eq!(to, place.center, "{}", place.name);
    }
}

/// `Journey::route` are the corners that are still ahead, so the place of the hero is none of them.
#[test]
fn the_way_on_the_map_begins_at_the_hero() {
    let mut player = play();
    let (feet, goal) = (Vec3::new(-30.0, 0.0, -20.0), Vec3::new(40.0, 0.0, -20.0));
    player.stand(feet);
    player.0.insert_resource(Journey {
        to: Some(goal),
        metres: 70.0,
        route: vec![goal],
        is_looking: false,
    });
    player.ask_for(Panel::Map);
    let half_way = player.on_the_map(feet.midpoint(goal));
    let dots = player.on_the_paper();
    assert!(
        dots.iter().any(|(at, _)| at.distance(half_way) < 8.0),
        "no dot at {half_way}, on the last piece of the way"
    );
}
