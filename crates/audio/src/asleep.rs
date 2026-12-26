//! An app that is out of sight is silent, and it stays silent until the player goes on: whoever takes the phone out of a pocket finds the page
//! of the pause, not the noise of the forest.

use bevy::audio::{AudioSink, AudioSinkPlayback};
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use ts_contracts::Phase;

/// For systems that put a program into the background, which is Android alone. Nothing else ever hears of it.
#[derive(Debug, Default, Clone)]
pub struct AsleepPlugin;

impl Plugin for AsleepPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sleep>()
            .add_message::<AppLifecycle>()
            // The frame in which the app hears that it has to go is its last one.
            .add_systems(PostUpdate, (notice, silence).chain());
    }
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Sleep {
    #[default]
    Awake,
    /// Nobody sees the app.
    Away,
    /// Somebody does, but has not touched *Riprendi* yet.
    Dozing,
}

fn notice(mut changes: MessageReader<AppLifecycle>, phase: Option<Res<State<Phase>>>, mut sleep: ResMut<Sleep>) {
    let mut next = *sleep;
    for change in changes.read() {
        next = match change {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => Sleep::Away,
            AppLifecycle::Running if next == Sleep::Away => Sleep::Dozing,
            _ => next,
        };
    }
    // On the pages before the game there is nothing to go on with.
    if next == Sleep::Dozing && phase.is_none_or(|phase| *phase.get() != Phase::Paused) {
        next = Sleep::Awake;
    }
    sleep.set_if_neq(next);
}

/// Our mixer is one endless sound of the engine. While that is stopped, the clock of the mixer stands still, and so do music and forest.
fn silence(
    sleep: Res<Sleep>,
    new: Query<(), Added<AudioSink>>,
    sinks: Query<&AudioSink>,
    #[cfg(not(target_arch = "wasm32"))] speaker: Option<NonSendMut<crate::platform::Speaker>>,
) {
    if !sleep.is_changed() && new.is_empty() {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(mut speaker) = speaker {
        speaker.rest(*sleep != Sleep::Awake);
    }
    for sink in &sinks {
        match *sleep {
            Sleep::Awake => sink.play(),
            Sleep::Away | Sleep::Dozing => sink.pause(),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use ts_contracts::{AppState, ContractsPlugin};

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, ContractsPlugin, AsleepPlugin));
        app.update();
        app
    }

    fn after(app: &mut App, change: AppLifecycle) -> Sleep {
        app.world_mut().write_message(change);
        app.update();
        *app.world().resource::<Sleep>()
    }

    fn go<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
    }

    #[test]
    fn the_app_is_silent_from_its_last_frame_until_the_player_goes_on() {
        let mut app = app();
        go(&mut app, AppState::InGame);
        assert_eq!(*app.world().resource::<Sleep>(), Sleep::Awake);
        // `ts_app` lets the game pause in the same frame.
        go(&mut app, Phase::Paused);
        assert_eq!(after(&mut app, AppLifecycle::Suspended), Sleep::Away);
        assert_eq!(after(&mut app, AppLifecycle::Running), Sleep::Dozing);
        app.update();
        assert_eq!(*app.world().resource::<Sleep>(), Sleep::Dozing, "the page of the pause");
        go(&mut app, Phase::Running);
        assert_eq!(*app.world().resource::<Sleep>(), Sleep::Awake);
        // The next pause is one of the usual ones.
        go(&mut app, Phase::Paused);
        assert_eq!(*app.world().resource::<Sleep>(), Sleep::Awake);
    }

    #[test]
    fn in_the_menu_the_sound_comes_back_with_the_app() {
        let mut app = app();
        assert_eq!(after(&mut app, AppLifecycle::Running), Sleep::Awake, "the start");
        assert_eq!(after(&mut app, AppLifecycle::WillSuspend), Sleep::Away);
        assert_eq!(after(&mut app, AppLifecycle::Suspended), Sleep::Away);
        assert_eq!(after(&mut app, AppLifecycle::Running), Sleep::Awake);
    }
}
