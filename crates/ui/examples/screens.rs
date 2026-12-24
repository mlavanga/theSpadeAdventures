//! Pictures of every screen: `cargo run -p ts_ui --example screens -- [folder] [width] [height]`.
//!
//! By default they go to `artifacts/B/ui` in 1280 x 720. The forest is the practice course, and a capsule stands in for the hero.

use bevy::camera::RenderTarget;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::state::state::FreelyMutableState;
use ts_contracts::{
    AppState, Course, Figure, Game, MainCamera, Phase, SaveTrouble, SavedGame, Saving, Speech, Stage, Talk,
};
use ts_core::{Difficulty, Errand, HeroId, PersonId, Progress};
use ts_ui::UiPlugin;

#[derive(Resource)]
struct Canvas(Handle<Image>);

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().unwrap_or("artifacts/B/ui".into());
    let mut number = |or: u32| arguments.next().and_then(|text| text.parse().ok()).unwrap_or(or);
    let size = UVec2::new(number(1280), number(720));

    let mut stage = Stage::new(|app| {
        app.add_plugins(UiPlugin);
        look_at_the_forest(app, size);
        app.world_mut()
            .resource_mut::<ts_contracts::Loading>()
            .report("forest", 0.35);
    });
    stage.play(0.5);
    picture(&mut stage, &folder, "00-loading");

    let mut stage = Stage::new(|app| {
        app.add_plugins((UiPlugin, Course(HeroId::Ambra)));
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
    picture(&mut stage, &folder, "01-title");
    go(&mut stage, AppState::MainMenu);
    stage.play(0.5);
    picture(&mut stage, &folder, "02-menu-new");
    // What the player reads instead of finding an empty menu.
    for (trouble, name) in [
        (SaveTrouble::Lost, "02-menu-lost"),
        (SaveTrouble::TooNew, "02-menu-newer"),
    ] {
        stage.world().insert_resource(trouble);
        stage.play(0.5);
        picture(&mut stage, &folder, name);
    }
    press(&mut stage, &[KeyCode::Enter]);
    picture(&mut stage, &folder, "02-menu-newer-question");
    press(&mut stage, &[KeyCode::Escape]);
    // A game that was begun all the same. It is not in the store.
    stage.world().insert_resource(SavedGame(Some(progress.clone())));
    stage.play(0.5);
    picture(&mut stage, &folder, "02-menu-unsaved");
    press(&mut stage, &[KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, &folder, "02-menu-unsaved-question");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowUp]);
    stage.world().insert_resource(SaveTrouble::Restored);
    stage.play(0.5);
    picture(&mut stage, &folder, "02-menu-restored");
    stage.world().insert_resource(SaveTrouble::None);
    stage.play(0.5);
    picture(&mut stage, &folder, "03-menu");
    press(&mut stage, &[KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, &folder, "04-replace");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    press(
        &mut stage,
        &[KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::ArrowDown],
    );
    picture(&mut stage, &folder, "05-options");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, &folder, "06-powers");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, &folder, "07-controls");
    press(&mut stage, &[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    picture(&mut stage, &folder, "08-credits");

    go(&mut stage, AppState::CharacterSelect);
    stage.play(0.5);
    for (index, hero) in HeroId::ALL.iter().enumerate() {
        stage.play(0.8);
        picture(&mut stage, &folder, &format!("1{index}-{}", hero.key()));
        press(&mut stage, &[KeyCode::ArrowDown]);
    }
    press(&mut stage, &[KeyCode::Enter]);
    picture(&mut stage, &folder, "14-trial");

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
        picture(&mut stage, &folder, name);
    }
    stage.world().insert_resource(SaveTrouble::None);
    press(&mut stage, &[KeyCode::KeyC]);
    picture(&mut stage, &folder, "24-sheet");
    // The practice course from above, before and after its only place has been found.
    press(&mut stage, &[KeyCode::Escape, KeyCode::KeyM]);
    picture(&mut stage, &folder, "27-map-start");
    press(&mut stage, &[KeyCode::Escape]);
    stage.world().resource_mut::<Game>().0.places_found = vec!["luogo-villaggio".into()];
    press(&mut stage, &[KeyCode::KeyM]);
    picture(&mut stage, &folder, "27-map-found");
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
        picture(&mut stage, &folder, name);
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
    ] {
        let speech = Speech {
            who,
            text,
            answers: answers.to_vec(),
        };
        stage.world().insert_resource(Talk(Some(speech)));
        go(&mut stage, Phase::Talking);
        stage.play(0.6);
        picture(&mut stage, &folder, name);
    }
    for (phase, name) in [(Phase::Fallen, "21-fallen"), (Phase::Won, "22-won")] {
        go(&mut stage, phase);
        appear(&mut stage, &folder, name);
    }
    go(&mut stage, Phase::Running);
    stage.play(0.2);
    *stage.world().resource_mut::<Saving>() = Saving::Conflict;
    appear(&mut stage, &folder, "23-conflict");
}

/// A page that comes by itself: first its words, then its answers.
fn appear(stage: &mut Stage, folder: &str, name: &str) {
    stage.play(1.3);
    picture(stage, folder, &format!("{name}-words"));
    stage.play(2.2);
    picture(stage, folder, name);
}

/// A camera that stands where the one of the game does while the player chooses.
fn look_at_the_forest(app: &mut App, size: UVec2) {
    let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Canvas(image.clone()));
    app.world_mut().spawn((
        MainCamera,
        Camera3d::default(),
        RenderTarget::Image(image.into()),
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

fn picture(stage: &mut Stage, folder: &str, name: &str) {
    let path = std::path::Path::new(folder).join(format!("{name}.png"));
    std::fs::create_dir_all(folder).expect("the folder can be created");
    let canvas = stage.world().resource::<Canvas>().0.clone();
    let shot = stage
        .world()
        .spawn(Screenshot::image(canvas))
        .observe(save_to_disk(path.clone()))
        .id();
    stage.play_until("the picture", |world| world.get_entity(shot).is_err());
    println!("{}", path.display());
}
