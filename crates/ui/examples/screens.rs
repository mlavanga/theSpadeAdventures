//! Pictures of every screen: `cargo run -p ts_ui --example screens -- [folder] [width] [height] [density] [large] [only=05,24]`.
//!
//! By default they go to `artifacts/B/ui` in 1280 x 720. The forest is the practice course, and a capsule stands in for the hero.
//!
//! With a density the player uses his fingers, and width and height count logical pixels, as on a phone. `phones` instead of the width takes the
//! three screens of `docs/design/touch-and-android.md` one after the other, each into a folder of its own. `large` is for a player who wants
//! larger texts. With `only` the walk takes only the pictures whose names begin like this.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::state::state::FreelyMutableState;
use ts_contracts::{
    AppState, Course, Figure, Game, GoalAt, KeyHeard, MainCamera, Means, Options, Phase, SaveTrouble, SavedGame,
    Saving, Speech, Stage, Talk,
};
use ts_core::{Bound, Control, Difficulty, Errand, HeroId, PersonId, Progress};
use ts_ui::UiPlugin;

/// What the camera draws on, with its density: without it a screenshot shows a canvas that nobody draws on, which is black.
#[derive(Resource)]
struct Canvas(RenderTarget);

/// How the names of the wanted pictures begin. Without any, all are wanted.
#[derive(Resource, Clone)]
struct Only(Vec<String>);

/// What the pictures are taken on.
#[derive(Clone, Copy)]
struct Screen {
    /// Logical pixels
    size: Vec2,
    /// Of a screen that is touched
    density: Option<f32>,
    has_large_texts: bool,
}

fn main() {
    let (words, places): (Vec<_>, Vec<_>) = std::env::args()
        .skip(1)
        .partition(|argument| argument == "large" || argument.starts_with("only="));
    let has_large_texts = words.iter().any(|word| word == "large");
    let only = words.iter().filter_map(|word| word.strip_prefix("only="));
    let only = Only(only.flat_map(|names| names.split(',')).map(String::from).collect());
    let mut arguments = places.into_iter();
    let folder = arguments.next().unwrap_or("artifacts/B/ui".into());
    let width = arguments.next();
    if width.as_deref() == Some("phones") {
        for (size, density) in [
            (Vec2::new(740.0, 360.0), 2.0),
            (Vec2::new(891.0, 411.0), 3.5),
            (Vec2::new(1280.0, 854.0), 2.5),
        ] {
            let screen = Screen {
                size,
                density: Some(density),
                has_large_texts,
            };
            show(&format!("{folder}/{}x{}", size.x, size.y), screen, &only);
        }
        return;
    }
    let number = |text: Option<String>| text.and_then(|text| text.parse::<f32>().ok());
    let width = number(width).unwrap_or(1280.0);
    let height = number(arguments.next()).unwrap_or(720.0);
    let screen = Screen {
        size: Vec2::new(width, height),
        density: number(arguments.next()),
        has_large_texts,
    };
    show(&folder, screen, &only);
}

