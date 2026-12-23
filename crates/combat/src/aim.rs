//! Whom the hero aims at.

use bevy::prelude::*;
use ts_arsenal::{faces, weapon};
use ts_collision::{Mover, Nearby};
use ts_contracts::{Act, Body, Deed, Enemy, Hero, Intent, Life, Realm, Target, pick};

/// The enemy that the player has clicked. It stays the target until it falls or gets away.
#[derive(Resource, Debug, Default)]
pub(crate) struct Chosen(Option<Entity>);

/// Steps between two looks around.
const LOOK_EVERY: u8 = 6;
/// Enemies that are checked for a free line before the nearest one is taken anyway.
const LOOKS: usize = 3;

/// Free space between the middle of the hero and the skin of an enemy.
pub(crate) fn gap(hero: &Mover, enemy: &Mover) -> f32 {
    hero.center().distance(enemy.center()) - enemy.shape.radius
}

pub(crate) fn aim(
    intent: Res<Intent>,
    realm: Option<Res<Realm>>,
    heroes: Query<(&Body, &Hero, &Act)>,
    enemies: Query<(Entity, &Body, &Life), With<Enemy>>,
    mut chosen: ResMut<Chosen>,
    mut target: ResMut<Target>,
    mut nearby: Local<Nearby>,
    mut wait: Local<u8>,
) {
    let Ok((hero, Hero { id, held }, act)) = heroes.single() else {
        chosen.0 = None;
        target.set_if_neq(Target(None));
        return;
    };
    let living = || enemies.iter().filter(|(_, _, life)| life.now > 0.0);
    if intent.click
        && let Some(ray) = intent.pointer
        && let Some((enemy, _)) = pick(ray, living().map(|(entity, body, _)| (entity, body)))
    {
        chosen.0 = Some(enemy);
        *wait = 0;
    }

    let (rules, weapon) = (ts_rules::aim(), weapon(id.weapons()[usize::from(held & 1)]));
    let sight = weapon.sight();
    let far = |enemy: Option<Entity>| {
        let enemy = enemy?;
        let (_, body, _) = living().find(|(entity, ..)| *entity == enemy)?;
        Some(gap(&hero.mover, &body.mover))
    };
    let clicked = far(chosen.0).filter(|gap| *gap <= rules.keep);
    if clicked.is_none() {
        chosen.0 = None;
    }
    // Nobody turns around in the middle of a blow.
    let is_busy = matches!(act.deed, Some(Deed::Attack(_))) && act.share() < Act::LANDS;
    let present = far(target.0);
    if present.is_some() && (is_busy || (*wait > 0 && !intent.main)) {
        *wait = wait.saturating_sub(1);
        return;
    }
    *wait = LOOK_EVERY;

    let watch = sight.max(rules.watch);
    let worth = |body: &Body| {
        let (gap, to) = (gap(&hero.mover, &body.mover), body.mover.center() - hero.mover.center());
        let is_ahead = gap <= rules.close || faces(hero.forward(), to, rules.ahead);
        // Somebody right ahead counts as nearer than somebody at the side.
        let aside = 1.0 - hero.forward().dot(ts_arsenal::flat(to));
        (is_ahead && gap <= watch).then_some(gap.max(0.0) * (1.0 + 0.5 * aside))
    };
    let mut hidden = [None; LOOKS];
    let mut nearest = None;
    for look in 0..LOOKS {
        let ahead = living().filter(|(entity, ..)| !hidden.contains(&Some(*entity)));
        let best = ahead
            .filter_map(|(entity, body, _)| {
                let stick = if target.0 == Some(entity) { rules.stick } else { 1.0 };
                Some((entity, body, worth(body)? / stick))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((entity, body, _)) = best else { break };
        let is_free = realm.as_ref().is_none_or(|realm| {
            let (from, to) = (hero.mover.head(), body.mover.center());
            realm.solids.cast(&mut nearby, from, to - from, 0.05).is_none()
        });
        if is_free {
            nearest = Some(entity);
            break;
        }
        hidden[look] = Some(entity);
    }
    let nearest = nearest.or(hidden[0]);
    // Whoever is within reach goes before a clicked enemy that is not.
    let is_in_reach = |enemy| far(enemy).is_some_and(|gap| gap <= sight);
    let keeps_clicked = clicked.is_some_and(|gap| gap <= sight) || !is_in_reach(nearest);
    let wanted = if keeps_clicked { chosen.0.or(nearest) } else { nearest };
    target.set_if_neq(Target(wanted));
}
