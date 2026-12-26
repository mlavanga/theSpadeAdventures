//! `ts_animation` (engine): gives every [`Figure`](ts_contracts::Figure) the model of its hero and shows what the body does, and
//! gives every [`Person`](ts_contracts::Person) of the village a body that stands, talks, dances and turns to the hero.
//!
//! The next hero: describe its clothes in `spikes/s7-character/tools/lib/heroes/`, let `fetch.mjs` write
//! `assets/characters/<key>.glb`, and add its size and body to `assets/data/looks.ron`. A new weapon: its shape in
//! `lib/heroes/weapons.mjs`, its blows in `looks.ron`. A new movement: name the clip in `clips.rs` and in `characters.json`.
//! Somebody of the village who has worn the body of a hero gets one of his own: `model` in his entry in `looks.ron`. How all of them
//! behave: `dress/people.rs`, with its numbers in `people` of `looks.ron`.
//!
//! The clips are sampled here instead of by the engine's animation player: a pose is a plain value, so steps can follow the
//! ground, arms can reach for a rope, and everything blends from whatever was shown last.

use bevy::prelude::*;
use ts_contracts::{Loading, ShowSet};

mod clips;
mod dress;
mod load;
mod looks;
mod motion;
mod pose;

pub use clips::Clip;
pub use dress::Still;
pub(crate) use load::Wardrobe;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<clips::Clips>()
            .init_asset_loader::<clips::ClipsLoader>()
            .init_resource::<Loading>()
            .add_systems(FixedFirst, dress::remember)
            .add_systems(
                Update,
                (
                    load::invite,
                    load::prepare,
                    dress::dress,
                    dress::animate,
                    dress::people::behave,
                )
                    .chain()
                    .in_set(ShowSet::Animation),
            );
        app.world_mut().resource_mut::<Loading>().report(load::PART, 0.0);
    }

    fn finish(&self, app: &mut App) {
        app.init_resource::<Wardrobe>();
    }
}
