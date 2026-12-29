//! `ts_net` (engine): keeps the saved game and the options. In the browser the server does it (`bins/thespade-server`), the desktop program
//! writes into the data folder of the system, the apps for phones and tablets into the folder that nobody but the app may open.
//!
//! The running game is stored when somebody asks for it (`SaveNow`), when the page or the program says that it ends, and in between by itself,
//! because not every end is announced.
//!
//! - `desk`: the rules, without engine and network: what is sent when, and what the player hears about it.
//! - `browser` and `desktop`: carry the requests and stay on watch for the end of the page or the program.
//!
//! **One more thing to keep:** a `ts_save::Slot` with its schema, one more desk in [`line::Line`] and its place in [`keep`].

mod desk;
mod line;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod carrier;
#[cfg(not(target_arch = "wasm32"))]
#[path = "desktop.rs"]
mod carrier;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{AppState, Game, Loading, Options, Overwrite, Phase, SaveNow, SaveTrouble, SavedGame, Saving};
use ts_core::{Progress, Settings};

use line::Line;

/// The name under which this part reports to [`Loading`].
const PART: &str = "net";
/// The game begins after so many seconds even if nobody has said what is stored.
const LONGEST_WAIT: f32 = 5.0;
const LONGEST_FRAME: f32 = 0.1;
/// An option is stored when it has not changed for so long, because a slider changes it many times.
const SETTLES: f32 = 0.5;

