//! What is only seen or heard. Anybody may write these messages; none of them changes the game.

use bevy::prelude::*;
use ts_core::{EnemyKind, PersonId, PowerId, WeaponId};

/// The camera of the forest. Created by `ts_camera` at the start, dressed by `ts_render`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct MainCamera;

/// The render layer of things that are never seen and only throw their shade on what is. The sun shines on layer 0 and on this one, and no
/// camera looks at it.
pub const SHADE_LAYER: usize = 1;

/// A line of text in the middle of the screen for a few seconds. Shown by `ts_hud`.
#[derive(Message, Clone, Debug)]
pub struct Banner {
    /// Key of the text.
    pub text: &'static str,
}

/// Shakes the camera, from 0 to 1. The settings weaken it. Done by `ts_camera`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shake(pub f32);

/// Something shines on the ground around it in this frame. Whoever wants a light writes it in every frame. `ts_materials` shows the few that
/// matter most.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shine {
    pub at: Vec3,
    /// Linear light.
    pub color: Vec3,
    /// How far it reaches in metres.
    pub radius: f32,
}

/// Particles, rings and flashes. Drawn by `ts_combat`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Burst {
    pub effect: Effect,
    pub at: Vec3,
    /// Where it goes or how far it reaches, depending on the effect.
    pub toward: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Something was hit: sparks, splinters or drops by the kind of blow. Written by `ts_combat`.
    Hit(crate::Harm),
    /// Earth and leaves under a landing or a heavy step. Written by `ts_player` and `ts_enemies`.
    Dust,
    /// Leaves come down where a vine was grabbed or left. Written by `ts_player`.
    Leaves,
    /// Somebody steps, lands or falls into water, with the speed `toward`. Written by `ts_player` and `ts_enemies`.
    Splash,
    /// A ring that grows to the length of `toward`. Written by `ts_powers`, like the next ones.
    Shockwave,
    Thorns,
    Pulse,
    Healing,
    Bark,
    Serpent,
    Fireflies,
    /// The hero leaps like a jaguar: `at` is his middle, `toward` the whole way.
    Leap,
    /// An enemy dissolves. Written by `ts_enemies`.
    Vanish,
    /// Written by `ts_story`.
    Seed,
    LevelUp,
    /// The seeds are planted at the foot of the great Ceiba, and its heart burns again: the reward for the whole game. Once, at the heart.
    Awakening,
}

/// Played by `ts_audio`.
#[derive(Message, Clone, Copy, Debug)]
pub struct PlaySound {
    pub sound: Sound,
    /// `None` for the interface.
    pub at: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    // Written by `ts_player`
    Step,
    Land,
    Whoosh,
    VineGrab,
    VineRelease,
    // by `ts_combat`
    /// A blow or a shot with it: a light blade when it starts to move, everything else when it lands or leaves.
    Weapon(WeaponId),
    /// An enemy is struck. What it is made of is heard.
    Struck(EnemyKind),
    EnemyDown(EnemyKind),
    /// A weapon meets a trunk or a stone.
    Scratch,
    HeroHurt,
    /// The hero has stepped aside in time, and the blow goes past him.
    Evaded,
    Fallen,
    // by `ts_powers`
    /// The movement for a power begins,
    Cast,
    /// it breaks loose,
    Power(PowerId),
    /// and there is energy for it again.
    PowerReady,
    CannotCast,
    // by `ts_enemies`
    /// What an enemy cries when it notices the hero and before it strikes.
    Voice(EnemyKind),
    Ambush,
    // by `ts_story`
    Seed,
    LevelUp,
    Altar,
    Victory,
    /// Somebody of the village murmurs while a page is read.
    Speech(PersonId),
    /// The hero drinks Linfa.
    Sip,
    /// A quest begins,
    ErrandNew,
    /// and is finished.
    ErrandDone,
    /// The bell of the village.
    Bell,
    /// The first toucan that comes back.
    Toucan,
    // by `ts_ui`
    MenuMove,
    MenuAccept,
    MenuBack,
}
