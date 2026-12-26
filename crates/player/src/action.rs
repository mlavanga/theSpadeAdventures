//! What Enter does right now.

use bevy::prelude::*;
use ts_collision::Nearby;
use ts_contracts::{Body, Enemy, Game, Hero, Hunted, Intent, Life, MainAction, Realm, Target, Vines};
use ts_core::SEEDS;
use ts_traversal::{from_the_air, from_the_ground, is_free, tuning};

use crate::motion::{Mode, Motion};
use crate::people::{self, People};
use crate::pointer::{self, Spot};
use crate::vines::Ropes;

/// The first line that fits wins.
pub fn choose(
    mut action: ResMut<MainAction>,
    game: Option<Res<Game>>,
    intent: Res<Intent>,
    target: Res<Target>,
    hunted: Res<Hunted>,
    realm: Res<Realm>,
    vines: Res<Vines>,
    ropes: Res<Ropes>,
    mut nearby: Local<Nearby>,
    mut heroes: Query<(&Hero, &Body, &mut Motion)>,
    enemies: Query<(Entity, &Body, Option<&Life>), (With<Enemy>, Without<Hero>)>,
    people: People,
) {
    let (Some(game), Ok((hero, body, mut motion))) = (game, heroes.single_mut()) else {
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
    // On foot the pointer may show a person, a vine, or an enemy that the weapon in his hands reaches.
    let is_on_foot = motion.mode == Mode::Foot && body.mover.ground.is_some();
    let reach = ts_arsenal::weapon(hero.weapon()).sight();
    let is_in_reach = |enemy: &Body, life: Option<&Life>| {
        let gap = body.mover.center().distance(enemy.mover.center()) - enemy.mover.shape.radius;
        gap <= reach && life.is_none_or(|life| life.now > 0.0)
    };
    let shown = intent.pointer.filter(|_| is_on_foot).map(|ray| {
        let targets = enemies.iter().filter(|(_, enemy, life)| is_in_reach(enemy, *life));
        let targets = targets.map(|(entity, enemy, _)| (entity, enemy));
        let hands = soles + Vec3::Y * tuning().swing.hands;
        pointer::look(
            ray,
            &realm.solids,
            &mut nearby,
            body.mover.center(),
            targets,
            people::places(&people),
            &vines,
            |index| {
                let way = ropes.all[index].tip - hands;
                // The lower end of a ladder may be far below.
                let is_near = if vines.0[index].is_ladder {
                    ts_traversal::flat(way).length() < tuning().climb.reach + 1.0
                } else {
                    way.length() < tuning().leap.reach + 4.0
                };
                f32::from(u8::from(is_near))
            },
        )
    });
    // Enter means the enemy or the seed right here, unless the pointer shows a vine. It also means an enemy farther away as long as
    // he is the one that was clicked and the weapon reaches him, wherever the pointer is now, or the hero is on his way to him.
    let foe = motion.foe;
    let is_meant = |target| {
        enemies.get(target).is_ok_and(|(_, enemy, life)| {
            let is_close = enemy.mover.feet.distance(soles) < near.fight;
            is_close || (foe == Some(target) && is_in_reach(enemy, life))
        })
    };
    let is_fighting = motion.pursues() || matches!(shown, Some(Spot::Enemy(_))) || target.0.is_some_and(is_meant);
    // Nobody talks while an enemy near by hunts the hero, even one that he does not see. The person whom the pointer shows goes before
    // the one who was clicked last, and that one before the nearest.
    let is_hunted = hunted.0.is_some_and(|metres| metres < ts_rules::aim().watch);
    let can_talk = is_on_foot && !is_fighting && !is_hunted;
    let is_shown = |person| shown == Some(Spot::Person(person));
    let person = people
        .iter()
        .filter(|_| can_talk)
        .map(|(person, who, place)| (person, who.id, soles.distance(place.translation)))
        .filter(|(.., distance)| *distance <= near.talk)
        .min_by(|one, other| {
            let rank = |person| (!is_shown(person), motion.person != Some(person));
            rank(one.0).cmp(&rank(other.0)).then(one.2.total_cmp(&other.2))
        });
    // Whoever points at a person or was sent to her does not mean a vine that hangs beside her.
    let is_with_her = person.is_some_and(|(person, ..)| is_shown(person) || motion.person == Some(person));
    let is_busy = is_fighting || seed.is_some() || is_at_heart || is_with_her;
    let radius = ts_rules::trial(game.0.difficulty).catch_radius;
    let vine = offer(
        body,
        &mut motion,
        shown,
        intent.click,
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
    } else if let Some((person, who, _)) = person {
        // A click on somebody far away leads there. Here it is as good as Enter.
        motion.asks = intent.click && is_shown(person);
        MainAction::Talk(who)
    } else {
        MainAction::Attack
    };
    action.set_if_neq(next);
}

/// The vine that the hero can grab from where it is. Remembers the leap that leads there.
fn offer(
    body: &Body,
    motion: &mut Motion,
    shown: Option<Spot>,
    is_click: bool,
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
    let all = || ropes.all.iter().enumerate();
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
            // Whoever has just come up does not want to get down again at once, also if the pointer still rests on the ladder that he
            // clicked. A new click on it is a new wish, unless it is only one tap too many.
            let is_new = |index: usize| {
                let is_wish = is_click && !motion.has_just_left(index, tuning.catch.again);
                !motion.has_just_climbed(index) || (is_wish && shown == Some(Spot::Vine(index)))
            };
            // Straight ahead, or where the pointer shows a vine.
            let ahead = motion.ahead(body);
            let (only, ahead) = match shown {
                Some(Spot::Vine(vine)) if is_new(vine) => (
                    Some(vine),
                    ts_traversal::flat(ropes.all[vine].tip - soles).normalize_or(ahead),
                ),
                _ if is_busy => return None,
                _ => (None, ahead),
            };
            let is_meant = |index: usize| only.is_none_or(|only| only == index);
            let ladders = vines.0.iter().enumerate().filter(|(_, vine)| vine.is_ladder);
            let ladder = { ladders }.find(|(index, vine)| {
                let way = ts_traversal::flat(vine.tip - soles);
                // At its upper end one has to stand right beside it.
                let is_above = soles.y > vine.tip.y + 2.0;
                let reach = tuning.climb.reach * if is_above { 0.5 } else { 1.0 };
                let is_beside = soles.y > vine.tip.y - 3.0 && soles.y < vine.anchor.y;
                let is_ahead = way.length() < 0.5 || way.normalize().dot(ahead) > tuning.leap.ahead;
                let is_here = is_beside && is_ahead && way.length() <= reach;
                is_here && is_meant(*index) && is_new(*index)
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
