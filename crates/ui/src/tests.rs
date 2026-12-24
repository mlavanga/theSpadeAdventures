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
    SavedGame, Saving, course,
};
use ts_core::{Difficulty, HeroId, Progress};

use super::*;
use crate::flow::Pages;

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

    /// Presses one key after the other and gives every page time to appear.
    fn press(&mut self, keys: &[KeyCode]) {
        for key_code in keys {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                self.0.world_mut().write_message(KeyboardInput {
                    key_code: *key_code,
                    logical_key: Key::Unidentified(NativeKey::Unidentified),
                    state,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
                self.0.update();
            }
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
        self.wait(1.0);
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

    /// What happens in the game, decided by others.
    fn turn(&mut self, phase: Phase) {
        self.0.world_mut().resource_mut::<NextState<Phase>>().set(phase);
        self.wait(1.2);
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
    player.press(&[ArrowRight]);
    // The running game was on medium, the options on easy.
    assert_eq!(player.game().difficulty, Difficulty::Medio);
    player.press(&[ArrowRight]);
    assert_eq!(player.game().difficulty, Difficulty::Difficile);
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
    player.click("Continua dall'ultimo altare");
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
        player.wait(0.5);
        assert_eq!(
            (player.page(), player.phase()),
            (Some(flow::Page::Conflict), Phase::Paused)
        );
    };
    conflict(&mut player);
    player.press(&[Escape]);
    assert_eq!(player.page(), Some(flow::Page::Conflict), "it needs an answer");
    player.press(&[Enter]);
    assert_eq!(player.get::<Asked>().overwrites, 1);
    assert_eq!(player.page(), Some(flow::Page::Pause));
    *player.0.world_mut().resource_mut::<Saving>() = Saving::Idle;
    player.press(&[Escape]);
    conflict(&mut player);
    player.press(&[ArrowRight, Enter]);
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
