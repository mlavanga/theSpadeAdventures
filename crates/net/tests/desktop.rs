//! The desktop program: starts, saves, ends and starts again, with real files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy::window::AppLifecycle;
use ts_contracts::{AppState, Cause, ContractsPlugin, Game, Options, Overwrite, Phase, SaveNow, SavedGame, Saving};
use ts_core::{Difficulty, HeroId, Progress, Settings};
use ts_net::NetPlugin;
use ts_save::{Backend, SAVE, Slot, Store};

/// The folder in which one test plays. It lies in `target/` and is emptied first.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ts_net").join(name);
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn game(level: u32) -> Progress {
    Progress {
        level,
        ..Progress::new(HeroId::Zeno, Difficulty::Medio, 11)
    }
}

struct Program(App);

impl Program {
    /// Starts and waits for the title.
    fn start(folder: Option<&Path>) -> Self {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin));
        app.add_plugins(NetPlugin {
            folder: folder.map(Path::to_owned),
        });
        app.finish();
        app.cleanup();
        let mut program = Self(app);
        program.until("the title", |world| {
            *world.resource::<State<AppState>>().get() == AppState::Title
        });
        program
    }

    fn until(&mut self, what: &str, is_reached: impl Fn(&World) -> bool) {
        let start = Instant::now();
        while !is_reached(self.0.world()) {
            assert!(start.elapsed() < Duration::from_secs(20), "waited in vain for {what}");
            std::thread::sleep(Duration::from_millis(1));
            self.0.update();
        }
    }

    fn get<T: Resource>(&self) -> &T {
        self.0.world().resource::<T>()
    }

    fn play(&mut self, progress: Progress) {
        self.0.insert_resource(Game(progress));
        self.go(AppState::InGame);
    }

    fn go(&mut self, state: AppState) {
        self.0.world_mut().resource_mut::<NextState<AppState>>().set(state);
        self.0.update();
    }

    fn pause(&mut self) {
        self.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
        self.0.update();
    }

    fn save(&mut self) {
        self.0.world_mut().write_message(SaveNow);
        self.0.update();
        assert_eq!(
            *self.get::<Saving>(),
            Saving::Busy,
            "the player sees that something happens"
        );
        assert_eq!(
            self.get::<SavedGame>().0.as_ref(),
            Some(&self.get::<Game>().0),
            "the menu may be there in the next frame"
        );
    }

    fn until_saving_is(&mut self, saving: Saving) {
        self.until(&format!("{saving:?}"), |world| *world.resource::<Saving>() == saving);
    }

    /// The player closes the window or chooses "Esci". The engine takes itself apart later.
    fn end(&mut self) {
        self.0.world_mut().write_message(AppExit::Success);
        self.0.update();
    }
}

fn stored(folder: &Path) -> Option<Progress> {
    let reading = Store::new(Backend::default(), folder).read(Slot::Save);
    let document = reading.expect("the folder can be read").document?;
    Some(SAVE.read(&document).expect("a game of this version"))
}

#[test]
fn a_game_and_the_options_survive_the_program() {
    let folder = folder("survive");
    let mut program = Program::start(Some(&folder));
    assert_eq!(program.get::<SavedGame>().0, None);
    assert_eq!(program.get::<Options>().0, Settings::default());
    program.play(game(3));
    program.save();
    program.until_saving_is(Saving::Idle);
    assert_eq!(program.get::<SavedGame>().0, Some(game(3)));
    assert_eq!(stored(&folder), Some(game(3)));

    // Neither the level gained since nor the slider touched just now is lost when the window is closed.
    program.0.world_mut().resource_mut::<Game>().0.level = 4;
    program.0.world_mut().resource_mut::<Options>().0.volume = 0.25;
    program.0.update();
    program.end();
    assert_eq!(stored(&folder), Some(game(4)));
    drop(program);

    let program = Program::start(Some(&folder));
    assert_eq!(program.get::<SavedGame>().0, Some(game(4)));
    assert_eq!(program.get::<Options>().0.volume, 0.25);
}

/// Cmd+Q on a Mac ends the program without `AppExit`. All that the engine still does is to clear the world: `exiting` in
/// `bevy_winit/src/state.rs`, called because of `applicationWillTerminate`.
#[test]
fn a_game_survives_a_program_that_the_system_ends() {
    let folder = folder("ended");
    let mut program = Program::start(Some(&folder));
    program.play(game(3));
    program.save();
    program.until_saving_is(Saving::Idle);
    program.0.world_mut().resource_mut::<Game>().0.level = 4;
    program.0.update();
    program.0.world_mut().clear_all();
    assert_eq!(stored(&folder), Some(game(4)));
}