fn show(folder: &str, size: Screen, only: &Only) {
    let mut stage = Stage::new(|app| {
        app.add_plugins(UiPlugin).insert_resource(only.clone());
        look_at_the_forest(app, size);
        app.world_mut()
            .resource_mut::<ts_contracts::Loading>()
            .report("forest", 0.35);
    });
    stage.play(0.5);
    picture(&mut stage, folder, "00-loading");

    let mut stage = Stage::new(|app| {
        app.add_plugins((UiPlugin, Course(HeroId::Ambra)))
            .insert_resource(only.clone());
        look_at_the_forest(app, size);
        app.add_systems(Update, stand_in);
    });
    stage.play(1.5);
    let mut progress = Progress::new(HeroId::Iara, Difficulty::Medio, 1);
    progress.level = 4;
    progress.seeds_found = 0b10;
    progress.enemies_defeated = 17;
    progress.seconds_played = 2832.0;
    (progress.experience, progress.sap, progress.life, progress.energy) = (85, 2, 0.62, 0.9);
    for (name, step, count) in [
        ("passi", Errand::DONE, 0),
        ("rami", 0, 1),
        ("campana", Errand::DONE, 0),
        ("ferri", 0, 2),
        ("signori", 0, 1),
    ] {
        progress.errands.push(Errand {
            name: name.into(),
            step,
            count,
        });
    }
    progress.follows = Some("rami".into());

    go(&mut stage, AppState::Title);
    stage.play(1.5);
    picture(&mut stage, folder, "01-title");
    go(&mut stage, AppState::MainMenu);
    stage.play(0.5);
    picture(&mut stage, folder, "02-menu-new");
    // What the player reads instead of finding an empty menu.
    for (trouble, name) in [
        (SaveTrouble::Lost, "02-menu-lost"),
        (SaveTrouble::TooNew, "02-menu-newer"),
    ] {
        stage.world().insert_resource(trouble);
        stage.play(0.5);
        picture(&mut stage, folder, name);
    }
    press(&mut stage, &[KeyCode::Enter]);
    picture(&mut stage, folder, "02-menu-newer-question");
    press(&mut stage, &[KeyCode::Escape]);
    // A game that was begun all the same. It is not in the store.
    stage.world().insert_resource(SavedGame(Some(progress.clone())));
    stage.play(0.5);
    picture(&mut stage, folder, "02-menu-unsaved");
    press(&mut stage, &[KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, folder, "02-menu-unsaved-question");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowUp]);
    stage.world().insert_resource(SaveTrouble::Restored);
    stage.play(0.5);
    picture(&mut stage, folder, "02-menu-restored");
    stage.world().insert_resource(SaveTrouble::None);
    stage.play(0.5);
    picture(&mut stage, folder, "03-menu");
    press(&mut stage, &[KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, folder, "04-replace");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    let is_touch = size.density.is_some();
    press(&mut stage, &[KeyCode::ArrowDown, KeyCode::ArrowDown]);
    picture(&mut stage, folder, "05-options-game");
    scroll(&mut stage, folder, size, "05-options-game-end");
    click(&mut stage, "Immagine");
    picture(&mut stage, folder, "05-options-picture");
    click(&mut stage, "Suono");
    picture(&mut stage, folder, "05-options-sound");
    if !is_touch {
        keys(&mut stage, folder);
    }
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    for hero in ["Ambra", "Toro", "Iara", "Zeno"] {
        // It begins with the hero of the saved game.
        click(&mut stage, hero);
        let name = format!("06-powers-{}", hero.to_lowercase());
        picture(&mut stage, folder, &name);
        scroll(&mut stage, folder, size, &format!("{name}-end"));
    }
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, folder, "07-controls");
    scroll(&mut stage, folder, size, "07-controls-end");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, folder, "08-credits");
    scroll(&mut stage, folder, size, "08-credits-end");

    go(&mut stage, AppState::CharacterSelect);
    stage.play(0.5);
    for (index, hero) in HeroId::ALL.iter().enumerate() {
        stage.play(0.8);
        picture(&mut stage, folder, &format!("1{index}-{}", hero.key()));
        press(&mut stage, &[KeyCode::ArrowDown]);
    }
    press(&mut stage, &[KeyCode::Enter]);
    picture(&mut stage, folder, "14-trial");

    stage.world().insert_resource(Game(progress));
    go(&mut stage, AppState::InGame);
    stage.play(0.2);
    go(&mut stage, Phase::Paused);
    for (trouble, name) in [
        (SaveTrouble::None, "20-pause"),
        (SaveTrouble::TooNew, "20-pause-unsaved"),
    ] {
        stage.world().insert_resource(trouble);
        stage.play(0.5);
        picture(&mut stage, folder, name);
    }
    stage.world().insert_resource(SaveTrouble::None);
    press(&mut stage, &[KeyCode::KeyC]);
    picture(&mut stage, folder, "24-sheet");
    scroll(&mut stage, folder, size, "24-sheet-end");
    // The practice course from above, before and after its only place has been found.
    let altar = stage.world().resource::<ts_contracts::Realm>().places.altars[0];
    if size.density.is_some() {
        stage.world().insert_resource(GoalAt(Some(altar)));
    }
    press(&mut stage, &[KeyCode::Escape, KeyCode::KeyM]);
    picture(&mut stage, folder, "27-map-start");
    press(&mut stage, &[KeyCode::Escape]);
    stage.world().resource_mut::<Game>().0.places_found = vec!["luogo-villaggio".into()];
    press(&mut stage, &[KeyCode::KeyM]);
    picture(&mut stage, folder, "27-map-found");
    press(&mut stage, &[KeyCode::Escape, KeyCode::KeyC]);
    // The story is told and one quest is left. Before the player chooses it, the compass shows nothing.
    let mut game = stage.world().resource_mut::<Game>();
    (game.0.is_won, game.0.seeds_found) = (true, 0b111);
    for errand in game.0.errands.iter_mut().filter(|errand| errand.name != "ferri") {
        errand.step = Errand::DONE;
    }
    for (follows, name) in [("rami", "24-sheet-last"), ("ferri", "24-sheet-last-followed")] {
        stage.world().resource_mut::<Game>().0.follows = Some(follows.into());
        stage.play(0.3);
        picture(&mut stage, folder, name);
    }
    for (who, text, answers, name) in [
        (
            PersonId::Mirta,
            "dialogo-mirta-inizio-1",
            &["risposta-avanti"][..],
            "25-talk",
        ),
        (
            PersonId::Ambra,
            "dialogo-ambra-offerta-3",
            &["risposta-accetto", "risposta-dopo"],
            "26-talk-question",
        ),
        (
            PersonId::Mirta,
            "dialogo-mirta-signori-attesa",
            &[
                "risposta-mapinguari",
                "risposta-colosso",
                "risposta-re",
                "risposta-ciao",
            ],
            "27-talk-four",
        ),
    ] {
        let speech = Speech {
            who,
            text,
            answers: answers.to_vec(),
        };
        stage.world().insert_resource(Talk(Some(speech)));
        go(&mut stage, Phase::Talking);
        stage.play(0.6);
        picture(&mut stage, folder, name);
    }
    for (phase, name) in [(Phase::Fallen, "21-fallen"), (Phase::Won, "22-won")] {
        go(&mut stage, phase);
        appear(&mut stage, folder, name);
    }
    go(&mut stage, Phase::Running);
    stage.play(0.2);
    *stage.world().resource_mut::<Saving>() = Saving::Conflict;
    appear(&mut stage, folder, "23-conflict");
}

