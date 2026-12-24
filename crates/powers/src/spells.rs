//! What the powers do once they have broken loose.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_arsenal::{Echo, Matter, Power, Push, Spell, flat, steer};
use ts_collision::Nearby;
use ts_contracts::{Body, Burst, Conditions, Dash, Effect, Enemy, Harm, Hero, Life, PlaySound, Realm, Sound, Strike};
use ts_core::{Family, PowerId};

/// Every power that is still going on.
#[derive(Resource, Debug)]
pub(crate) struct Spells {
    running: Vec<Running>,
    /// Whom a running power has already struck, by the number of the power, and whether something is still to happen to them.
    struck: Vec<(u32, Entity, bool)>,
    pictures: Vec<Picture>,
    next: u32,
}

impl Default for Spells {
    fn default() -> Self {
        Self {
            running: Vec::with_capacity(8),
            struck: Vec::with_capacity(64),
            pictures: Vec::with_capacity(8),
            next: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Running {
    number: u32,
    /// At the rank with which it was cast, even if the hero reaches a higher one meanwhile.
    power: &'static Power,
    by: Entity,
    at: Vec3,
    /// Direction on the level.
    way: Vec3,
    seconds: f32,
    /// How often something has happened that happens again and again.
    count: u32,
    helpers: [Helper; HELPERS],
}

/// Most groups of helpers that a swarm can have.
const HELPERS: usize = 4;

/// One group of a swarm.
#[derive(Clone, Copy, Debug, Default)]
struct Helper {
    at: Vec3,
    velocity: Vec3,
    prey: Option<Entity>,
    /// Seconds until it stings again.
    rest: f32,
}

/// The picture of a power, as long as it comes again.
#[derive(Clone, Copy, Debug)]
struct Picture {
    burst: Burst,
    /// The hero, and whether the picture goes along with it.
    by: Entity,
    is_worn: bool,
    /// From each one to the next.
    aside: Vec3,
    /// How often it still comes, and the seconds until then.
    echo: Echo,
    left: f32,
}

/// What a power sets off.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Start<'w, 's> {
    bursts: MessageWriter<'w, Burst>,
    pub sounds: MessageWriter<'w, PlaySound>,
    dashes: MessageWriter<'w, Dash>,
    nearby: Local<'s, Nearby>,
}

fn harm_of(matter: Matter) -> Harm {
    match matter {
        Matter::Blade => Harm::Blade,
        Matter::Blunt => Harm::Blunt,
        Matter::Arrow => Harm::Arrow,
        Matter::Water => Harm::Water,
        Matter::Spark => Harm::Spark,
        Matter::Thorn => Harm::Thorn,
    }
}

/// The ground or the platform below a place.
fn below(realm: Option<&Realm>, nearby: &mut Nearby, at: Vec3) -> Vec3 {
    let Some(realm) = realm else { return at };
    let from = at + Vec3::Y * 1.5;
    let down = Vec3::NEG_Y * 40.0;
    match realm.solids.cast(nearby, from, down, 0.05) {
        Some(hit) => from + down * hit.time - Vec3::Y * 0.05,
        None => at.with_y(realm.solids.ground(at.x, at.z)),
    }
}

impl Spells {
    pub fn begin(
        &mut self,
        id: PowerId,
        power: &'static Power,
        by: Entity,
        hero: &Body,
        target: Option<&Body>,
        go: Vec3,
        realm: Option<&Realm>,
        conditions: &mut Conditions,
        start: &mut Start,
    ) {
        let feet = hero.mover.feet;
        let to_target = target
            .map(|target| flat(target.mover.feet - feet))
            .filter(|to| *to != Vec3::ZERO);
        let ahead = to_target.unwrap_or(hero.forward());
        let mut at = feet;
        let mut way = ahead;
        let mut aside = Vec3::ZERO;
        let effect = match power.form {
            Spell::Rain {
                radius,
                sight,
                ahead: distance,
                ..
            } => {
                let near = target.filter(|target| target.mover.feet.distance(feet) <= sight);
                let place = near.map_or(feet + ahead * distance, |target| target.mover.feet);
                at = below(realm, &mut start.nearby, place);
                Some((Effect::Thorns, at, Vec3::Y * radius))
            }
            Spell::Leap { length, seconds } => {
                way = flat(go);
                if way == Vec3::ZERO {
                    way = hero.forward();
                }
                start.dashes.write(Dash {
                    way: way * length,
                    seconds,
                });
                conditions.untouchable = conditions.untouchable.max(seconds);
                conditions.is_eager = true;
                Some((Effect::Leap, hero.mover.center(), way * length))
            }
            Spell::Wave { radius, .. } => {
                at = below(realm, &mut start.nearby, feet);
                Some((Effect::Shockwave, at, ahead * radius))
            }
            Spell::Armour { seconds, .. } => {
                conditions.guarded = conditions.guarded.max(seconds);
                Some((Effect::Bark, feet, Vec3::Y * hero.mover.shape.height))
            }
            Spell::Tide { share, seconds } => {
                heal(conditions, share, seconds);
                (conditions.stunned, conditions.slowed, conditions.exposed) = (0.0, 0.0, 0.0);
                Some((Effect::Healing, feet, Vec3::Y * hero.mover.shape.height))
            }
            Spell::Surge { length, width, .. } => {
                at = below(realm, &mut start.nearby, feet);
                // Several serpents side by side are as broad as what they strike.
                aside = ahead.cross(Vec3::Y) * 0.7 * width;
                Some((Effect::Serpent, at, ahead * length))
            }
            Spell::Pulse { radius, .. } => {
                at = hero.mover.center();
                Some((Effect::Pulse, at, ahead * radius))
            }
            Spell::Swarm { .. } => None,
        };
        if let Some((effect, at, toward)) = effect {
            let mut burst = Burst { effect, at, toward };
            if let Some(echo) = power.echo {
                burst.at -= 0.5 * f32::from(echo.times) * aside;
                self.pictures.push(Picture {
                    burst,
                    by,
                    is_worn: matches!(power.form, Spell::Armour { .. } | Spell::Tide { .. }),
                    aside,
                    echo,
                    left: echo.after,
                });
            }
            start.bursts.write(burst);
        }
        start.sounds.write(PlaySound {
            sound: Sound::Power(id),
            at: Some(at),
        });

        let helpers = std::array::from_fn(|i| {
            let angle = TAU * i as f32 / HELPERS as f32;
            let away = Vec3::new(libm::cosf(angle), 0.6, libm::sinf(angle));
            Helper {
                at: hero.mover.center() + away * 0.6,
                velocity: away * 5.0,
                prey: None,
                rest: 0.0,
            }
        });
        self.running.push(Running {
            number: self.next,
            power,
            by,
            at,
            way,
            seconds: 0.0,
            count: 0,
            helpers,
        });
        self.next = self.next.wrapping_add(1);
    }
}

pub(crate) fn go_on(
    time: Res<Time>,
    heroes: Query<&Body, (With<Hero>, Without<Enemy>)>,
    mut enemies: Query<(Entity, &Enemy, &Body, &Life, &mut Conditions), Without<Hero>>,
    mut spells: ResMut<Spells>,
    mut strikes: MessageWriter<Strike>,
    mut bursts: MessageWriter<Burst>,
) {
    let Spells { running, struck, .. } = &mut *spells;
    running.retain_mut(|spell| {
        // The hero is gone: a new game has begun, or it stands at the last altar again.
        let hero = heroes.get(spell.by).ok();
        let goes_on = hero.is_some_and(|hero| {
            spell.seconds += time.delta_secs();
            let mut blow = Blow {
                power: spell.power,
                by: spell.by,
                strikes: &mut strikes,
            };
            spell.go_on(&mut blow, time.delta_secs(), hero, &mut enemies, struck, &mut bursts)
        });
        if !goes_on {
            struck.retain(|(number, ..)| *number != spell.number);
        }
        goes_on
    });
}

/// The pictures of the higher ranks come again.
pub(crate) fn echo(
    time: Res<Time>,
    heroes: Query<&Body, With<Hero>>,
    mut spells: ResMut<Spells>,
    mut bursts: MessageWriter<Burst>,
) {
    spells.pictures.retain_mut(|picture| {
        let Ok(hero) = heroes.get(picture.by) else { return false };
        picture.left -= time.delta_secs();
        if picture.echo.times > 0 && picture.left <= 0.0 {
            if picture.is_worn {
                picture.burst.at = hero.mover.feet;
            }
            picture.burst.at += picture.aside;
            bursts.write(picture.burst);
            picture.left += picture.echo.after;
            picture.echo.times -= 1;
        }
        picture.echo.times > 0
    });
}

/// Writes the strikes of one power.
struct Blow<'a, 'w> {
    power: &'static Power,
    by: Entity,
    strikes: &'a mut MessageWriter<'w, Strike>,
}

impl Blow<'_, '_> {
    fn strike(&mut self, to: Entity, at: Vec3, damage: f32, push: Vec3, stun: f32) {
        let harm = harm_of(self.power.matter);
        self.strikes.write(Strike {
            to,
            by: Some(self.by),
            damage,
            harm,
            at,
            push,
            stun,
        });
    }
}

/// Whether the front of a wave has reached somebody whom it has not struck yet.
fn is_first(struck: &mut Vec<(u32, Entity, bool)>, number: u32, enemy: Entity, is_marked: bool) -> bool {
    let is_known = struck.iter().any(|(by, who, _)| *by == number && *who == enemy);
    if !is_known {
        struck.push((number, enemy, is_marked));
    }
    !is_known
}

impl Running {
    /// One step. Says whether the power is still going on.
    fn go_on(
        &mut self,
        blow: &mut Blow,
        step: f32,
        hero: &Body,
        enemies: &mut Query<(Entity, &Enemy, &Body, &Life, &mut Conditions), Without<Hero>>,
        struck: &mut Vec<(u32, Entity, bool)>,
        bursts: &mut MessageWriter<Burst>,
    ) -> bool {
        let level = |body: &Body, from: Vec3| (body.mover.feet - from).with_y(0.0).length() - body.mover.shape.radius;
        match blow.power.form {
            Spell::Rain {
                radius,
                delay,
                seconds,
                waves,
                damage,
                slowed,
                ..
            } => {
                let every = seconds / waves.saturating_sub(1).max(1) as f32;
                if self.seconds < delay + self.count as f32 * every {
                    return true;
                }
                self.count += 1;
                for (enemy, _, body, _, mut conditions) in enemies.iter_mut().filter(is_alive) {
                    let aside = (body.mover.feet.y - self.at.y).abs();
                    if level(body, self.at) <= radius && aside <= radius {
                        conditions.slowed = conditions.slowed.max(slowed);
                        let at = body.mover.center() + Vec3::Y * 0.35 * body.mover.shape.height;
                        blow.strike(enemy, at, damage, Vec3::ZERO, 0.0);
                    }
                }
                self.count < waves
            }
            Spell::Leap { .. } => false,
            Spell::Wave {
                radius,
                height,
                speed,
                damage,
                push: Push(away, up),
                stun,
            } => {
                let front = self.seconds * speed;
                for (enemy, _, body, ..) in enemies.iter_mut().filter(is_alive) {
                    let above = body.mover.feet.y - self.at.y;
                    if level(body, self.at) <= front.min(radius)
                        && (-height..=height).contains(&above)
                        && is_first(struck, self.number, enemy, false)
                    {
                        let push = flat(body.mover.feet - self.at) * away + Vec3::Y * up;
                        blow.strike(enemy, body.mover.center(), damage, push, stun);
                    }
                }
                front < radius
            }
            Spell::Armour {
                seconds,
                radius,
                every,
                pull,
            } => {
                if self.seconds >= self.count as f32 * every {
                    self.count += 1;
                    for (enemy, _, body, _, mut conditions) in enemies.iter_mut().filter(is_alive) {
                        let gap = level(body, hero.mover.feet);
                        if gap <= radius && (body.mover.feet.y - hero.mover.feet.y).abs() <= radius {
                            conditions.distracted = 0.0;
                            let speed = (gap - 1.2).clamp(0.0, 1.0) * pull;
                            if speed > 0.0 && !ts_rules::is_heavy(body.mover.shape.height) {
                                let push = flat(hero.mover.feet - body.mover.feet) * speed + Vec3::Y * 1.5;
                                blow.strike(enemy, body.mover.center(), 0.0, push, 0.0);
                            }
                        }
                    }
                }
                self.seconds < seconds
            }
            Spell::Tide { .. } => false,
            Spell::Surge {
                length,
                width,
                speed,
                damage,
                push: Push(away, up),
            } => {
                let front = (self.seconds * speed).min(length);
                for (enemy, _, body, ..) in enemies.iter_mut().filter(is_alive) {
                    let to = body.mover.feet - self.at;
                    let along = to.dot(self.way);
                    let aside = (to - self.way * along).with_y(0.0);
                    let reach = body.mover.shape.radius;
                    if (-0.5..=front + reach).contains(&along)
                        && aside.length() - reach <= width
                        && to.y.abs() <= 4.0
                        && is_first(struck, self.number, enemy, false)
                    {
                        let out = flat(self.way + flat(aside) * 0.8);
                        blow.strike(enemy, body.mover.center(), damage, out * away + Vec3::Y * up, 0.0);
                    }
                }
                front < length
            }
            Spell::Pulse {
                radius,
                speed,
                damage,
                stun,
                robot_stun,
                robot_exposed,
            } => {
                // The pulse itself does not count double yet.
                for (_, enemy, is_marked) in struck.iter_mut().filter(|(number, ..)| *number == self.number) {
                    if std::mem::take(is_marked)
                        && let Ok((.., mut conditions)) = enemies.get_mut(*enemy)
                    {
                        conditions.exposed = conditions.exposed.max(robot_exposed);
                    }
                }
                let front = self.seconds * speed;
                for (enemy, Enemy { kind }, body, ..) in enemies.iter_mut().filter(is_alive) {
                    let gap = body.mover.center().distance(self.at) - body.mover.shape.radius;
                    let is_robot = kind.family() == Family::Robot;
                    if gap <= front.min(radius) && is_first(struck, self.number, enemy, is_robot) {
                        let stun = if is_robot { robot_stun } else { stun };
                        blow.strike(enemy, body.mover.center(), damage, Vec3::ZERO, stun);
                    }
                }
                // One step more than it takes to reach the last one.
                front < radius + 2.0 * speed * step
            }
            Spell::Swarm {
                seconds,
                radius,
                groups,
                speed,
                every,
                damage,
            } => {
                let groups = (groups as usize).min(HELPERS);
                for i in 0..groups {
                    let others = self.helpers.map(|helper| helper.prey);
                    let helper = &mut self.helpers[i];
                    let have = |enemy: Entity| {
                        let others = (0..groups).filter(|other| *other != i && others[*other] == Some(enemy));
                        others.count() as f32
                    };
                    let keeps = |enemy: Entity| helper.prey == Some(enemy);
                    // The nearest one to the hero that the fewest other groups have, rather the same as before.
                    let prey =
                        enemies
                            .iter()
                            .filter(|(.., life, _)| life.now > 0.0)
                            .filter_map(|(enemy, _, body, ..)| {
                                let gap = level(body, hero.mover.feet);
                                let worth = gap * if keeps(enemy) { 0.6 } else { 1.0 } + 2.0 * radius * have(enemy);
                                (gap <= radius).then_some((enemy, body.mover.center(), body.mover.shape.radius, worth))
                            });
                    let prey = prey.min_by(|a, b| a.3.total_cmp(&b.3));
                    // Where it flies: around its enemy, or in circles above the hero.
                    let turn = 5.0 * self.seconds + TAU * i as f32 / groups as f32;
                    let circle = Vec3::new(libm::cosf(turn), 0.35 * libm::sinf(1.7 * turn), libm::sinf(turn));
                    let goal = match prey {
                        Some((_, center, size, _)) => center + circle * (size + 0.35),
                        None => hero.mover.head() + Vec3::Y * 0.7 + circle * 1.3,
                    };
                    let wanted = (goal - helper.at) * 6.0;
                    let pace = helper.velocity.length().max(3.0);
                    helper.velocity = steer(helper.velocity.normalize_or(Vec3::Y) * pace, wanted, 14.0 * step)
                        .normalize_or(Vec3::Y)
                        * wanted.length().clamp(1.0, speed);
                    helper.at += helper.velocity * step;
                    helper.prey = prey.map(|prey| prey.0);
                    helper.rest -= step;
                    if let Some((enemy, center, size, _)) = prey
                        && helper.at.distance(center) <= size + 1.4
                        && let Ok((.., mut conditions)) = enemies.get_mut(enemy)
                    {
                        conditions.distracted = conditions.distracted.max(0.7);
                        if helper.rest <= 0.0 {
                            helper.rest = every;
                            blow.strike(enemy, helper.at, damage, Vec3::ZERO, 0.0);
                        }
                    }
                }
                self.count += 1;
                if self.count.is_multiple_of(2) {
                    for helper in &self.helpers[..groups] {
                        bursts.write(Burst {
                            effect: Effect::Fireflies,
                            at: helper.at,
                            toward: helper.velocity,
                        });
                    }
                }
                self.seconds < seconds
            }
        }
    }
}

fn is_alive((_, _, _, life, _): &(Entity, &Enemy, &Body, &Life, Mut<Conditions>)) -> bool {
    life.now > 0.0
}

/// Gives back this share of the life within so many seconds, and what is left of an earlier healing on top: whoever drinks a flask and then
/// calls the tide loses nothing of it.
fn heal(conditions: &mut Conditions, share: f32, seconds: f32) {
    let left = conditions.healing * conditions.healing_rate;
    (conditions.healing, conditions.healing_rate) = (seconds, (left + share) / seconds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tide_keeps_what_is_left_of_a_flask() {
        let mut conditions = Conditions::default();
        heal(&mut conditions, 0.35, 5.0);
        assert!((conditions.healing * conditions.healing_rate - 0.35).abs() < 1e-6);
        // A flask that has given a quarter of its 40 %
        (conditions.healing, conditions.healing_rate) = (1.5, 0.2);
        heal(&mut conditions, 0.35, 5.0);
        assert_eq!(conditions.healing, 5.0);
        assert!((conditions.healing * conditions.healing_rate - 0.65).abs() < 1e-6);
    }
}
