//! The hero strikes with what is in hand: presses become blows, and blows land when the animation says so.

use bevy::prelude::*;
use ts_arsenal::{Blow, Form, Matter, Push, Weapon, faces, flat, weapon};
use ts_collision::Nearby;
use ts_contracts::{
    Act, Body, Burst, Conditions, Dash, Deed, Effect, Enemy, Figure, Game, Harm, Hero, Intent, Life, MainAction,
    PlaySound, Realm, Sound, Strike, Target, Way,
};

use super::aim::gap;
use super::effects::Flourish;
use super::harm::HitStop;
use super::shots::{Shot, Shots};

/// How the hero fights at the moment. Every hero has it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Fighter {
    doing: Doing,
    /// A press that has not become a blow yet.
    is_waiting: bool,
    /// The weapon that the player asked for.
    wanted: Option<u8>,
    /// Number of the next blow of the combination, and the seconds that are left for it.
    next: u8,
    grace: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Doing {
    #[default]
    Nothing,
    /// Charges the blow with this number, for so many seconds already.
    Drawing { number: u8, seconds: f32 },
    /// Strikes the blow with this number, charged by a share from 0 to 1.
    Striking {
        number: u8,
        charge: f32,
        has_stepped: bool,
        has_landed: bool,
    },
}

/// How far above and below its own height the hero reaches with a weapon, in metres.
const STRETCH: f32 = 0.9;
/// Longest step towards an enemy, in seconds. It is the last thing before a blow lands: a hammer that comes down slowly still meets an
/// enemy who goes away from it, and as long as it is raised the hero can dodge.
const STEP: f32 = 0.2;

pub(crate) fn harm_of(matter: Matter) -> Harm {
    match matter {
        Matter::Blade => Harm::Blade,
        Matter::Blunt => Harm::Blunt,
        Matter::Arrow => Harm::Arrow,
        Matter::Water => Harm::Water,
        Matter::Spark => Harm::Spark,
        Matter::Thorn => Harm::Thorn,
    }
}

/// The sound of the weapon itself. A light blade is heard when it starts to move, everything else when it lands.
fn sound_of(matter: Matter, blow: &Blow) -> Sound {
    match matter {
        Matter::Arrow => Sound::Bow,
        Matter::Water => Sound::Water,
        Matter::Spark => Sound::Spark,
        Matter::Blade if blow.seconds < 0.6 => Sound::Blade,
        _ => Sound::Heavy,
    }
}

/// Where a shot leaves, or a chain begins.
fn hand(body: &Body) -> Vec3 {
    body.mover.feet + Vec3::Y * (0.78 * body.mover.shape.height) + body.forward() * 0.55
}

type Foe = (Entity, &'static Body, &'static Life);

