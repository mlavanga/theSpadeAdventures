//! Whom the hero aims at: somebody whom he can hit and whom the player sees, or whom the player has clicked.

use bevy::prelude::*;
use ts_arsenal::{faces, flat, weapon};
use ts_collision::{Mover, Nearby, Solids};
use ts_contracts::{Act, Body, Deed, Enemy, Hero, Intent, Life, MainCamera, Realm, Target, pick};

/// The enemy that the player has clicked. It stays the target until it falls or gets away, even behind a trunk. Only if the player has not
/// seen it for a while, clicks on something else and has somebody else in view, that one takes over.
#[derive(Resource, Debug, Default)]
pub(crate) struct Chosen(Option<Entity>);

impl Chosen {
    pub fn is(&self, enemy: Entity) -> bool {
        self.0 == Some(enemy)
    }
}

/// Steps between two looks around.
const LOOK_EVERY: u8 = 6;
/// Whoever gets ahead faster than this runs. In metres per second.
const RUNS: f32 = 1.0;

/// What a trunk leaves of an enemy, the best first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum View {
    /// The hero can hit it and the player sees it.
    Open,
    /// It is right beside the hero, but something stands before the camera.
    Beside,
    /// The player sees it, but the hero cannot hit it.
    Blocked,
    Hidden,
}

/// Free space between the middle of the hero and the skin of an enemy.
pub(crate) fn gap(hero: &Mover, enemy: &Mover) -> f32 {
    hero.center().distance(enemy.center()) - enemy.shape.radius
}

/// Whether a platform hides what lies at the end of a way. Shots and bodies pass it from below, but nobody sees through it.
fn is_below_a_platform(solids: &Solids, from: Vec3, way: Vec3) -> bool {
    way.y > 0.0
        && solids.floors().iter().any(|floor| {
            let share = (floor.center.y - from.y) / way.y;
            let aside = from + way * share - floor.center;
            (0.0..1.0).contains(&share) && aside.with_y(0.0).length() <= floor.radius
        })
}

/// The enemy that the pointer shows. `ts_player` has the same rule: a click on a trunk, a ridge or a platform means that place, and the
/// hero runs there, whoever stands unseen behind it.
fn shown_by<'a>(
    ray: Ray3d,
    solids: Option<&Solids>,
    nearby: &mut Nearby,
    enemies: impl Iterator<Item = (Entity, &'a Body)>,
) -> Option<Entity> {
    /// The pointer as a ball: a ray without any width slips through the ground.
    const WIDTH: f32 = 0.03;
    let (enemy, far) = pick(ray, enemies)?;
    let Some(solids) = solids else { return Some(enemy) };
    let way = ray.direction * (far - ts_rules::aim().behind).max(0.0);
    let mut meets = |width| solids.cast(nearby, ray.origin, way, width);
    // Close beside the bark of a trunk one sees what lies behind it.
    let is_hidden = meets(WIDTH).is_some_and(|hit| hit.capsule.is_none() || meets(0.0).is_some());
    (!is_hidden && !is_below_a_platform(solids, ray.origin, way)).then_some(enemy)
}

