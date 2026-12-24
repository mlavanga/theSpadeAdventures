//! The hero and what the player wants.

use bevy::prelude::*;
use ts_core::{HeroId, PersonId, PowerId, WeaponId};

/// The one hero of the running game. Created by `ts_player` together with `Body`, `Figure`, `Life`, `Energy`, `Recharge` and
/// `Way`, from [`Game`](crate::Game) and the full values of `ts_rules`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Hero {
    pub id: HeroId,
    /// The weapon in hand: 0 or 1. Written by `ts_combat`, here and in [`Figure`].
    pub held: u8,
}

impl Hero {
    pub fn weapon(&self) -> WeaponId {
        self.id.weapons()[usize::from(self.held & 1)]
    }

    pub fn power(&self, slot: u8) -> PowerId {
        self.id.powers()[usize::from(slot & 1)]
    }
}

/// Fuel of the powers. After its creation written by `ts_powers`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Energy {
    pub now: f32,
    pub full: f32,
}

/// Seconds until each power can be cast again, and how long that takes altogether. Written by `ts_powers`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Recharge {
    pub left: [f32; 2],
    pub whole: [f32; 2],
}

/// Shows the model of a hero with the weapon in hand as a child of this entity: the hero of the game, or the one on the
/// screen where the player chooses. Written by whoever creates the entity, dressed by `ts_animation`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform, Visibility)]
pub struct Figure {
    pub hero: HeroId,
    pub held: u8,
}

/// How the hero gets around at the moment. Written by `ts_player`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    /// On foot, or in the air if the body has no ground.
    #[default]
    Free,
    /// Hangs on the vine with this index in [`Vines`](crate::Vines).
    Vine(usize),
    /// Climbs that vine: up for positive speeds, in metres per second.
    Climb(usize, f32),
    /// Rushes ahead and steers nothing: a dodge or a power.
    Dash,
}

/// Input that acts within the frame. Written by `ts_input` before `Update`.
#[derive(Resource, Clone, Copy, Debug)]
pub struct FrameInput {
    /// Factor for the distance of the camera: 1 leaves it.
    pub zoom: f32,
    /// Turn of the camera in radians: to the right and up.
    pub orbit: Vec2,
    /// Esc or P was pressed.
    pub toggle_pause: bool,
    /// The page lost the focus, was hidden or left full screen: the game has to pause.
    pub is_interrupted: bool,
    /// The key for one of these pages was pressed while the game runs. `ts_ui` opens it and pauses the game.
    pub panel: Option<Panel>,
}

/// A page that has a key of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Map,
    /// The hero and the quests.
    Sheet,
}

impl Default for FrameInput {
    /// Nothing happens.
    fn default() -> Self {
        Self {
            zoom: 1.0,
            orbit: Vec2::ZERO,
            toggle_pause: false,
            is_interrupted: false,
            panel: None,
        }
    }
}

/// What the player wants during one fixed step. Written by `ts_input` before the step; every press reaches exactly one step.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Intent {
    /// Direction on the ground in the world, as long as the share of full speed. From the keys W, A, S and D.
    pub go: Vec3,
    /// Where the pointer aims in the world. `None` while it is over the interface.
    pub pointer: Option<Ray3d>,
    /// The primary button went down in this step, or is held.
    pub click: bool,
    pub is_held: bool,
    /// Enter went down. What it does says [`MainAction`].
    pub main: bool,
    pub is_main_held: bool,
    /// Tab and Shift.
    pub powers: [bool; 2],
    pub dodge: bool,
    /// Take this weapon in hand: 0 or 1.
    pub weapon: Option<u8>,
    /// Drink Linfa.
    pub heal: bool,
    /// Set out for the golden marker, [`GoalAt`](crate::GoalAt).
    pub travel: bool,
}

/// What Enter does right now (plan 5.7). Written by `ts_player` at the end of [`SimSet::Intent`](crate::SimSet), shown by
/// `ts_hud`. Whoever is responsible for the action carries it out in the same step if [`Intent::main`] is set.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAction {
    /// `ts_combat`
    #[default]
    Attack,
    /// `ts_player`: catches the vine with this index.
    Grab(usize),
    /// `ts_player`
    LetGo,
    /// `ts_story`: takes the ancient seed with this number.
    TakeSeed(u8),
    /// `ts_story`: plants the three seeds at the great Ceiba.
    Rekindle,
    /// `ts_story`: talks to this person of the village.
    Talk(PersonId),
}

/// The hero is to go there by himself, however far that is. Written by `ts_hud` for a click on the compass and by `ts_ui` for one on the map,
/// read by `ts_player`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Travel(pub Vec3);

/// The way that the hero goes by himself. Written by `ts_player`.
#[derive(Resource, Clone, Debug, Default)]
pub struct Journey {
    /// `None`: he goes nowhere by himself.
    pub to: Option<Vec3>,
    /// What is left of the way.
    pub metres: f32,
    /// Its corners that are still ahead, for the map.
    pub route: Vec<Vec3>,
    /// The way is still being looked for.
    pub is_looking: bool,
}

/// The enemy that the hero aims at. Written by `ts_combat`. While the hero strikes or casts, `ts_player` turns it there.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Target(pub Option<Entity>);

/// Asks `ts_player` to rush the hero along a horizontal way. Enemies do not stop it. Written by `ts_powers`, and by `ts_combat`
/// for a step of up to 2 m towards the enemy during a blow. The deed that goes with it belongs to the writer: `ts_player` moves
/// the body, with its real speed in `Mover::velocity`, and touches neither `Act` nor the sounds.
#[derive(Message, Clone, Copy, Debug)]
pub struct Dash {
    /// Direction and length in metres.
    pub way: Vec3,
    pub seconds: f32,
}
