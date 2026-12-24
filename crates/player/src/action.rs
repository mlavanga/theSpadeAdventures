//! What Enter does right now.

use bevy::prelude::*;
use ts_collision::Nearby;
use ts_contracts::{Body, Enemy, Game, Hero, Intent, MainAction, Realm, Target, Vines};
use ts_core::SEEDS;
use ts_traversal::{from_the_air, from_the_ground, is_free, tuning};

use crate::motion::{Mode, Motion};
use crate::pointer::{self, Spot};
use crate::vines::Ropes;

/// The first line that fits wins.
pub fn choose(
    mut action: ResMut<MainAction>,
    game: Option<Res<Game>>,
    intent: Res<Intent>,
    target: Res<Target>,
    realm: Res<Realm>,
    vines: Res<Vines>,
    ropes: Res<Ropes>,
    mut nearby: Local<Nearby>,
    mut heroes: Query<(&Body, &mut Motion), With<Hero>>,
    enemies: Query<&Body, (With<Enemy>, Without<Hero>)>,
) {
    let (Some(game), Ok((body, mut motion))) = (game, heroes.single_mut()) else {
        action.set_if_neq(MainAction::Attack);
        return;
    };
    let near = &tuning().near;
    let soles = body.mover.feet;
    let seed = (0..SEEDS).find(|seed| {
        let place = realm.places.seeds[usize::from(*seed)];
        !game.0.has_seed(*seed) && soles.distance(place) <= near.seed
    });
    let is_ready = game.0.seed_count() >= SEEDS && !game.0.is_won;
    let is_at_heart = is_ready && soles.distance(realm.places.heart) <= near.heart;
    // Enter means the enemy or the seed right here, unless the pointer shows a vine.
    let is_fighting = target.0.is_some_and(|target| {
        const FIGHT: f32 = 6.0;
        enemies
            .get(target)
            .is_ok_and(|enemy| enemy.mover.feet.distance(soles) < FIGHT)
    });
    let is_busy = is_fighting || seed.is_some() || is_at_heart;
    let radius = ts_rules::trial(game.0.difficulty).catch_radius;
    let vine = offer(
        body,
        &mut motion,
        &intent,
        is_busy,
        radius,
        &realm,
        &vines,
        &ropes,
        &mut nearby,
    );
    let next = if motion.holds_vine() {
        MainAction::LetGo
    } else if let Some(vine) = vine {
        MainAction::Grab(vine)
    } else if let Some(seed) = seed {
        MainAction::TakeSeed(seed)
    } else if is_at_heart {
        MainAction::Rekindle
    } else {
        MainAction::Attack
    };
    action.set_if_neq(next);
}

/// The vine that the hero can grab from where it is. Remembers the leap that leads there.
fn offer(
    body: &Body,
    motion: &mut Motion,
    intent: &Intent,
    is_busy: bool,
    radius: f32,
    realm: &Realm,
    vines: &Vines,
    ropes: &Ropes,
    nearby: &mut Nearby,
) -> Option<usize> {
    let tuning = tuning();
    motion.leap = None;
    let soles = body.mover.feet;
    let hands = soles + Vec3::Y * tuning.swing.hands;
    let swinging = |index: usize| !vines.0[index].is_ladder && !motion.has_just_left(index, tuning.catch.again);
    let all = || ropes.0.iter().enumerate();
    match motion.mode {
        Mode::Swing { .. } | Mode::Climb { .. } | Mode::Rush { .. } => None,
        Mode::Flight { vine: Some(vine), .. } => Some(vine),
        _ if body.mover.ground.is_none() => from_the_air(
            all().filter(|(index, _)| swinging(*index)),
            hands,
            body.mover.velocity,
            radius,
            tuning,
        ),
        _ => {
            let shown = intent.pointer.and_then(|ray| {
                match pointer::look(ray, &realm.solids, nearby, [], vines, |index| {
                    let is_near = ropes.0[index].tip.distance(hands) < tuning.leap.reach + 4.0;
                    f32::from(u8::from(is_near))
                }) {
                    Spot::Vine(vine) => Some(vine),
                    _ => None,
                }
            });
            // Straight ahead is where the hero looks, or where the pointer shows a vine.
            let (only, ahead) = match shown {
                Some(vine) => (
                    Some(vine),
                    ts_traversal::flat(ropes.0[vine].tip - soles).normalize_or(body.forward()),
                ),
                None if is_busy => return None,
                None => (None, body.forward()),
            };
            let is_meant = |index: usize| only.is_none_or(|only| only == index);
            let ladder = vines.0.iter().enumerate().find(|(index, vine)| {
                let way = ts_traversal::flat(vine.tip - soles);
                // At its upper end one has to stand right beside it.
                let is_above = soles.y > vine.tip.y + 2.0;
                let reach = tuning.climb.reach * if is_above { 0.5 } else { 1.0 };
                let is_beside = soles.y > vine.tip.y - 3.0 && soles.y < vine.anchor.y;
                let is_ahead = way.length() < 0.5 || way.normalize().dot(ahead) > tuning.leap.ahead;
                vine.is_ladder && is_meant(*index) && is_beside && is_ahead && way.length() <= reach
            });
            if let Some((ladder, _)) = ladder {
                return Some(ladder);
            }
            let ropes = all().filter(|(index, _)| swinging(*index) && is_meant(*index));
            let (vine, flight) = from_the_ground(ropes, hands, ahead, tuning)?;
            if !is_free(&realm.solids, nearby, soles, flight, tuning.gravity) {
                return None;
            }
            motion.leap = Some(flight);
            Some(vine)
        }
    }
}