pub(crate) fn attack(
    time: Res<Time>,
    intent: Res<Intent>,
    action: Res<MainAction>,
    target: Res<Target>,
    realm: Option<Res<Realm>>,
    mut game: Option<ResMut<Game>>,
    mut heroes: Query<
        (
            Entity,
            &Body,
            &mut Hero,
            Option<&mut Figure>,
            &mut Act,
            &Conditions,
            &Life,
            &mut Fighter,
        ),
        Without<Enemy>,
    >,
    enemies: Query<Foe, With<Enemy>>,
    mut nearby: Local<Nearby>,
    mut shots: ResMut<Shots>,
    mut out: Out,
) {
    let Ok((me, body, mut hero, mut figure, mut act, conditions, life, mut fighter)) = heroes.single_mut() else {
        return;
    };
    if life.now <= 0.0 || conditions.stunned > 0.0 {
        *fighter = Fighter::default();
        return;
    }
    let step = time.delta_secs();
    fighter.is_waiting |= intent.main && *action == MainAction::Attack;
    fighter.wanted = intent.weapon.or(fighter.wanted);
    fighter.grace -= step;

    let held = weapon(hero.weapon());
    // Number and charge of a blow that begins now
    let mut begins = None;
    match fighter.doing {
        Doing::Nothing => {}
        // A dodge, a power or a hard hit came in between.
        Doing::Drawing { .. } if act.deed != Some(Deed::Windup) => fighter.doing = Doing::Nothing,
        Doing::Drawing { number, seconds } if intent.is_main_held => {
            fighter.doing = Doing::Drawing {
                number,
                seconds: seconds + step,
            };
            // The arrow stays drawn however long the key is held: the deed must not run out.
            act.seconds = act.seconds.min(act.lasts - 2.0 * step);
        }
        Doing::Drawing { number, seconds } => {
            begins = Some((number, held.charge.map_or(0.0, |charge| charge.share(seconds))));
        }
        Doing::Striking { number, .. } if act.deed != Some(Deed::Attack(number)) => fighter.doing = Doing::Nothing,
        Doing::Striking {
            number,
            charge,
            has_landed: false,
            ..
        } if act.share() >= Act::LANDS => {
            fighter.doing = Doing::Striking {
                number,
                charge,
                has_stepped: true,
                has_landed: true,
            };
            let landing = Landing {
                me,
                body,
                matter: held.matter,
                blow: held.charged(number, charge),
                charge,
                target: target.0,
            };
            landing.land(&enemies, realm.as_deref(), &mut nearby, &mut shots, &mut out);
        }
        Doing::Striking { .. } => {}
    }

    if begins.is_none() {
        if fighter.doing != Doing::Nothing || act.deed.is_some() {
            return;
        }
        if let Some(wanted) = fighter.wanted.take()
            && hero.held != wanted & 1
        {
            hero.held = wanted & 1;
            fighter.grace = 0.0;
            if let Some(figure) = &mut figure {
                figure.held = hero.held;
            }
            if let Some(game) = &mut game {
                game.0.weapon = hero.held;
            }
            out.sounds.write(PlaySound {
                sound: Sound::Whoosh,
                at: Some(body.mover.center()),
            });
        }
        if std::mem::take(&mut fighter.is_waiting) {
            let number = if fighter.grace > 0.0 { fighter.next } else { 0 };
            if let Some(charge) = weapon(hero.weapon()).charge {
                fighter.doing = Doing::Drawing { number, seconds: 0.0 };
                act.begin(Deed::Windup, charge.seconds);
            } else {
                begins = Some((number, 0.0));
            }
        }
    }
    let Some((number, charge)) = begins else { return };
    let held = weapon(hero.weapon());
    strike(&mut fighter, &mut act, held, number, charge);
    let blow = held.blow(number);
    if sound_of(held.matter, blow) == Sound::Blade {
        out.sounds.write(PlaySound {
            sound: Sound::Blade,
            at: Some(body.mover.center()),
        });
    }
}

/// Steps towards an enemy who is a little too far away for the blow that is about to land.
pub(crate) fn approach(
    target: Res<Target>,
    realm: Option<Res<Realm>>,
    mut heroes: Query<(&Body, &Hero, &Act, Option<&Way>, &mut Fighter), Without<Enemy>>,
    enemies: Query<Foe, With<Enemy>>,
    mut nearby: Local<Nearby>,
    mut dashes: MessageWriter<Dash>,
) {
    let Ok((body, hero, act, way, mut fighter)) = heroes.single_mut() else {
        return;
    };
    let Doing::Striking {
        number, has_stepped, ..
    } = &mut fighter.doing
    else {
        return;
    };
    let held = weapon(hero.weapon());
    let blow = held.blow(*number);
    let left = blow.seconds * (Act::LANDS - act.share());
    if *has_stepped || act.deed != Some(Deed::Attack(*number)) || left > STEP {
        return;
    }
    *has_stepped = true;
    let is_free = way.is_none_or(|way| *way == Way::Free) && body.mover.ground.is_some();
    if is_free
        && let Some((_, enemy, _)) = target.0.and_then(|enemy| enemies.get(enemy).ok())
        && let Some(way) = step_closer(held, blow, left, body, enemy)
        && has_ground(realm.as_deref(), &mut nearby, body.mover.feet + way)
    {
        dashes.write(Dash { way, seconds: left });
    }
}