/// Safari tells its page nothing when somebody quits it, and a battery that is empty tells nobody anything. Nor does anybody here.
#[test]
fn a_game_survives_an_end_that_nobody_announces() {
    let folder = folder("unannounced");
    let mut program = Program::start(Some(&folder));
    program
        .0
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
    let is_level = |level| {
        let folder = folder.clone();
        move |world: &World| {
            assert_eq!(*world.resource::<Saving>(), Saving::Idle, "nobody has asked for it");
            stored(&folder) == Some(game(level))
        }
    };
    program.play(game(3));
    program.until("the running game in the folder", is_level(3));
    assert_eq!(program.get::<SavedGame>().0, Some(game(3)));

    // Whoever is about to leave often opens the pause first.
    program.0.world_mut().resource_mut::<Game>().0.level = 4;
    program.pause();
    let start = program.get::<Time<Real>>().elapsed();
    program.until("the paused game in the folder", is_level(4));
    let waited = program.get::<Time<Real>>().elapsed() - start;
    assert!(waited < Duration::from_secs(5), "it took {waited:?}");
}

/// A game that somebody has left running on one device must not ask questions on the other one, where he goes on.
#[test]
fn a_game_with_nobody_in_front_of_it_leaves_the_folder_alone() {
    let folder = folder("alone");
    let mut program = Program::start(Some(&folder));
    program
        .0
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
    program.play(game(3));
    program.save();
    program.until_saving_is(Saving::Idle);
    for _ in 0..600 {
        program.0.world_mut().resource_mut::<Game>().0.seconds_played += 0.1;
        program.0.update();
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(stored(&folder), Some(game(3)));
}

/// Nobody tells an app in the background that it is about to be ended: whatever is to survive lies in the folder when its last frame is over.
#[test]
fn an_app_that_goes_into_the_background_has_stored_everything_and_can_come_back() {
    let folder = folder("background");
    let mut program = Program::start(Some(&folder));
    program.play(game(3));
    program.save();
    program.until_saving_is(Saving::Idle);
    for (level, last) in [(4, AppLifecycle::Suspended), (5, AppLifecycle::WillSuspend)] {
        program.0.world_mut().resource_mut::<Game>().0.level = level;
        program.0.world_mut().resource_mut::<Options>().0.volume = 1.0 / level as f32;
        program.0.update();
        program.0.world_mut().write_message(last);
        program.0.update();
        assert_eq!(stored(&folder), Some(game(level)));
        let settings = Store::new(Backend::default(), &folder).read(Slot::Settings);
        let settings = settings.expect("the folder can be read").document.expect("options");
        let settings = ts_save::SETTINGS.read(&settings).expect("options of this version");
        assert_eq!(settings.volume, 1.0 / level as f32);
        program.0.world_mut().write_message(AppLifecycle::Running);
        program.0.update();
    }
    program.0.world_mut().resource_mut::<Game>().0.level = 6;
    program.save();
    program.until_saving_is(Saving::Idle);
    assert_eq!(stored(&folder), Some(game(6)));
}

#[test]
fn options_are_stored_when_the_player_stops_changing_them() {
    let folder = folder("options");
    let mut program = Program::start(Some(&folder));
    let store = Store::new(Backend::default(), &folder);
    let revision = || store.read(Slot::Settings).expect("the folder can be read").revision;
    for step in 1..=10 {
        program.0.world_mut().resource_mut::<Options>().0.volume = step as f32 / 20.0;
        program.0.update();
    }
    assert_eq!(revision(), 0, "a slider that moves is not stored ten times");
    program.until("the options in the store", |_| revision() > 0);
    assert_eq!(revision(), 1);
}

#[test]
fn a_second_program_is_not_overwritten_without_a_question() {
    let folder = folder("conflict");
    let mut program = Program::start(Some(&folder));
    program.play(game(1));
    program.save();
    program.until_saving_is(Saving::Idle);

    let store = Store::new(Backend::default(), &folder);
    store.replace(Slot::Save, None, &SAVE.write(&game(9))).expect("room");
    program.save();
    program.until_saving_is(Saving::Conflict);
    assert_eq!(program.get::<SavedGame>().0, Some(game(9)));
    assert_eq!(stored(&folder), Some(game(9)));

    program.0.world_mut().write_message(Overwrite);
    program.0.update();
    program.until_saving_is(Saving::Idle);
    assert_eq!(stored(&folder), Some(game(1)));
}

#[test]
fn a_folder_that_cannot_be_used_stops_nobody_from_playing() {
    let folder = folder("no-folder");
    fs::create_dir_all(folder.parent().expect("a parent")).expect("room");
    fs::write(&folder, "a file where the folder should be").expect("room");
    let mut program = Program::start(Some(&folder));
    program.play(game(2));
    program.save();
    program.until_saving_is(Saving::Failed(Cause::Other));
    // In the menu the game can still be continued.
    assert_eq!(program.get::<SavedGame>().0, Some(game(2)));

    fs::remove_file(&folder).expect("it was just written");
    program.save();
    program.until_saving_is(Saving::Idle);
    assert_eq!(stored(&folder), Some(game(2)));
}

#[test]
fn a_game_without_a_window_leaves_the_player_s_data_alone() {
    let mut program = Program::start(None);
    assert_eq!(program.get::<SavedGame>().0, None);
    program.play(game(5));
    program.save();
    program.until_saving_is(Saving::Idle);
    program.end();
    assert_eq!(Program::start(None).get::<SavedGame>().0, None);
}