/// The section of the keys: as it is, waiting for a key, after one that belongs to the browser, and after two have swapped.
fn keys(stage: &mut Stage, folder: &str) {
    click(stage, "Tasti");
    picture(stage, folder, "05-options-keys");
    click(stage, "Schiva");
    picture(stage, folder, "05-options-keys-waiting");
    for (code, label, is_free, name) in [
        ("F5", "", false, "05-options-keys-taken"),
        ("KeyH", "H", true, "05-options-keys-swapped"),
    ] {
        let (code, label) = (code.into(), label.into());
        stage.world().write_message(KeyHeard { code, label, is_free });
        stage.play(0.3);
        picture(stage, folder, name);
    }
    // The page that only shows them, for somebody who has changed many
    let mut options = stage.world().resource_mut::<Options>();
    for (control, code) in [
        (Control::Azione, "KeyJ"),
        (Control::PotereUno, "KeyU"),
        (Control::PotereDue, "KeyI"),
    ] {
        let label = code[3..].into();
        let code = code.into();
        options.0.bind(control, Bound { code, label });
    }
    press(
        stage,
        &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::Enter],
    );
    picture(stage, folder, "07-controls-own");
    // All the other pages are shown with the keys that everybody has.
    stage.world().resource_mut::<Options>().0.keys.clear();
    press(
        stage,
        &[KeyCode::Escape, KeyCode::ArrowUp, KeyCode::ArrowUp, KeyCode::Enter],
    );
}

/// Presses these words, wherever they stand on the page, with a mouse or with a finger.
fn click(stage: &mut Stage, words: &str) {
    let is_touch = *stage.world().resource::<Means>() == Means::Touch;
    let target = stage.world().resource::<Canvas>().0.clone();
    let density = match &target {
        RenderTarget::Image(image) => image.scale_factor,
        _ => 1.0,
    };
    let world = stage.world();
    let mut texts = world.query::<(&Text, &UiGlobalTransform, &InheritedVisibility)>();
    let mut seen = texts
        .iter(world)
        .filter(|(text, _, is_seen)| text.0 == words && is_seen.get());
    let place = seen.next().map(|(_, transform, _)| transform.translation / density);
    let position = place.unwrap_or_else(|| panic!("nowhere on the page: {words}"));
    if is_touch {
        touch(stage, TouchPhase::Started, position);
        touch(stage, TouchPhase::Ended, position);
        stage.play(0.5);
        return;
    }
    let target = target.normalize(None).expect("a picture is always there");
    for action in [
        PointerAction::Move { delta: Vec2::ONE },
        PointerAction::Press(PointerButton::Primary),
        PointerAction::Release(PointerButton::Primary),
    ] {
        let location = Location {
            target: target.clone(),
            position,
        };
        stage
            .world()
            .write_message(PointerInput::new(PointerId::Mouse, location, action));
        stage.play(0.05);
    }
    stage.play(0.4);
}

