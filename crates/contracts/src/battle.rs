//! Fighting: who can be hurt, how a blow is told to `ts_combat`, and what comes of it.

use bevy::prelude::*;
use ts_core::EnemyKind;

/// An enemy. Created by `ts_enemies` together with `Body` and `Life`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
}

/// Created with the body, full or as `ts_core::Progress` says. Afterwards only `ts_combat` writes it: others hurt with a
/// [`Strike`] and heal through [`Conditions::healing`].
#[derive(Component, Clone, Copy, Debug)]
pub struct Life {
    pub now: f32,
    pub full: f32,
}

impl Life {
    pub fn share(&self) -> f32 {
        (self.now / self.full).clamp(0.0, 1.0)
    }
}

/// The lord of a zone that the hero fights at the moment. Written by `ts_enemies`. Its name and life are shown, it has music of its own,
/// and the camera stands farther away.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BossFight(pub Option<Entity>);

/// Metres to the nearest enemy that knows where the hero is and may get at him. Written by `ts_enemies`, read by `ts_player`: nobody walks on by
/// himself past an enemy that hunts him. Whoever stands on the ground does not count for a hero up on a platform or a vine.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Hunted(pub Option<f32>);

/// Lasting effects on a body, each with the seconds that are left. Whoever causes one raises it, `ts_combat` counts it down.
/// A healing power may end the harmful ones. `ts_enemies` raises `exposed` when an enemy has missed and `guarded` for one in armour, and
/// `healing` for a boss that was left alone.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Neither moves nor strikes.
    pub stunned: f32,
    /// Moves at half speed.
    pub slowed: f32,
    /// Takes double damage.
    pub exposed: f32,
    /// Takes 60 % less damage.
    pub guarded: f32,
    /// Cannot be hurt.
    pub untouchable: f32,
    /// Regains `healing_rate` of its full life every second.
    pub healing: f32,
    pub healing_rate: f32,
    /// Fights what circles around it instead of the hero.
    pub distracted: f32,
    /// The next blow that lands is critical. Ends with that blow.
    pub is_eager: bool,
}

impl Conditions {
    /// Share of the usual speed.
    pub fn pace(&self) -> f32 {
        if self.stunned > 0.0 {
            0.0
        } else if self.slowed > 0.0 {
            0.5
        } else {
            1.0
        }
    }
}

/// A blow that has landed. Weapons, powers, enemies and falls write it in [`SimSet::Attack`](crate::SimSet) or before;
/// `ts_combat` alone turns it into lost life. Without damage it only pushes, pulls or stuns.
#[derive(Message, Clone, Copy, Debug)]
pub struct Strike {
    pub to: Entity,
    /// Who struck. `None` for a fall.
    pub by: Option<Entity>,
    /// Before difficulty, level, conditions and critical hits: `ts_combat` applies all of them, also to falls.
    pub damage: f32,
    pub harm: Harm,
    /// Where it landed.
    pub at: Vec3,
    /// Change of velocity in metres per second. The owner of the body applies it from the [`Wound`].
    pub push: Vec3,
    pub stun: f32,
}

/// Kind of a blow, for its looks and sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Harm {
    Blade,
    Blunt,
    Arrow,
    Water,
    Spark,
    Thorn,
    Venom,
    Mud,
    Fall,
}

/// Somebody lost life, or was only pushed, pulled or stunned: then `lost` is 0, and nobody shows or sounds pain. Written by
/// `ts_combat`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Wound {
    pub strike: Strike,
    /// What it cost in the end.
    pub lost: f32,
    pub is_critical: bool,
}

/// Somebody has no life left. Written by `ts_combat` once per body.
#[derive(Message, Clone, Copy, Debug)]
pub struct Defeat {
    pub who: Entity,
    /// `None` for the hero.
    pub enemy: Option<EnemyKind>,
    pub at: Vec3,
}
