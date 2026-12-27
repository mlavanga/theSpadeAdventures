//! Screens of the game and the order of its systems.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;

/// The screen that is shown. `ts_ui` changes it, except that the title follows by itself when [`Loading`] is done.
///
/// The forest is built once, while loading, and stays: it is the backdrop of the title and the menus as well.
#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Loading,
    Title,
    MainMenu,
    CharacterSelect,
    /// `ts_player` creates the hero on entering. Whatever belongs to the running game carries `DespawnOnExit(InGame)`.
    InGame,
}

/// How far every part is with loading and preparing. A part that has something to do reports 0 while its plugin is built, and
/// 1 when it is done or has given up: nothing may wait for ever. When all have reported 1, the title appears.
///
/// A browser stops for a moment when something is drawn for the first time. So during [`AppState::Loading`] every part shows
/// one specimen of each kind of thing it draws (models, effects) in front of the [`MainCamera`](crate::MainCamera), where the
/// loading screen covers it, for a few frames before it reports 1.
#[derive(Resource, Clone, Debug, Default)]
pub struct Loading(BTreeMap<&'static str, f32>);

impl Loading {
    /// `share` goes from 0 to 1.
    pub fn report(&mut self, part: &'static str, share: f32) {
        self.0.insert(part, share.clamp(0.0, 1.0));
    }

    /// For the bar on the loading screen.
    pub fn share(&self) -> f32 {
        if self.0.is_empty() {
            1.0
        } else {
            self.0.values().sum::<f32>() / self.0.len() as f32
        }
    }

    pub fn is_done(&self) -> bool {
        self.0.values().all(|share| *share >= 1.0)
    }
}

/// What happens inside [`AppState::InGame`]. The simulation runs in `Running` only.
#[derive(SubStates, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum Phase {
    #[default]
    Running,
    /// Set and ended by `ts_ui`. `ts_app` sets it, too, when a phone puts the app away.
    Paused,
    /// Somebody of the village talks to the hero, and everything else waits. Set and ended by `ts_story`; the page is
    /// [`Talk`](crate::Talk).
    Talking,
    /// The hero has fallen. Set by `ts_combat`; `ts_ui` offers to go on from the last altar.
    Fallen,
    /// The heart of the forest burns again. Set by `ts_story`.
    Won,
}

/// Order of the simulation inside `FixedUpdate`, 60 steps a second. It stands still unless the game is running.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimSet {
    /// What the player and the enemies want to do: [`MainAction`](crate::MainAction), decisions of the enemies.
    Intent,
    /// Every change of a [`Body`](crate::Body): feet, vines, dashes, flight.
    Movement,
    /// Weapons, powers and enemies write [`Strike`](crate::Strike)s.
    Attack,
    /// `ts_combat` turns strikes into [`Wound`](crate::Wound)s and [`Defeat`](crate::Defeat)s.
    Damage,
    /// Experience, seeds, altars, new enemies.
    Outcome,
}

/// Order of everything that is only shown, inside `Update`. Bodies already have their place for this frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowSet {
    Camera,
    Animation,
    Effects,
    Interface,
}

/// When one frame takes longer than this, the game becomes slower for a moment instead of leaping ahead: six steps at most.
pub const LONGEST_FRAME: Duration = Duration::from_millis(100);

pub(crate) fn build(app: &mut App) {
    let steps = (
        SimSet::Intent,
        SimSet::Movement,
        SimSet::Attack,
        SimSet::Damage,
        SimSet::Outcome,
    );
    let shows = (
        ShowSet::Camera,
        ShowSet::Animation,
        ShowSet::Effects,
        ShowSet::Interface,
    );
    app.insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource(Time::<Virtual>::from_max_delta(LONGEST_FRAME))
        .init_state::<AppState>()
        .add_sub_state::<Phase>()
        .init_resource::<Loading>()
        .add_systems(Last, show_title.run_if(in_state(AppState::Loading)))
        .configure_sets(FixedUpdate, steps.chain().run_if(in_state(Phase::Running)))
        .configure_sets(Update, shows.chain());
}

