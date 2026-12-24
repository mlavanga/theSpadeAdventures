//! Takes the place of the hero and of `ts_combat` in the tests and pictures of this crate.

use bevy::prelude::*;
use ts_collision::{Nearby, STEP_SECONDS, Shape};
use ts_contracts::{Body, Conditions, Defeat, Enemy, Hero, Life, Realm, SimSet, Strike, Wound};
use ts_core::HeroId;

/// What the hero of a test does.
#[derive(Resource, Default)]
pub struct Errand {
    /// Velocity on the ground.
    pub go: Vec3,
    /// Stays where he is, even in the air.
    pub hangs: bool,
}

pub fn build(app: &mut App) {
    app.init_resource::<Errand>()
        .add_systems(FixedUpdate, walk.in_set(SimSet::Movement))
        .add_systems(FixedUpdate, (count_down, fight).chain().in_set(SimSet::Damage));
}

pub fn hero(at: Vec3, life: f32) -> impl Bundle {
    (
        Hero {
            id: HeroId::Ambra,
            held: 0,
        },
        Life { now: life, full: life },
        Body::new(Shape::HERO, at, 0.0),
    )
}

fn walk(errand: Res<Errand>, realm: Res<Realm>, mut nearby: Local<Nearby>, mut heroes: Query<&mut Body, With<Hero>>) {
    for mut body in &mut heroes {
        if !errand.hangs {
            body.mover.walk(&realm.solids, &mut nearby, errand.go);
            body.turn_to(errand.go, 0.2);
        }
    }
}

fn count_down(mut all: Query<&mut Conditions>) {
    for mut conditions in &mut all {
        conditions.stunned = (conditions.stunned - STEP_SECONDS).max(0.0);
        conditions.slowed = (conditions.slowed - STEP_SECONDS).max(0.0);
        conditions.distracted = (conditions.distracted - STEP_SECONDS).max(0.0);
        conditions.untouchable = (conditions.untouchable - STEP_SECONDS).max(0.0);
    }
}

fn fight(
    mut strikes: MessageReader<Strike>,
    mut wounds: MessageWriter<Wound>,
    mut defeats: MessageWriter<Defeat>,
    mut all: Query<(&mut Life, &mut Conditions, &Body, Option<&Enemy>)>,
) {
    for strike in strikes.read() {
        let Ok((mut life, mut conditions, body, enemy)) = all.get_mut(strike.to) else {
            continue;
        };
        if life.now <= 0.0 || conditions.untouchable > 0.0 {
            continue;
        }
        life.now = (life.now - strike.damage).max(0.0);
        conditions.stunned = conditions.stunned.max(strike.stun);
        wounds.write(Wound {
            strike: *strike,
            lost: strike.damage,
            is_critical: false,
        });
        if life.now <= 0.0 {
            defeats.write(Defeat {
                who: strike.to,
                enemy: enemy.map(|enemy| enemy.kind),
                at: body.mover.feet,
            });
        }
    }
}
