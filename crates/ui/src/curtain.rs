//! Darkens the picture for a moment when the camera jumps to another place, like a cut in a film.

use bevy::prelude::*;
use ts_contracts::{AppState, Keep, Phase, Respawn, Surroundings};

use crate::look::approach;

/// Seconds to darken, and to become bright again.
const CLOSES: f32 = 0.2;
const OPENS: f32 = 0.45;
/// Frames in the dark, in which the new scene finds its place.
const REST: u32 = 3;
/// Seconds after which it opens even if the forest around the camera is not complete.
const PATIENCE: f32 = 2.5;

/// What happens while it is dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    Screen(AppState),
    /// Saves the running game and leaves it.
    Menu,
    /// The hero gets up at its last altar.
    Altar,
}

#[derive(Resource, Debug, Default)]
pub struct Curtain {
    waiting: Option<Behind>,
    darkness: f32,
    rest: u32,
    /// Seconds that it has been waiting for the forest.
    waited: f32,
}

impl Curtain {
    pub fn close(&mut self, behind: Behind) {
        // The first choice counts, not a second click in the dark.
        self.waiting.get_or_insert(behind);
    }

    /// The player waits for something else to appear.
    pub fn is_closing(&self) -> bool {
        self.waiting.is_some()
    }

    /// The whole picture can be seen, and nothing is about to change it.
    pub fn is_open(&self) -> bool {
        self.waiting.is_none() && self.darkness == 0.0
    }
}

#[derive(Component)]
pub struct Cloth;

pub fn build(app: &mut App) {
    app.init_resource::<Curtain>().add_systems(Startup, hang);
}

fn hang(mut commands: Commands) {
    commands.spawn((
        Cloth,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::BLACK.with_alpha(0.0)),
        GlobalZIndex(90),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

pub fn draw(
    time: Res<Time<Real>>,
    surroundings: Res<Surroundings>,
    mut curtain: ResMut<Curtain>,
    mut next: ResMut<NextState<AppState>>,
    mut next_phase: ResMut<NextState<Phase>>,
    mut keep: MessageWriter<Keep>,
    mut respawn: MessageWriter<Respawn>,
    mut cloths: Query<(&mut BackgroundColor, &mut Visibility), With<Cloth>>,
) {
    if curtain.waiting.is_none() && curtain.darkness == 0.0 {
        return;
    }
    let delta = time.delta_secs();
    if let Some(behind) = curtain.waiting {
        curtain.darkness = approach(curtain.darkness, 1.0, delta, CLOSES);
        if curtain.darkness >= 1.0 {
            curtain.waiting = None;
            curtain.rest = REST;
            curtain.waited = 0.0;
            match behind {
                Behind::Screen(state) => next.set(state),
                Behind::Menu => {
                    keep.write(Keep);
                    next.set(AppState::MainMenu);
                }
                Behind::Altar => {
                    respawn.write(Respawn);
                    next_phase.set(Phase::Running);
                }
            }
        }
    } else if curtain.rest > 0 {
        curtain.rest -= 1;
    } else if curtain.darkness >= 1.0 && surroundings.0 < 1.0 && curtain.waited < PATIENCE {
        curtain.waited += delta;
    } else {
        curtain.darkness = approach(curtain.darkness, 0.0, delta, OPENS);
    }
    for (mut color, mut visibility) in &mut cloths {
        color.0.set_alpha(curtain.darkness);
        let is_there = curtain.darkness > 0.0;
        visibility.set_if_neq(if is_there {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