fn show_title(loading: Res<Loading>, mut next: ResMut<NextState<AppState>>) {
    if loading.is_done() {
        next.set(AppState::Title);
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};

    use super::*;
    use crate::{Body, ContractsPlugin, Vine, Vines};

    #[derive(Resource, Default)]
    struct Steps(Vec<SimSet>);

    fn count(set: SimSet) -> impl FnMut(ResMut<Steps>) {
        move |mut steps| steps.0.push(set)
    }

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .init_resource::<Steps>();
        app.world_mut().resource_mut::<Loading>().report("forest", 0.0);
        // Registered out of order on purpose.
        for set in [
            SimSet::Outcome,
            SimSet::Attack,
            SimSet::Movement,
            SimSet::Damage,
            SimSet::Intent,
        ] {
            app.add_systems(FixedUpdate, count(set).in_set(set));
        }
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    fn go<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
        app.world_mut().resource_mut::<Steps>().0.clear();
    }

    #[test]
    fn the_simulation_keeps_its_order_and_stands_still_outside_the_running_game() {
        let mut app = game();
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world().resource::<Steps>().0.is_empty(), "runs while loading");
        go(&mut app, AppState::InGame);
        app.update();
        let order = [
            SimSet::Intent,
            SimSet::Movement,
            SimSet::Attack,
            SimSet::Damage,
            SimSet::Outcome,
        ];
        assert_eq!(app.world().resource::<Steps>().0, order);
        for phase in [Phase::Paused, Phase::Talking, Phase::Fallen, Phase::Won] {
            go(&mut app, phase);
            app.update();
            assert!(app.world().resource::<Steps>().0.is_empty(), "runs in {phase:?}");
        }
        go(&mut app, Phase::Running);
        app.update();
        assert_eq!(app.world().resource::<Steps>().0, order, "does not go on after a pause");
    }

    #[test]
    fn the_title_waits_until_every_part_is_ready() {
        let mut app = game();
        let report = |app: &mut App, part, share| {
            app.world_mut().resource_mut::<Loading>().report(part, share);
            app.update();
            app.update();
            let loading = app.world().resource::<Loading>().share();
            (loading, *app.world().resource::<State<AppState>>().get())
        };
        assert_eq!(report(&mut app, "sound", 0.0), (0.0, AppState::Loading));
        assert_eq!(report(&mut app, "forest", 1.0), (0.5, AppState::Loading));
        assert_eq!(report(&mut app, "sound", 7.0), (1.0, AppState::Title));
    }

    #[test]
    fn a_body_is_shown_between_its_last_two_places() {
        let mut app = game();
        go(&mut app, AppState::InGame);
        let body = app
            .world_mut()
            .spawn(Body::new(ts_collision::Shape::HERO, Vec3::ZERO, 0.0))
            .id();
        app.insert_resource(Vines(vec![Vine::new(Vec3::Y * 9.0, 9.0)]));
        let run = |mut bodies: Query<&mut Body>, mut vines: ResMut<Vines>| {
            bodies.iter_mut().for_each(|mut body| body.mover.feet.x += 1.0);
            vines.0[0].tip.x += 1.0;
        };
        app.add_systems(FixedUpdate, run.in_set(SimSet::Movement));
        app.update();
        // Half a step more than the steps that have run.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(
            1.5 / 60.0,
        )));
        app.update();
        let shown = app
            .world()
            .get::<Transform>(body)
            .map(|transform| transform.translation.x);
        assert!(shown.is_some_and(|x| (x - 1.5).abs() < 0.01), "shown at {shown:?}");
        // The rope stays in the hands.
        assert_eq!(shown, Some(app.world().resource::<Vines>().0[0].shown().x));
    }

    /// On a screen that shows more pictures than there are steps, whatever has just moved would tremble behind the page of the pause.
    #[test]
    fn whatever_has_just_moved_comes_to_rest_while_the_game_stands_still() {
        for phase in [Phase::Paused, Phase::Talking, Phase::Fallen, Phase::Won] {
            let mut app = game();
            go(&mut app, AppState::InGame);
            let body = app
                .world_mut()
                .spawn(Body::new(ts_collision::Shape::HERO, Vec3::ZERO, 0.0))
                .id();
            app.insert_resource(Vines(vec![Vine::new(Vec3::Y * 9.0, 9.0)]));
            let run = |mut bodies: Query<&mut Body>, mut vines: ResMut<Vines>| {
                bodies.iter_mut().for_each(|mut body| {
                    body.mover.feet.x += 0.1;
                    body.yaw += 0.1;
                });
                vines.0[0].tip.x += 0.1;
            };
            app.add_systems(FixedUpdate, run.in_set(SimSet::Movement))
                .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(
                    1.0 / 144.0,
                )));
            for _ in 0..20 {
                app.update();
            }
            go(&mut app, phase);
            // The next step comes within three pictures.
            for _ in 0..3 {
                app.update();
            }
            let seen: Vec<_> = (0..20)
                .map(|_| {
                    app.update();
                    let shown = *app.world().get::<Transform>(body).expect("it is there");
                    (shown, app.world().resource::<Vines>().0[0].shown())
                })
                .collect();
            let (body, tip) = seen[0];
            assert!(body.translation.x > 0.1, "nothing has moved");
            let is_at_rest = |(now, end): &(Transform, Vec3)| {
                now.translation.distance(body.translation) < 1e-4
                    && now.rotation.angle_between(body.rotation) < 1e-3
                    && end.distance(tip) < 1e-4
            };
            assert!(seen.iter().all(is_at_rest), "trembles in {phase:?}: {seen:.3?}");
        }
    }
}
