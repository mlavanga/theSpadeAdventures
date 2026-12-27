//! An ordinary fight: whom the view keeps in the picture (plan 5.7). The lord of a zone goes before everybody else and has rules of his own.
//!
//! The hero aims at everybody whom he could hit, also at somebody who has not noticed him and at somebody whom he only runs past. Neither may
//! pull at the view. [`Quarrel`] knows whom he fights, [`Rig`](super::rig::Rig) when the view turns after that one.

use bevy::prelude::*;
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Fight {
    pub near: f32,
    pub strikes: f32,
    pub free: f32,
    pub haste: f32,
    pub turn: f32,
    pub eases: f32,
    pub soon: f32,
    pub halts: f32,
    pub lift: f32,
    pub upper: f32,
    pub lower: f32,
}

/// The enemy whom the hero fights, as the camera sees him in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Rival {
    /// Where he stands and how fast he goes.
    pub place: Vec3,
    pub velocity: Vec3,
    /// Seconds for which he has been the one.
    pub since: f32,
    /// Seconds since the hero has struck at him: 0 while he does, and infinite if he has not.
    pub idle: f32,
}

/// Whether the hero fights the enemy that he aims at.
#[derive(Clone, Copy, Debug)]
pub struct Quarrel {
    with: Option<Entity>,
    /// Seconds for which it has lasted, and since the last blow.
    since: f32,
    idle: f32,
}

impl Default for Quarrel {
    fn default() -> Self {
        Self {
            with: None,
            since: 0.0,
            idle: f32::INFINITY,
        }
    }
}

impl Quarrel {
    /// He does if he strikes, or if that one is near and knows where he is. `target` comes with its distance, `hunted` is the distance of the nearest
    /// enemy who knows of the hero: if that one is farther away than the target, the target suspects nothing. Returns `since` and `idle` of
    /// [`Rival`].
    pub fn step(
        &mut self,
        target: Option<(Entity, f32)>,
        hunted: Option<f32>,
        strikes: bool,
        seconds: f32,
        tuning: &Fight,
    ) -> Option<(f32, f32)> {
        /// Between the two distances lies up to one step of both.
        const ROOM: f32 = 0.5;
        let with = target.map(|(enemy, _)| enemy);
        if with != self.with {
            *self = Self { with, ..default() };
        }
        let (_, far) = target?;
        self.idle = if strikes { 0.0 } else { self.idle + seconds };
        let is_hunter = far < tuning.near && hunted.is_some_and(|nearest| nearest < far + ROOM);
        if self.idle > tuning.strikes && !is_hunter {
            self.since = 0.0;
            return None;
        }
        self.since += seconds;
        Some((self.since, self.idle))
    }
}