/// Begins a blow. Its first movement shows at once.
fn strike(fighter: &mut Fighter, act: &mut Act, held: &Weapon, number: u8, charge: f32) {
    let seconds = held.blow(number).seconds;
    fighter.doing = Doing::Striking {
        number,
        charge,
        has_stepped: false,
        has_landed: false,
    };
    fighter.next = (number + 1) % held.blows.len() as u8;
    fighter.grace = seconds + held.grace;
    act.begin(Deed::Attack(number), seconds);
}

/// The way that brings an enemy into reach who will be a little too far away when this blow lands, after so many seconds.
fn step_closer(held: &Weapon, blow: &Blow, seconds: f32, hero: &Body, enemy: &Body) -> Option<Vec3> {
    let (Form::Swing { reach, .. } | Form::Chain { reach, .. }) = blow.form else {
        return None;
    };
    let mut enemy = enemy.mover.clone();
    enemy.feet += enemy.velocity.with_y(0.0) * seconds;
    let gap = gap(&hero.mover, &enemy);
    let missing = gap - 0.6 * reach;
    (missing > 0.15 && gap <= reach + held.lunge)
        .then(|| flat(enemy.center() - hero.mover.center()) * missing.min(held.lunge))
}

/// Whether the hero can stand at a place. Nobody steps down from a platform only to reach a drone.
fn has_ground(realm: Option<&Realm>, nearby: &mut Nearby, feet: Vec3) -> bool {
    /// How far above and below the place the ground may be, in metres. That is enough for every slope that can be walked on.
    const ABOVE: f32 = 0.7;
    const BELOW: f32 = 1.4;
    realm.is_none_or(|realm| {
        let down = Vec3::NEG_Y * (ABOVE + BELOW);
        realm.solids.cast(nearby, feet + Vec3::Y * ABOVE, down, 0.05).is_some()
    })
}

/// What a blow sets off.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Out<'w> {
    pub strikes: MessageWriter<'w, Strike>,
    pub sounds: MessageWriter<'w, PlaySound>,
    pub bursts: MessageWriter<'w, Burst>,
    pub flourishes: MessageWriter<'w, Flourish>,
    pub hit_stop: ResMut<'w, HitStop>,
}

/// A blow at the moment in which it lands.
struct Landing<'a> {
    me: Entity,
    body: &'a Body,
    matter: Matter,
    /// As strong as its charge has made it.
    blow: Blow,
    charge: f32,
    target: Option<Entity>,
}

