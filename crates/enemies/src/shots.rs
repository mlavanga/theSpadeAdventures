//! What enemies throw: it flies, hits and leaves a trace. `looks` draws it.

use bevy::prelude::*;
use ts_ai::{Attack, Form, Landing, Shot, Throw, species};
use ts_contracts::{AppState, Body, Burst, Conditions, Effect, Hero, Life, Realm, Respawn, SimSet, Strike};
use ts_core::EnemyKind;

use crate::foes::{Arena, Foe, harm, slow};

#[derive(Component)]
pub struct Missile {
    pub kind: EnemyKind,
    pub shot: Shot,
    /// Where it was one step ago, for the display between two steps.
    pub before: Vec3,
    attack: u8,
    by: Entity,
    /// Factor for its damage, from whoever has thrown it.
    strength: f32,
}

/// What is left on the ground or on a trunk for a while.
#[derive(Component)]
pub struct Trace {
    pub kind: EnemyKind,
    pub seconds: f32,
}

impl Trace {
    pub const LASTS: f32 = 5.0;
}

impl Missile {
    fn attack(&self) -> &'static Attack {
        &species(self.kind).attacks[usize::from(self.attack)]
    }
}

pub fn leave(commands: &mut Commands, by: Entity, (kind, strength): (EnemyKind, f32), throw: Throw) {
    let at = throw.shot.at;
    commands.spawn((
        Missile {
            kind,
            shot: throw.shot,
            before: at,
            attack: throw.attack,
            by,
            strength,
        },
        Transform::from_translation(at),
        Visibility::default(),
        DespawnOnExit(AppState::InGame),
    ));
}

pub fn build(app: &mut App) {
    app.add_systems(FixedFirst, rest)
        .add_systems(FixedUpdate, fly.in_set(SimSet::Attack))
        .add_systems(PostUpdate, clear.run_if(on_message::<Respawn>));
}

/// Before every step, also while the game stands still: whatever no longer flies is shown where it is.
fn rest(mut missiles: Query<&mut Missile>) {
    for mut missile in &mut missiles {
        missile.before = missile.shot.at;
    }
}

fn fly(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    realm: Res<Realm>,
    mut missiles: Query<(Entity, &mut Missile)>,
    mut heroes: Query<(Entity, &Body, &Life, &mut Conditions), (With<Hero>, Without<Foe>)>,
    mut strikes: MessageWriter<Strike>,
    mut bursts: MessageWriter<Burst>,
) {
    let mut hero = heroes.iter_mut().find(|(_, _, life, _)| life.now > 0.0);
    for (entity, mut missile) in &mut missiles {
        let prey = hero.as_ref().map(|(_, body, ..)| &body.mover);
        let Some(landing) = missile.shot.step(&realm.solids, &mut arena.nearby, prey) else {
            continue;
        };
        commands.entity(entity).despawn();
        let (at, attack) = (missile.shot.at, missile.attack());
        let Form::Throw { splash, .. } = attack.form else {
            continue;
        };
        if let Some((hero, body, _, conditions)) = &mut hero {
            let way = body.mover.center() - at;
            // The full force where it lands, half of it at the edge.
            let force = if landing == Landing::Prey {
                1.0
            } else {
                let share = way.length() / (splash + body.mover.shape.radius);
                if share < 1.0 { 1.0 - 0.5 * share } else { 0.0 }
            };
            if force > 0.0 {
                let along = if landing == Landing::Prey {
                    missile.shot.velocity
                } else {
                    way
                };
                let along = along.with_y(0.0).normalize_or_zero();
                strikes.write(Strike {
                    to: *hero,
                    by: Some(missile.by),
                    damage: attack.damage * missile.strength * force,
                    harm: harm(attack.harm),
                    at,
                    push: (along + Vec3::Y * 0.3) * attack.push * force,
                    stun: attack.stun,
                });
                slow(conditions, attack.slow);
            }
        }
        let stays = match landing {
            Landing::Solid(normal) => Some((at, normal)),
            // What has hit the hero runs down to his feet.
            Landing::Prey => hero
                .as_ref()
                .filter(|(_, body, ..)| body.mover.ground.is_some())
                .map(|(_, body, ..)| (body.mover.feet, Vec3::Y)),
            Landing::Lost => None,
        };
        if let Some((at, normal)) = stays {
            bursts.write(Burst {
                effect: Effect::Dust,
                at,
                toward: normal * 0.4,
            });
            commands.spawn((
                Trace {
                    kind: missile.kind,
                    seconds: 0.0,
                },
                Transform::from_translation(at)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, normal.normalize_or(Vec3::Y))),
                Visibility::default(),
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
}

fn clear(mut commands: Commands, things: Query<Entity, Or<(With<Missile>, With<Trace>)>>) {
    for thing in &things {
        commands.entity(thing).despawn();
    }
}
