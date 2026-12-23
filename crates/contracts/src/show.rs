//! What is only seen or heard. Anybody may write these messages; none of them changes the game.

use bevy::prelude::*;

/// The camera of the forest. Created by `ts_camera` at the start, dressed by `ts_render`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct MainCamera;

/// A line of text in the middle of the screen for a few seconds. Shown by `ts_hud`.
#[derive(Message, Clone, Debug)]
pub struct Banner {
    /// Key of the text.
    pub text: &'static str,
}

/// Shakes the camera, from 0 to 1. The settings weaken it. Done by `ts_camera`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Shake(pub f32);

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
    /// A ring that grows to the length of `toward`. Written by `ts_powers`, like the next ones.
    Shockwave,
    Thorns,
    Pulse,
    Healing,
    Bark,
    Serpent,
    Fireflies,
    /// An enemy dissolves. Written by `ts_enemies`.
    Vanish,
    /// Written by `ts_story`.
    Seed,
    LevelUp,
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
    Blade,
    Heavy,
    Bow,
    Water,
    Spark,
    Hit,
    HeroHurt,
    EnemyDown,
    Fallen,
    // by `ts_powers`
    Cast,
    CannotCast,
    Shockwave,
    Heal,
    // by `ts_enemies`
    SpiderHiss,
    DroneSaw,
    TrollRoar,
    Ambush,
    // by `ts_story`
    Seed,
    LevelUp,
    Altar,
    Victory,
    // by `ts_ui`
    MenuMove,
    MenuAccept,
    MenuBack,
}
