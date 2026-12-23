//! From the key to the power: energy, recharge and the deed that the animation shows.

use bevy::prelude::*;
use ts_arsenal::{Spell, energy_per_second, power};
use ts_contracts::{
    Act, Body, Conditions, Deed, Enemy, Energy, Game, Hero, Intent, Life, PlaySound, Realm, Recharge, Sound, Target,
    Way,
};

use super::spells::{Spells, Start};

/// What the hero is about to cast. Every hero has it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Caster {
    /// A power that waits for the end of another deed, and for how many seconds it still does.
    waiting: Option<(u8, f32)>,
    /// A power whose movement has begun. It breaks loose at [`Act::LANDS`].
    casting: Option<u8>,
}

/// Longest wait of a press for the end of another deed.
const PATIENCE: f32 = 0.5;

/// Energy comes back, powers recharge, and a hero who has learned something is as fresh as in the morning.
pub(crate) fn refill(
    time: Res<Time>,
    game: Option<Res<Game>>,
    mut heroes: Query<(&Hero, &Life, &mut Energy, &mut Recharge)>,
) {
    let step = time.delta_secs();
    for (hero, life, mut energy, mut recharge) in &mut heroes {
        if life.now <= 0.0 {
            continue;
        }
        if let Some(game) = &game {
            let full = ts_rules::full_energy(hero.id, game.0.level);
            if full != energy.full {
                energy.now = if full > energy.full { full } else { energy.now.min(full) };
                energy.full = full;
            }
        }
        energy.now = (energy.now + energy_per_second() * step).min(energy.full);
        for slot in 0..2 {
            recharge.whole[usize::from(slot)] = power(hero.power(slot)).recharge;
            let left = &mut recharge.left[usize::from(slot)];
            *left = (*left - step).max(0.0);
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
    for (hero, body, life, conditions, energy, recharge, way, mut act, mut caster) in &mut heroes {
        if life.now <= 0.0 {
            *caster = Caster::default();
            continue;
        }
        let at = Some(body.mover.center());
        if let Some(slot) = (0..2u8).find(|slot| intent.powers[usize::from(*slot)]) {
            let power = power(hero.power(slot));
            let is_free =
                !matches!(power.form, Spell::Leap { .. }) || matches!(way, None | Some(Way::Free | Way::Dash));
            let is_ready = energy.now >= power.energy && recharge.left[usize::from(slot)] <= 0.0;
            let is_casting = caster.casting.is_some() && matches!(act.deed, Some(Deed::Cast(_)));
            if is_free && is_ready && !is_casting && conditions.stunned <= 0.0 {
                caster.waiting = Some((slot, PATIENCE));
            } else {
                sounds.write(PlaySound {
                    sound: Sound::CannotCast,
                    at: None,
                });
            }
        }
        if let Some((slot, patience)) = caster.waiting {
            if gives_way(&act) && conditions.stunned <= 0.0 {
                *caster = Caster {
                    waiting: None,
                    casting: Some(slot),
                };
                act.begin(Deed::Cast(slot), power(hero.power(slot)).seconds);
                sounds.write(PlaySound { sound: Sound::Cast, at });
            } else {
                caster.waiting = (patience > 0.0).then_some((slot, patience - time.delta_secs()));
            }
        }
    }
}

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
        let Some(slot) = caster.casting else { continue };
        if act.deed != Some(Deed::Cast(slot)) {
            caster.casting = None;
            continue;
        }
        if act.share() < Act::LANDS {
            continue;
        }
        caster.casting = None;
        let id = hero.power(slot);
        let power = power(id);
        energy.now = (energy.now - power.energy).max(0.0);
        recharge.left[usize::from(slot)] = power.recharge;
        let target = target.0.and_then(|target| enemies.get(target).ok());
        let target = target.filter(|(_, life)| life.now > 0.0).map(|(body, _)| body);
        spells.begin(
            id,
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