impl Landing<'_> {
    fn land(
        &self,
        enemies: &Query<Foe, With<Enemy>>,
        realm: Option<&Realm>,
        nearby: &mut Nearby,
        shots: &mut Shots,
        out: &mut Out,
    ) {
        let sound = sound_of(self.matter, &self.blow);
        if sound != Sound::Blade {
            out.sounds.write(PlaySound {
                sound,
                at: Some(hand(self.body)),
            });
        }
        let target = self.target.and_then(|target| enemies.get(target).ok());
        let target = target.filter(|(_, _, life)| life.now > 0.0);
        match self.blow.form {
            Form::Swing { reach, arc } => {
                let facing = self.facing(target, reach);
                let mut has_hit = false;
                for (enemy, body, _) in enemies.iter().filter(|foe| self.reaches(foe, facing, reach, arc)) {
                    has_hit = true;
                    out.strikes.write(self.strike(enemy, body, 1.0));
                    out.hit_stop.ask(HitStop::BRIEF);
                }
                if self.matter == Matter::Blunt {
                    out.flourishes.write(Flourish::Slam {
                        at: self.body.mover.feet + facing * 0.7 * reach,
                    });
                } else if !has_hit && let Some(realm) = realm {
                    self.scratch(facing, reach, realm, nearby, out);
                }
            }
            Form::Chain {
                reach,
                arc,
                jump,
                share,
            } => {
                let facing = self.facing(target, reach);
                let first = target.filter(|foe| self.reaches(foe, facing, reach, arc)).or_else(|| {
                    let near = enemies.iter().filter(|foe| self.reaches(foe, facing, reach, arc));
                    near.min_by(|a, b| gap(&self.body.mover, &a.1.mover).total_cmp(&gap(&self.body.mover, &b.1.mover)))
                });
                let from = hand(self.body);
                let Some((first, body, _)) = first else {
                    out.flourishes.write(Flourish::Spark {
                        from,
                        to: from + facing * reach,
                    });
                    return;
                };
                let strike = self.strike(first, body, 1.0);
                out.flourishes.write(Flourish::Spark { from, to: strike.at });
                out.strikes.write(strike);
                out.hit_stop.ask(HitStop::BRIEF);
                let middle = body.mover.center();
                let others = enemies
                    .iter()
                    .filter(|(enemy, _, life)| *enemy != first && life.now > 0.0);
                let others = others.map(|(enemy, body, _)| (enemy, body, body.mover.center().distance(middle)));
                let next = others
                    .filter(|(.., far)| *far <= jump)
                    .min_by(|a, b| a.2.total_cmp(&b.2));
                if let Some((second, body, _)) = next {
                    let strike = Strike {
                        at: body.mover.center(),
                        ..self.strike(second, body, share)
                    };
                    out.flourishes.write(Flourish::Spark {
                        from: middle,
                        to: strike.at,
                    });
                    out.strikes.write(strike);
                }
            }
            Form::Shot { speed, range, look, .. } => {
                let from = hand(self.body);
                let aim = target.map_or(self.body.forward(), |(_, enemy, _)| {
                    // Where the enemy will be when the shot arrives.
                    let to = enemy.mover.center() - from;
                    to + enemy.mover.velocity * (to.length() / speed)
                });
                shots.0.push(Shot {
                    by: self.me,
                    matter: self.matter,
                    blow: self.blow,
                    charge: self.charge,
                    at: from,
                    before: from,
                    from,
                    velocity: aim.normalize_or(self.body.forward()) * speed,
                    left: range,
                    target: target.map(|(enemy, ..)| enemy),
                    hurt: [None; Shot::PIERCES],
                });
                out.flourishes.write(Flourish::Muzzle {
                    at: from,
                    look,
                    charge: self.charge,
                });
            }
        }
    }

    /// Towards the target if it is near enough for this blow, or else straight ahead.
    fn facing(&self, target: Option<(Entity, &Body, &Life)>, reach: f32) -> Vec3 {
        let near = target.filter(|(_, enemy, _)| gap(&self.body.mover, &enemy.mover) <= reach + 0.5);
        let to = near.map(|(_, enemy, _)| flat(enemy.mover.center() - self.body.mover.center()));
        to.filter(|to| *to != Vec3::ZERO).unwrap_or(self.body.forward())
    }

    fn reaches(&self, (_, enemy, life): &(Entity, &Body, &Life), facing: Vec3, reach: f32, arc: f32) -> bool {
        let (hero, enemy) = (&self.body.mover, &enemy.mover);
        let to = enemy.center() - hero.center();
        let is_level = enemy.feet.y <= hero.feet.y + hero.shape.height + STRETCH
            && enemy.feet.y + enemy.shape.height >= hero.feet.y - STRETCH;
        life.now > 0.0 && is_level && to.with_y(0.0).length() - enemy.shape.radius <= reach && faces(facing, to, arc)
    }

    fn strike(&self, enemy: Entity, body: &Body, share: f32) -> Strike {
        let (hero, mover) = (&self.body.mover, &body.mover);
        let to = flat(mover.center() - hero.center());
        // On the skin that the hero sees, at the height of its hands.
        let height = (hand(self.body).y - mover.feet.y).clamp(0.2, (mover.shape.height - 0.2).max(0.2));
        let Push(away, up) = self.blow.push;
        Strike {
            to: enemy,
            by: Some(self.me),
            damage: self.blow.damage * share,
            harm: harm_of(self.matter),
            at: mover.feet + Vec3::Y * height - to * mover.shape.radius,
            push: to * away + Vec3::Y * up,
            stun: self.blow.stun,
        }
    }

    /// Chips fly where a blade meets a trunk instead of an enemy.
    fn scratch(&self, facing: Vec3, reach: f32, realm: &Realm, nearby: &mut Nearby, out: &mut Out) {
        let (from, path) = (self.body.mover.center(), facing * reach);
        if let Some(hit) = realm.solids.cast(nearby, from, path, 0.1) {
            out.bursts.write(Burst {
                effect: Effect::Hit(harm_of(self.matter)),
                at: from + path * hit.time,
                toward: hit.normal,
            });
            out.sounds.write(PlaySound {
                sound: Sound::Hit,
                at: Some(from + path * hit.time),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use ts_arsenal::{Charge, Look};
    use ts_collision::Shape;

    use super::super::shots::{Ropes, fly};
    use super::*;

    /// A weapon that does not exist yet: every form is one of its blows, two shots differ in all they do, and all of them can
    /// be charged.
    fn staff_of_everything() -> Weapon {
        let blow = |damage, away, stun, form| Blow {
            seconds: 0.5,
            damage,
            push: Push(away, 0.0),
            stun,
            form,
            slash: None,
        };
        let shot = |speed, pull, look| Form::Shot {
            speed,
            range: 20.0,
            steer: 1.0,
            splash: None,
            pull,
            look,
        };
        Weapon {
            matter: Matter::Blade,
            blows: vec![
                blow(5.0, 1.0, 0.0, shot(30.0, 0.0, Look::Arrow)),
                blow(8.0, 3.0, 0.7, shot(60.0, 0.0, Look::Orb)),
                blow(6.0, 2.0, 0.1, Form::Swing { reach: 3.0, arc: 90.0 }),
                blow(
                    7.0,
                    4.0,
                    0.2,
                    Form::Chain {
                        reach: 3.0,
                        arc: 90.0,
                        jump: 2.0,
                        share: 0.5,
                    },
                ),
            ],
            grace: 0.0,
            lunge: 0.0,
            charge: Some(Charge {
                seconds: 1.0,
                damage: 3.0,
                push: 2.0,
            }),
        }
    }

    /// What an enemy gets that stands 2 m ahead.
    fn strikes(weapon: &Weapon, number: u8, charge: f32) -> Vec<Strike> {
        let mut world = World::new();
        world.init_resource::<Shots>();
        world.init_resource::<Ropes>();
        world.init_resource::<HitStop>();
        world.init_resource::<Messages<Strike>>();
        world.init_resource::<Messages<PlaySound>>();
        world.init_resource::<Messages<Burst>>();
        world.init_resource::<Messages<Flourish>>();
        world.init_resource::<Messages<Dash>>();
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_millis(50));
        world.insert_resource(time);
        let body = Body::new(Shape::HERO, Vec3::ZERO, 0.0);
        let hero = Hero {
            id: ts_core::HeroId::Ambra,
            held: 0,
        };
        let me = world.spawn((body.clone(), hero)).id();
        let enemy = Enemy {
            kind: ts_core::EnemyKind::RagnoTessitore,
        };
        let life = Life {
            now: 100.0,
            full: 100.0,
        };
        let there = Body::new(Shape::HERO, Vec3::NEG_Z * 2.0, 0.0);
        let target = world.spawn((there, enemy, life)).id();
        let (matter, blow) = (weapon.matter, weapon.charged(number, charge));
        let land = move |enemies: Query<Foe, With<Enemy>>, mut shots: ResMut<Shots>, mut out: Out| {
            let landing = Landing {
                me,
                body: &body,
                matter,
                blow,
                charge,
                target: Some(target),
            };
            landing.land(&enemies, None, &mut Nearby::default(), &mut shots, &mut out);
        };
        world.run_system_once(land).expect("everything is there");
        for _ in 0..3 {
            world.run_system_once(fly).expect("everything is there");
        }
        world.resource_mut::<Messages<Strike>>().drain().collect()
    }

    #[test]
    fn a_shot_remembers_its_blow_and_a_charge_counts_for_every_form() {
        let weapon = staff_of_everything();
        for (number, blow) in weapon.blows.iter().enumerate() {
            for (charge, damage, push) in [(0.0, 1.0, 1.0), (0.5, 2.0, 1.5)] {
                let strikes = strikes(&weapon, number as u8, charge);
                let [strike] = strikes[..] else {
                    panic!("{strikes:?} from blow {number}");
                };
                let got = (strike.damage, strike.push.length(), strike.stun);
                assert_eq!(got, (blow.damage * damage, blow.push.0 * push, blow.stun), "{blow:?}");
            }
        }
    }
}
