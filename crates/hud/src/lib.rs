//! `ts_hud` (engine): what the player sees during the game: life, powers, weapons, Linfa, compass, task, target, what Enter does, banners,
//! hints.
//!
//! Everything is created once, while loading, and stays. Systems only write what has changed, and only move things (`UiTransform`)
//! instead of laying them out again. All of it lets the pointer through, because `ts_input` counts everything else as interface.
//!
//! There are two displays, for keys and for fingers (`ts_contracts::Means`), and the player may change at any moment: see `form`.
//!
//! After a change of language everything is hung up anew. Each part keeps its nodes in a resource, and whoever remembers what he has written on
//! them forgets it as soon as that resource is a new one.
//!
//! - The next thing to show: its nodes in one of the modules, hung up in [`hang`], their places for both displays in its `arrange`, and its
//!   system registered below.
//! - The next enemy, power, weapon, place or quest appears by itself. The next goal: `goal::Goal`. The next hint: `hints::Hint`.
//! - What a part of the display does is a `ts_core::Control`. Which key that is, is written in `caps` alone. What a finger presses for it is in
//!   `pads`.
//! - Colours, letters and symbols come from `crates/ui/src/look`, the texts from `assets/i18n/it/hud.ftl`, those of the quests from
//!   `dialoghi.ftl`.

mod brush;
mod caps;
mod compass;
mod eye;
mod form;
mod goal;
mod hands;
mod hints;
#[path = "../../ui/src/look/mod.rs"]
pub mod look;
mod lord;
mod notes;
mod pads;
mod ranks;
mod task;
mod vitals;
mod warnings;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use bevy::ui::UiSystems;
use ts_contracts::{AppState, Finale, Loading, Phase, SaveTrouble, ShowSet};
use ts_i18n::{Language, Value, language};

/// The name under which this part reports to [`Loading`], and the frames in which it shows itself behind the loading screen.
const PART: &str = "hud";
const SHOWN: u32 = 8;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct HudPlugin;

/// Everything that belongs to the display.
#[derive(Component)]
struct Display;

/// All of it but the notes. When the great tree begins to shine, this is gone, and only the words of the story are left.
#[derive(Component)]
struct Business;

/// The top of whatever hangs on the screen, and the language in which it was written.
#[derive(Component)]
struct Hung(Language);

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        look::build(app);
        notes::build(app);
        task::build(app);
        hints::build(app);
        app.init_resource::<UiScale>()
            .init_resource::<goal::Goal>()
            .init_resource::<form::Form>()
            .world_mut()
            .resource_mut::<Loading>()
            .report(PART, 0.0);
        let arrange = || {
            let parts = (
                form::choose,
                vitals::arrange,
                pads::arrange,
                hands::arrange,
                compass::arrange,
                lord::arrange,
                task::arrange,
                notes::arrange,
                hints::arrange,
            );
            let arrange = parts.chain().run_if(resource_changed::<form::Form>);
            (form::fit, arrange).chain()
        };
        let show = (
            (vitals::show, vitals::redden, lord::show).chain(),
            (
                hands::show_powers,
                hands::show_weapons,
                hands::show_flask,
                hands::show_action,
                hands::clear_the_hero,
            )
                .chain()
                .run_if(not(form::is_touch)),
            (pads::show, pads::show_stick).chain().run_if(form::is_touch),
            (
                compass::show,
                compass::show_target,
                warnings::show,
                compass::show_seeds,
                task::show,
            )
                .chain(),
            (notes::name_places, notes::name_quests, notes::show_banners).chain(),
            hints::show,
        );
        app.add_systems(Startup, hang)
            .add_systems(
                OnEnter(AppState::InGame),
                (notes::forget, task::forget, hints::begin, goal::forget),
            )
            .add_systems(OnEnter(Phase::Talking), hints::talked)
            .add_systems(
                Update,
                (
                    translate,
                    arrange(),
                    notes::place_saving,
                    appear,
                    goal::choose.run_if(in_state(AppState::InGame)),
                    show.chain().run_if(in_state(Phase::Running)),
                    // Always, so that the keys are right behind the loading screen and after a pause.
                    caps::write,
                    notes::show_saving.run_if(not(in_state(AppState::Loading))),
                )
                    .chain()
                    .in_set(ShowSet::Interface),
            )
            // Once more, because `ts_ui` may have set another scale since then.
            .add_systems(PostUpdate, arrange().before(UiSystems::Prepare));
    }
}

fn hang(mut commands: Commands) {
    let whole = || Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let display = (Display, Hung(language()), whole(), GlobalZIndex(10), Pickable::IGNORE);
    let root = commands.spawn(display).id();
    let business = |commands: &mut Commands| {
        let layer = (
            Business,
            whole(),
            Visibility::Inherited,
            Pickable::IGNORE,
            ChildOf(root),
        );
        commands.spawn(layer).id()
    };
    let below = business(&mut commands);
    vitals::hang(&mut commands, below);
    hands::hang(&mut commands, below);
    pads::hang(&mut commands, below);
    // The arrow of the enemy at whom the hero aims lies on his star.
    warnings::hang(&mut commands, below);
    let compass = compass::hang(&mut commands, below);
    lord::hang(&mut commands, compass);
    // The dark ground of the story is wider than its words, and goes on below the line of the quest.
    notes::hang(&mut commands, root);
    let above = business(&mut commands);
    task::hang(&mut commands, above);
    hints::hang(&mut commands, above);
}

/// The player has chosen another language.
fn translate(mut commands: Commands, all: Query<(Entity, &Hung)>, mut form: ResMut<form::Form>) {
    if all.iter().all(|(_, hung)| hung.0 == language()) {
        return;
    }
    for (old, _) in &all {
        commands.entity(old).despawn();
    }
    hang(commands);
    // Now it is all in one heap: whoever arranges it waits for this.
    form.set_changed();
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
    finale: Res<Finale>,
    mut displays: Query<&mut Visibility, With<Display>>,
    mut business: Query<&mut Visibility, (With<Business>, Without<Display>)>,
) {
    let is_loading = *state.get() == AppState::Loading;
    if is_loading {
        *frames += 1;
        if *frames == SHOWN {
            loading.report(PART, 1.0);
        }
    }
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    for mut visibility in &mut business {
        visibility.set_if_neq(if finale.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut visibility in &mut displays {
        visibility.set_if_neq(if is_running || is_loading {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