/// Reads [`SavedGame`] and [`Options`] at the start and stores [`Game`] and [`Options`].
#[derive(Debug, Default, Clone)]
pub struct NetPlugin {
    /// Where the desktop program keeps its data, instead of the folder of the system.
    #[cfg(not(target_arch = "wasm32"))]
    pub folder: Option<std::path::PathBuf>,
}

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
        app.add_systems(Last, keep);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_message::<bevy::window::AppLifecycle>()
            .add_systems(Last, carrier::rest.after(keep))
            .add_systems(Last, carrier::finish.after(keep).in_set(bevy::app::OnAppExitSystems));
    }

    /// By now it is known whether there is a window.
    fn finish(&self, app: &mut App) {
        #[cfg(target_arch = "wasm32")]
        let line = Line::new(carrier::Carrier);
        #[cfg(target_arch = "wasm32")]
        carrier::listen(&line);
        #[cfg(not(target_arch = "wasm32"))]
        let line = Line::new(carrier::Carrier::new(self.store(app)));
        #[cfg(not(target_arch = "wasm32"))]
        app.insert_resource(carrier::Farewell(line.clone()));
        app.insert_resource(line);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl NetPlugin {
    fn store(&self, app: &mut App) -> Option<ts_save::Store> {
        use bevy::window::PrimaryWindow;
        use ts_save::{Backend, Store};

        let mut windows = app.world_mut().query_filtered::<(), With<PrimaryWindow>>();
        let folder = match &self.folder {
            Some(folder) => folder.clone(),
            // Nobody plays without a window. What takes pictures of the game must not touch the game of whoever sits at this computer.
            None if windows.iter(app.world()).next().is_none() => return Some(Store::in_memory()),
            None => data_folder()?,
        };
        Some(Store::new(Backend::default(), &folder))
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use ts_save::data_folder;

#[cfg(target_os = "android")]
fn data_folder() -> Option<std::path::PathBuf> {
    bevy::android::ANDROID_APP.get()?.internal_data_path()
}

/// What the game knows and says.
#[derive(SystemParam)]
struct Talk<'w, 's> {
    state: Res<'w, State<AppState>>,
    phase: Option<Res<'w, State<Phase>>>,
    game: Option<Res<'w, Game>>,
    saved: ResMut<'w, SavedGame>,
    trouble: ResMut<'w, SaveTrouble>,
    saving: ResMut<'w, Saving>,
    options: ResMut<'w, Options>,
    loading: ResMut<'w, Loading>,
    save_now: MessageReader<'w, 's, SaveNow>,
    overwrite: MessageReader<'w, 's, Overwrite>,
}

/// What the last frame left behind.
#[derive(Default)]
struct Notes {
    is_ready: bool,
    waited: f32,
    /// The options that are stored or about to be. Before anybody has read the stored ones: those with which the game has begun.
    options: Option<Settings>,
    has_read_options: bool,
    /// Seconds until they are stored.
    settles: Option<f32>,
}

fn keep(line: Res<Line>, time: Res<Time<Real>>, mut talk: Talk, mut notes: Local<Notes>) {
    let seconds = time.delta_secs();
    talk.keep_game(&line, seconds);
    talk.keep_options(&line, seconds, &mut notes);
    if !notes.is_ready {
        // While a frame lasts nobody can hear an answer, and the frames that build the forest are long.
        notes.waited += seconds.min(LONGEST_FRAME);
        notes.is_ready = notes.waited > LONGEST_WAIT || line.save().is_asked() && line.settings().is_asked();
        if notes.is_ready {
            talk.loading.report(PART, 1.0);
        }
    }
    line.send();
}

impl Talk<'_, '_> {
    fn keep_game(&mut self, line: &Line, seconds: f32) {
        let mut desk = line.save();
        desk.pass(seconds);
        let is_in_game = *self.state.get() == AppState::InGame;
        // `ts_ui` puts the chosen game there and closes the curtain.
        let is_chosen = !is_in_game && self.game.as_ref().is_some_and(DetectChanges::is_changed);
        desk.play(is_in_game, is_chosen);
        let game = self.game.as_ref().map(|game| &game.0);
        desk.follow(game.filter(|_| is_in_game));
        let wants_to_save = self.save_now.read().last().is_some();
        let wants_to_replace = self.overwrite.read().last().is_some();
        if let Some(game) = game {
            if wants_to_save {
                desk.store(game.clone());
            }
            if wants_to_replace {
                desk.overwrite(game.clone());
            }
        }
        // Many a player opens the pause before he leaves.
        let is_paused = self.phase.as_ref().is_some_and(|phase| *phase.get() == Phase::Paused);
        desk.keep_up(is_paused, has_happened);
        // In the next frame the menu may be there already. It draws itself anew when this changes.
        if let Some(news) = desk.news()
            && self.saved.0 != news
        {
            self.saved.0 = news;
        }
        self.trouble.set_if_neq(desk.trouble());
        // The indicator tells of a success only after `Busy`, so one that comes late takes this way as well.
        let is_late = matches!(*self.saving, Saving::Failed(_)) && desk.saving() == Saving::Idle;
        let saving = if is_late { Saving::Busy } else { desk.saving() };
        self.saving.set_if_neq(saving);
    }

    fn keep_options(&mut self, line: &Line, seconds: f32, notes: &mut Notes) {
        let mut desk = line.settings();
        desk.pass(seconds);
        let known = notes.options.get_or_insert_with(|| self.options.0.clone());
        if !desk.is_read() {
            // What the player changes until then must not replace options that nobody has seen yet.
            return;
        }
        if !std::mem::replace(&mut notes.has_read_options, true)
            && let Some(Some(stored)) = desk.news()
        {
            let both = on_top(&self.options.0, known, &stored);
            *known = stored;
            if self.options.0 != both {
                self.options.0 = both;
            }
        }
        let is_changed = self.options.0 != *known;
        if let Some(Some(news)) = desk.news()
            && !is_changed
            && notes.settles.is_none()
            && news != *known
        {
            self.options.0 = news.clone();
            *known = news;
        }
        if is_changed {
            *known = self.options.0.clone();
            notes.settles = Some(SETTLES);
        }
        desk.follow(notes.settles.is_some().then_some(known));
        if let Some(left) = &mut notes.settles {
            *left -= seconds;
            if *left <= 0.0 {
                notes.settles = None;
                if !desk.has(known) {
                    desk.store(known.clone());
                }
            }
        }
    }
}

/// Whether anything has happened to the hero. That time goes by is nothing: a game that somebody has left running would otherwise come between
/// him and the device on which he goes on.
fn has_happened(before: &Progress, now: &Progress) -> bool {
    *now != Progress {
        seconds_played: now.seconds_played,
        ..before.clone()
    }
}

/// The stored options with what the player has changed since `start`.
fn on_top(now: &Settings, start: &Settings, stored: &Settings) -> Settings {
    fn newer<T: Clone + PartialEq>(now: &T, start: &T, stored: &T) -> T {
        if now == start { stored.clone() } else { now.clone() }
    }
    let mut learnt = stored.learnt.clone();
    learnt.extend(now.learnt.iter().filter(|hint| !stored.learnt.contains(hint)).cloned());
    Settings {
        difficulty: newer(&now.difficulty, &start.difficulty, &stored.difficulty),
        quality: newer(&now.quality, &start.quality, &stored.quality),
        is_smooth: newer(&now.is_smooth, &start.is_smooth, &stored.is_smooth),
        volume: newer(&now.volume, &start.volume, &stored.volume),
        music: newer(&now.music, &start.music, &stored.music),
        ambience: newer(&now.ambience, &start.ambience, &stored.ambience),
        effects: newer(&now.effects, &start.effects, &stored.effects),
        camera_shake: newer(&now.camera_shake, &start.camera_shake, &stored.camera_shake),
        is_calm: newer(&now.is_calm, &start.is_calm, &stored.is_calm),
        has_large_texts: newer(&now.has_large_texts, &start.has_large_texts, &stored.has_large_texts),
        language: newer(&now.language, &start.language, &stored.language),
        keys: newer(&now.keys, &start.keys, &stored.keys),
        learnt,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use ts_contracts::ContractsPlugin;
    use ts_core::Difficulty;
    use ts_save::{Reading, SETTINGS};

    use super::*;
    use crate::desk::Answer;

    /// A server that cannot be reached at first. Meanwhile the player learns the first hint, which changes the options by itself.
    #[test]
    fn what_changes_before_the_store_answers_comes_on_top_of_the_stored_options() {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
        let line = Line::new(carrier::Carrier::new(None));
        app.insert_resource(line.clone()).add_systems(Last, keep);
        app.update();
        let hint = "impara-corri".to_owned();
        app.world_mut().resource_mut::<Options>().0.learnt.push(hint.clone());
        (0..20).for_each(|_| app.update());
        let learnt = app.world().resource::<Options>().0.clone();
        assert!(
            !line.settings().has(&learnt),
            "it would replace options that nobody has seen"
        );

        let before = Settings {
            volume: 0.25,
            difficulty: Difficulty::Difficile,
            learnt: vec!["impara-meta".into()],
            ..Settings::default()
        };
        line.settings().answered(Answer::Read(Reading {
            document: Some(SETTINGS.write(&before)),
            revision: 7,
            trouble: None,
        }));
        (0..20).for_each(|_| app.update());
        let both = Settings {
            learnt: vec!["impara-meta".into(), hint],
            ..before
        };
        assert_eq!(app.world().resource::<Options>().0, both);
        assert!(line.settings().has(&both), "it is on its way to the store");
    }
}
