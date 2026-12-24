//! `ts_hud` (engine): what the player sees during the game: life, powers, weapons, compass, target, what Enter does, banners, hints.
//!
//! Everything is created once, while loading, and stays. Systems only write what has changed, and only move things (`UiTransform`)
//! instead of laying them out again. All of it lets the pointer through, because `ts_input` counts everything else as interface.
//!
//! - The next thing to show: its nodes and its system in one of the modules, the nodes hung up in [`hang`], the system registered below.
//! - The next enemy, power, weapon or place appears by itself. The next goal: `compass::Goal`. The next hint: `hints::Hint`.
//! - Colours, letters and symbols come from `crates/ui/src/look`, the texts from `assets/i18n/it/hud.ftl`.

mod brush;
mod compass;
mod eye;
mod hands;
mod hints;
#[path = "../../ui/src/look/mod.rs"]
pub mod look;
mod notes;
mod vitals;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use ts_contracts::{AppState, Loading, Phase, SaveTrouble, ShowSet};
use ts_i18n::Value;

/// The name under which this part reports to [`Loading`], and the frames in which it shows itself behind the loading screen.
const PART: &str = "hud";
const SHOWN: u32 = 8;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct HudPlugin;

/// Everything that belongs to the display.
#[derive(Component)]
struct Display;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        look::build(app);
        notes::build(app);
        hints::build(app);
        app.init_resource::<UiScale>()
            .init_resource::<compass::Goal>()
            .world_mut()
            .resource_mut::<Loading>()
            .report(PART, 0.0);
        let show = (
            (vitals::show, vitals::redden).chain(),
            (
                hands::show_powers,
                hands::show_weapons,
                hands::show_action,
                hands::clear_the_hero,
            )
                .chain(),
            (
                compass::choose,
                compass::show,
                compass::show_target,
                compass::show_seeds,
            )
                .chain(),
            (notes::name_places, notes::show_banners).chain(),
            hints::show,
        );
        app.add_systems(Startup, hang)
            .add_systems(
                OnEnter(AppState::InGame),
                (notes::forget, hints::begin, compass::forget),
            )
            .add_systems(
                Update,
                (
                    appear,
                    show.chain().run_if(in_state(Phase::Running)),
                    notes::show_saving.run_if(not(in_state(AppState::Loading))),
                )
                    .chain()
                    .in_set(ShowSet::Interface),
            );
    }
}

fn hang(mut commands: Commands) {
    let root = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let root = commands.spawn((Display, root, GlobalZIndex(10), Pickable::IGNORE)).id();
    vitals::hang(&mut commands, root);
    hands::hang(&mut commands, root);
    compass::hang(&mut commands, root);
    notes::hang(&mut commands, root);
    hints::hang(&mut commands, root);
}

/// For the texts about the altars: whether they save the game. Not if a newer version of the game has written what is there.
fn saves(trouble: &SaveTrouble) -> (&'static str, Value<'static>) {
    let saves = if *trouble == SaveTrouble::TooNew { "no" } else { "si" };
    ("salva", saves.into())
}

/// Shown while the game runs, and as a specimen while it loads.
fn appear(
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    mut loading: ResMut<Loading>,
    mut frames: Local<u32>,
    mut displays: Query<&mut Visibility, With<Display>>,
) {
    let is_loading = *state.get() == AppState::Loading;
    if is_loading {
        *frames += 1;
        if *frames == SHOWN {
            loading.report(PART, 1.0);
        }
    }
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    for mut visibility in &mut displays {
        visibility.set_if_neq(if is_running || is_loading {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