/// A page that comes by itself: first its words, then its answers.
fn appear(stage: &mut Stage, folder: &str, name: &str) {
    stage.play(1.3);
    picture(stage, folder, &format!("{name}-words"));
    stage.play(2.2);
    picture(stage, folder, name);
}

/// A camera that stands where the one of the game does while the player chooses.
fn look_at_the_forest(app: &mut App, screen: Screen) {
    let density = screen.density.unwrap_or(1.0);
    let size = (screen.size * density).round().as_uvec2();
    let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    if screen.density.is_some() {
        app.insert_resource(Means::Touch);
    }
    app.add_systems(Startup, move |mut options: ResMut<Options>| {
        options.0.has_large_texts = screen.has_large_texts;
    });
    let target = RenderTarget::Image(ImageRenderTarget {
        handle,
        scale_factor: density,
    });
    app.insert_resource(Canvas(target.clone()));
    app.world_mut().spawn((
        MainCamera,
        Camera3d::default(),
        target,
        IsDefaultUiCamera,
        Transform::from_xyz(0.0, 1.4, 14.0),
    ));
}

fn stand_in(
    mut commands: Commands,
    figures: Query<(Entity, &Figure), Added<Figure>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, figure) in &figures {
        let color = [
            Color::srgb(0.8, 0.4, 0.1),
            Color::srgb(0.5, 0.2, 0.1),
            Color::srgb(0.1, 0.5, 0.5),
            Color::srgb(0.2, 0.3, 0.8),
        ];
        let body = (
            Mesh3d(meshes.add(Capsule3d::new(0.3, 1.2))),
            MeshMaterial3d(materials.add(color[figure.hero as usize])),
            Transform::from_xyz(0.0, 0.9, 0.0),
        );
        commands.entity(entity).with_child(body);
    }
}

fn go<S: FreelyMutableState>(stage: &mut Stage, state: S) {
    stage.world().resource_mut::<NextState<S>>().set(state);
}

/// One key after the other, with time to see what happens.
fn press(stage: &mut Stage, keys: &[KeyCode]) {
    for key_code in keys {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            stage.world().write_message(KeyboardInput {
                key_code: *key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
            stage.play(0.05);
        }
        stage.play(0.3);
    }
}

/// A finger on the glass, in logical pixels.
fn touch(stage: &mut Stage, phase: TouchPhase, position: Vec2) {
    stage.world().write_message(TouchInput {
        phase,
        position,
        window: Entity::PLACEHOLDER,
        force: None,
        id: 1,
    });
    stage.play(0.02);
}

/// On a phone a list goes on below its room.
fn scroll(stage: &mut Stage, folder: &str, screen: Screen, name: &str) {
    if screen.density.is_none() {
        return;
    }
    let from = Vec2::new(0.4 * screen.size.x, 0.6 * screen.size.y);
    touch(stage, TouchPhase::Started, from);
    for step in 1..=20 {
        touch(stage, TouchPhase::Moved, from - Vec2::Y * 40.0 * step as f32);
    }
    touch(stage, TouchPhase::Ended, from - Vec2::Y * 800.0);
    stage.play(1.0);
    picture(stage, folder, name);
}

fn picture(stage: &mut Stage, folder: &str, name: &str) {
    let only = &stage.world().resource::<Only>().0;
    if !only.is_empty() && !only.iter().any(|begin| name.starts_with(begin.as_str())) {
        return;
    }
    let path = std::path::Path::new(folder).join(format!("{name}.png"));
    std::fs::create_dir_all(folder).expect("the folder can be created");
    let canvas = stage.world().resource::<Canvas>().0.clone();
    let shot = stage
        .world()
        .spawn(Screenshot(canvas))
        .observe(save_to_disk(path.clone()))
        .id();
    stage.play_until("the picture", |world| world.get_entity(shot).is_err());
    println!("{}", path.display());
}
