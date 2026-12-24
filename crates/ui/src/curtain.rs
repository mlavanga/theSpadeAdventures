//! Darkens the picture for a moment when the camera jumps to another place, like a cut in a film.

use bevy::prelude::*;
use ts_contracts::{AppState, Keep};

use crate::look::approach;

/// Seconds to darken, and to become bright again.
const CLOSES: f32 = 0.2;
const OPENS: f32 = 0.45;
/// Frames in the dark, in which the new scene finds its place.
const REST: u32 = 3;

/// What happens while it is dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    Screen(AppState),
    /// Saves the running game and leaves it.
    Menu,
}

#[derive(Resource, Debug, Default)]
pub struct Curtain {
    waiting: Option<Behind>,
    darkness: f32,
    rest: u32,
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
    mut curtain: ResMut<Curtain>,
    mut next: ResMut<NextState<AppState>>,
    mut keep: MessageWriter<Keep>,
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
            next.set(match behind {
                Behind::Screen(state) => state,
                Behind::Menu => {
                    keep.write(Keep);
                    AppState::MainMenu
                }
            });
        }
    } else if curtain.rest > 0 {
        curtain.rest -= 1;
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
