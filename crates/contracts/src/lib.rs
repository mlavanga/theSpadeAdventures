//! `ts_contracts` (engine): everything on which two engine crates have to agree.
//!
//! An engine crate depends on this crate and never on another engine crate (plan 6.2). Every item says who writes it. All
//! others only read it.
//! Through `ts_unify` this crate gives all of them the same third-party features, so the engine compiles once.
//!
//! ```text
//! frame:  ts_input ─ Intent ─┐
//! step:   Intent → Movement → Attack → Damage → Outcome      SimSet, 60 times a second
//! frame:  bodies → camera → effects → interface              ShowSet
//! ```

mod battle;
mod body;
#[cfg(not(target_arch = "wasm32"))]
mod course;
mod flow;
mod player;
mod realm;
mod session;
mod show;
#[cfg(not(target_arch = "wasm32"))]
mod stage;
mod story;
mod touch;

use bevy::prelude::*;

pub use battle::{BossFight, Conditions, Defeat, Enemy, Harm, Hunted, Life, Strike, Wound};
pub use body::{Act, Body, Deed, pick};
pub use flow::{AppState, LONGEST_FRAME, Loading, Phase, ShowSet, SimSet};
pub use player::{
    Dash, Energy, Figure, FrameInput, Hero, Intent, Journey, MainAction, Panel, Recharge, Target, Travel, Way,
};
pub use realm::{
    Coarse, Detail, ImageSize, Landmark, Offers, Places, Realm, Rungs, Surface, Surroundings, Vine, Vines,
};
pub use session::{
    Cause, Game, Keep, KeyHeard, Listening, Options, Overwrite, Respawn, Resume, SaveNow, SaveTrouble, SavedGame,
    Saving, SeedFound,
};
pub use show::{Banner, Burst, Effect, MainCamera, PlaySound, SHADE_LAYER, Shake, Shine, Sound};
pub use story::{Answer, Does, Finale, Follow, GoalAt, Person, Speech, Talk};
pub use touch::{Fingers, IS_HANDHELD, Means, Pad, TOUCH_DESIGN};
#[cfg(not(target_arch = "wasm32"))]
pub use {
    course::{Course, course},
    stage::Stage,
};

/// The element of the page that the game is drawn into (`web/index.html`). `ts_app` opens it, `ts_input` listens to it.
pub const CANVAS: &str = "#game";

/// Registers every state, message and resource of this crate, the order of the systems, and the smooth display of bodies.
#[derive(Debug, Default, Clone, Copy)]
pub struct ContractsPlugin;

impl Plugin for ContractsPlugin {
    fn build(&self, app: &mut App) {
        flow::build(app);
        body::build(app);
        realm::build(app);
        app.init_resource::<FrameInput>()
            .init_resource::<Intent>()
            .init_resource::<MainAction>()
            .init_resource::<Target>()
            .init_resource::<Journey>()
            .init_resource::<BossFight>()
            .init_resource::<Hunted>()
            .init_resource::<Talk>()
            .init_resource::<GoalAt>()
            .init_resource::<Finale>()
            .init_resource::<Listening>()
            .init_resource::<Means>()
            .init_resource::<Fingers>()
            .init_resource::<Resume>()
            .init_resource::<Options>()
            .init_resource::<SavedGame>()
            .init_resource::<SaveTrouble>()
            .init_resource::<Saving>()
            .add_message::<Answer>()
            .add_message::<Banner>()
            .add_message::<Burst>()
            .add_message::<Dash>()
            .add_message::<Defeat>()
            .add_message::<Follow>()
            .add_message::<Keep>()
            .add_message::<KeyHeard>()
            .add_message::<Overwrite>()
            .add_message::<PlaySound>()
            .add_message::<Respawn>()
            .add_message::<SaveNow>()
            .add_message::<SeedFound>()
            .add_message::<Shake>()
            .add_message::<Shine>()
            .add_message::<Strike>()
            .add_message::<Travel>()
            .add_message::<Wound>();
    }
}
