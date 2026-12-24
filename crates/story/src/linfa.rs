//! Linfa, the sap of the great Ceiba: the hero carries some of it with him and heals himself with it. How much is in a flask, and how many
//! he carries, says `ts_rules`.

use bevy::prelude::*;
use ts_contracts::{Banner, Burst, Effect, Hero, Intent, Life, PlaySound, Sound};
use ts_rules::flask;

use crate::tale::TALE;
use crate::{Course, Reward};

/// Nothing happens to somebody who is well, or who is being healed already.
pub fn drink(intent: Res<Intent>, mut course: ResMut<Course>, lives: Query<&Life, With<Hero>>, mut reward: Reward) {
    if !intent.heal {
        return;
    }
    let (Some(life), Some((body, mut conditions))) = (lives.iter().next(), reward.heroes.iter_mut().next()) else {
        return;
    };
    let is_hurt = life.now > 0.0 && life.now < life.full;
    if !is_hurt || conditions.healing > 0.0 {
        return;
    }
    if reward.game.0.sap == 0 {
        if !std::mem::replace(&mut course.is_told, true) {
            reward.banners.write(Banner {
                text: TALE.no_linfa.name(),
            });
        }
        return;
    }
    reward.game.0.sap -= 1;
    course.is_told = false;
    conditions.healing = flask().seconds;
    conditions.healing_rate = flask().share / flask().seconds;
    let at = body.mover.feet;
    reward.bursts.write(Burst {
        effect: Effect::Healing,
        at,
        toward: Vec3::Y * body.mover.shape.height,
    });
    reward.sounds.write(PlaySound {
        sound: Sound::Sip,
        at: Some(at),
    });
}
