//! From the key to the power: energy, recharge and the deed that the animation shows.

use bevy::prelude::*;
use ts_arsenal::{Power, Spell, energy_per_second, power_at};
use ts_contracts::{
    Act, Body, Conditions, Deed, Enemy, Energy, Game, Hero, Intent, Life, PlaySound, Realm, Recharge, Sound, Target,
    Way,
};

use super::spells::{Spells, Start};

/// What the hero is about to cast. Every hero has it. Whatever the player presses leads to the power or to [`Sound::CannotCast`].
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Caster {
    /// Seconds for which each power has been waiting for the end of another deed since its key was pressed.
    waiting: [Option<f32>; 2],
    /// A power whose movement has begun, and what it does at the rank that it had then. It breaks loose at [`Act::LANDS`].
    casting: Option<(u8, &'static Power)>,
    /// Recharged, and there is energy for it.
    is_ready: [bool; 2],
}

impl Default for Caster {
    fn default() -> Self {
        Self {
            waiting: [None; 2],
            casting: None,
            // Whoever begins with everything he needs is not told so.
            is_ready: [true; 2],
        }
    }
}

/// Longest wait of a press for the end of another deed. No deed of a hero takes longer, so a press is only lost if several follow each other.
const PATIENCE: f32 = 1.0;

/// The level decides the rank of the powers.
fn level_of(game: Option<&Game>) -> u32 {
    game.map_or(1, |game| game.0.level)
}

/// Energy comes back, powers recharge, and a hero who has learned something is as fresh as in the morning.
pub(crate) fn refill(
    time: Res<Time>,
    game: Option<Res<Game>>,
    mut heroes: Query<(&Hero, &Life, &mut Energy, &mut Recharge, &mut Caster)>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let step = time.delta_secs();
    let level = level_of(game.as_deref());
    for (hero, life, mut energy, mut recharge, mut caster) in &mut heroes {
        if life.now <= 0.0 {
            continue;
        }
        if let Some(game) = &game {
            let full = ts_rules::energy_of(&game.0);
            if full != energy.full {
                energy.now = if full > energy.full { full } else { energy.now.min(full) };
                energy.full = full;
            }
        }
        energy.now = (energy.now + energy_per_second() * step).min(energy.full);
        let pace = game.as_ref().map_or(1.0, |game| ts_rules::boon(&game.0).recharge);
        let mut is_told = false;
        for slot in 0..2 {
            let power = power_at(hero.power(slot), level);
            let slot = usize::from(slot);
            recharge.whole[slot] = pace * power.recharge;
            // Nobody waits longer than for a cast of the rank that has just been reached.
            recharge.left[slot] = (recharge.left[slot] - step).clamp(0.0, recharge.whole[slot]);
            let is_ready = recharge.left[slot] <= 0.0 && energy.now >= power.energy;
            is_told |= is_ready && !caster.is_ready[slot];
            caster.is_ready[slot] = is_ready;
        }
        if is_told {
            sounds.write(PlaySound {
                sound: Sound::PowerReady,
                at: None,
            });
        }
    }
}

/// Whether a deed may be cut short for a power: a blow that has landed already, or one that is only being prepared.
fn gives_way(act: &Act) -> bool {
    match act.deed {
        None | Some(Deed::Windup) => true,
        Some(Deed::Attack(_)) => act.share() >= Act::LANDS,
        _ => false,
    }
}

pub(crate) fn cast(
    time: Res<Time>,
    game: Option<Res<Game>>,
    intent: Res<Intent>,
    mut heroes: Query<(
        &Hero,
        &Body,
        &Life,
        &Conditions,
        &Energy,
        &Recharge,
        Option<&Way>,
        &mut Act,
        &mut Caster,
    )>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let level = level_of(game.as_deref());
    for (hero, body, life, conditions, energy, recharge, way, mut act, mut caster) in &mut heroes {
        if life.now <= 0.0 {
            *caster = Caster::default();
            continue;
        }
        let power = |slot: usize| power_at(hero.power(slot as u8), level);
        let is_ready = |slot: usize| {
            let power = power(slot);
            let is_free =
                !matches!(power.form, Spell::Leap { .. }) || matches!(way, None | Some(Way::Free | Way::Dash));
            is_free && energy.now >= power.energy && recharge.left[slot] <= 0.0
        };
        let is_awake = conditions.stunned <= 0.0;
        for slot in 0..2 {
            // Whoever presses twice in a hurry means the power that is on its way already.
            if intent.powers[slot] && caster.casting.is_none_or(|(other, _)| usize::from(other) != slot) {
                if is_awake && is_ready(slot) {
                    caster.waiting[slot] = Some(0.0);
                } else {
                    sounds.write(CANNOT);
                }
            }
        }
        if is_awake && gives_way(&act) {
            // The one that has been waiting longer
            let slot = usize::from(caster.waiting[1] > caster.waiting[0]);
            if caster.waiting[slot].take().is_none() {
                continue;
            }
            // The first of two may have taken the energy for the second one.
            if is_ready(slot) {
                caster.casting = Some((slot as u8, power(slot)));
                act.begin(Deed::Cast(slot as u8), power(slot).seconds);
                sounds.write(PlaySound {
                    sound: Sound::Cast,
                    at: Some(body.mover.center()),
                });
            } else {
                sounds.write(CANNOT);
            }
        }
        for waiting in &mut caster.waiting {
            *waiting = waiting.map(|seconds| seconds + time.delta_secs());
            if waiting.is_some_and(|seconds| seconds > PATIENCE) {
                *waiting = None;
                sounds.write(CANNOT);
            }
        }
    }
}

const CANNOT: PlaySound = PlaySound {
    sound: Sound::CannotCast,
    at: None,
};

/// The power breaks loose and is paid for. Whoever is interrupted before that has lost nothing.
pub(crate) fn release(
    intent: Res<Intent>,
    target: Res<Target>,
    realm: Option<Res<Realm>>,
    mut heroes: Query<
        (
            Entity,
            &Hero,
            &Body,
            &Act,
            &mut Conditions,
            &mut Energy,
            &mut Recharge,
            &mut Caster,
        ),
        Without<Enemy>,
    >,
    enemies: Query<(&Body, &Life), With<Enemy>>,
    mut spells: ResMut<Spells>,
    mut start: Start,
) {
    for (me, hero, body, act, mut conditions, mut energy, mut recharge, mut caster) in &mut heroes {
        let Some((slot, power)) = caster.casting else { continue };
        if act.deed != Some(Deed::Cast(slot)) {
            caster.casting = None;
            start.sounds.write(CANNOT);
            continue;
        }
        if act.share() < Act::LANDS {
            continue;
        }
        caster.casting = None;
        energy.now = (energy.now - power.energy).max(0.0);
        recharge.left[usize::from(slot)] = recharge.whole[usize::from(slot)];
        let target = target.0.and_then(|target| enemies.get(target).ok());
        let target = target.filter(|(_, life)| life.now > 0.0).map(|(body, _)| body);
        spells.begin(
            hero.power(slot),
            power,
            me,
            body,
            target,
            intent.go,
            realm.as_deref(),
            &mut conditions,
            &mut start,
        );
    }
}