pub(crate) fn aim(
    time: Res<Time>,
    intent: Res<Intent>,
    realm: Option<Res<Realm>>,
    heroes: Query<(&Body, &Hero, &Act)>,
    enemies: Query<(Entity, &Body, &Life), With<Enemy>>,
    cameras: Query<&Transform, With<MainCamera>>,
    mut chosen: ResMut<Chosen>,
    mut target: ResMut<Target>,
    mut nearby: Local<Nearby>,
    mut wait: Local<u8>,
    // Seconds since the target went behind something, or since the player has not seen the one that he clicked
    mut hidden: Local<f32>,
    mut runs: Local<bool>,
) {
    let Ok((hero, Hero { id, held }, act)) = heroes.single() else {
        chosen.0 = None;
        target.set_if_neq(Target(None));
        return;
    };
    let living = || enemies.iter().filter(|(_, _, life)| life.now > 0.0);
    let solids = realm.as_ref().map(|realm| &realm.solids);
    let (rules, weapon) = (ts_rules::aim(), weapon(id.weapons()[usize::from(held & 1)]));
    let sight = weapon.sight();
    let mut turns_away = false;
    if intent.click
        && let Some(ray) = intent.pointer
    {
        let enemies = living().map(|(entity, body, _)| (entity, body));
        let shown = shown_by(ray, solids, &mut nearby, enemies);
        chosen.0 = shown.or(chosen.0);
        turns_away = shown.is_none();
        *wait = 0;
    }

    let body_of = |enemy: Option<Entity>| {
        let enemy = enemy?;
        living().find_map(|(entity, body, _)| (entity == enemy).then_some(body))
    };
    let far = |enemy| Some(gap(&hero.mover, &body_of(enemy)?.mover));
    let clicked = far(chosen.0).filter(|gap| *gap <= rules.keep);
    if clicked.is_none() {
        chosen.0 = None;
    }

    let camera = cameras.single().ok().map(|camera| camera.translation);
    let mut view = |body: &Body| {
        let (middle, is_beside) = (body.mover.center(), gap(&hero.mover, &body.mover) <= rules.close);
        let mut is_free = |from: Vec3, to: Vec3| {
            solids.is_none_or(|solids| solids.cast(&mut nearby, from, to - from, 0.05).is_none())
        };
        // Blows go over a low stone.
        let (eyes, top) = (hero.mover.head(), body.mover.feet + Vec3::Y * body.mover.shape.height);
        let can_hit = is_free(eyes, middle) || (is_beside && is_free(eyes, top));
        let is_seen = camera.is_none_or(|camera| {
            is_free(camera, middle) && solids.is_none_or(|solids| !is_below_a_platform(solids, camera, middle - camera))
        });
        match (can_hit, is_seen) {
            (true, true) => View::Open,
            (true, false) if is_beside => View::Beside,
            (false, true) => View::Blocked,
            _ => View::Hidden,
        }
    };
    let present = body_of(target.0);
    let is_hidden = present.is_some_and(|body| match view(body) {
        View::Open | View::Beside => false,
        View::Blocked => target.0 != chosen.0,
        View::Hidden => true,
    });
    *hidden = if is_hidden { *hidden + time.delta_secs() } else { 0.0 };
    let is_lost = *hidden > rules.lost;

    // Whoever runs away from an enemy does not aim at it until he strikes: Enter may mean the vine that he runs to. He needs no key to run
    // to a place that was clicked. In the air and in a roll it stays as it was.
    if hero.mover.ground.is_some() && act.deed != Some(Deed::Dodge) {
        *runs = hero.mover.velocity.dot(hero.forward()) > RUNS;
    }
    let is_striking = matches!(act.deed, Some(Deed::Windup | Deed::Attack(_) | Deed::Cast(_)));
    let looks_back = is_striking || (intent.go == Vec3::ZERO && !*runs);
    // The turn of an enemy: first whoever is in plain view, then whoever is ahead, then whoever is nearer. `None` if it is too far away.
    let mut look = |body: &Body| {
        let (gap, to) = (gap(&hero.mover, &body.mover), body.mover.center() - hero.mover.center());
        let is_ahead = gap <= rules.close || faces(hero.forward(), to, rules.ahead);
        let is_watched = gap <= rules.watch && (is_ahead || looks_back);
        if !is_watched && !(is_ahead && gap <= sight) {
            return None;
        }
        // Somebody right ahead counts as nearer than somebody at the side.
        let aside = 1.0 - hero.forward().dot(flat(to));
        Some((view(body), !is_ahead, gap.max(0.0) * (1.0 + 0.5 * aside)))
    };
    // Nobody turns around in the middle of a blow.
    let is_busy = matches!(act.deed, Some(Deed::Attack(_))) && act.share() < Act::LANDS;
    let is_time = *wait == 0 || intent.main || (is_lost && target.0 != chosen.0);
    // Somebody who runs behind a thin trunk is there again at once. The aim would jump to another one and back.
    let passes = is_hidden && *hidden < rules.passing && !intent.main && !intent.click;
    if present.is_some() && (is_busy || passes || !is_time) {
        *wait = wait.saturating_sub(1);
        return;
    }
    *wait = LOOK_EVERY;

    // The best whom both see, and the best of the others who count
    let [mut open, mut veiled] = [None; 2];
    for (entity, body, _) in living() {
        let Some(mut turn) = look(body) else { continue };
        let is_present = target.0 == Some(entity);
        if is_present {
            turn.2 /= rules.stick;
        }
        let best = match turn.0 {
            View::Open => &mut open,
            View::Beside => &mut veiled,
            // It may come out again at once.
            View::Blocked | View::Hidden if is_present && !is_lost => &mut veiled,
            View::Blocked | View::Hidden => continue,
        };
        if best.is_none_or(|(_, other)| turn < other) {
            *best = Some((entity, turn));
        }
    }
    let [open, veiled] = [open, veiled].map(|best| best.map(|(entity, _)| entity));
    // Whoever is within reach goes before somebody in plain view, or clicked, who is not.
    let is_in_reach = |enemy| far(enemy).is_some_and(|gap| gap <= sight);
    let nearest = if is_in_reach(veiled) && !is_in_reach(open) {
        veiled
    } else {
        open.or(veiled)
    };
    if turns_away && is_lost && target.0 == chosen.0 && open.is_some() {
        chosen.0 = None;
    }
    let keeps_clicked = clicked.is_some_and(|gap| gap <= sight) || !is_in_reach(nearest);
    let wanted = if keeps_clicked { chosen.0.or(nearest) } else { nearest };
    target.set_if_neq(Target(wanted));
}
