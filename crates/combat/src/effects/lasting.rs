//! What is seen as long as something lasts: conditions of a body, a blow, a spell that is being cast, shots in the air. All of
//! it follows from the state of the game in every frame. Nothing has to be begun or ended.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use ts_arsenal::{Blow, Charge, Form, Look, power, weapon};
use ts_contracts::{Act, Conditions, Deed, Hero, Realm};

use super::super::shots::Shot;
use super::cloud::{Mote, Pose};
use super::looks::{EARTH, GOLD, LIME, SHOCK, STEEL, Show, WATER, floor, smooth};
use super::sprite::{Canvas, Ink, Shape};

/// A body as it is shown in this frame.
#[derive(Clone, Copy)]
pub(crate) struct Shown<'a> {
    pub place: &'a Transform,
    pub radius: f32,
    pub height: f32,
    pub velocity: Vec3,
    pub is_robot: bool,
    pub conditions: &'a Conditions,
}

fn spin(turn: f32) -> Vec3 {
    Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn))
}

/// Comes and goes softly by the seconds that are left.
fn ease(left: f32) -> f32 {
    (left / 0.4).clamp(0.0, 1.0)
}

pub(crate) fn conditions(body: Shown, show: &mut Show, canvas: &mut Canvas, realm: Option<&Realm>) {
    let Shown {
        place,
        radius,
        height,
        is_robot,
        conditions,
        ..
    } = body;
    let (feet, now) = (place.translation, canvas.now);
    // What lasts for seconds and stands between the eye and the body is only a hint, or else it would hide the body.
    let look = (canvas.eye - feet).with_y(0.0).normalize_or_zero();
    let veil = |away: Vec3| 1.0 - 0.8 * smooth(-0.1, 0.5, away.dot(look));
    if conditions.guarded > 0.0 {
        let share = ease(conditions.guarded);
        const ROWS: usize = 3;
        const PLATES: usize = 5;
        for i in 0..ROWS * PLATES {
            let row = i % ROWS;
            let turn = TAU * (i / ROWS) as f32 / PLATES as f32 + 0.5 * row as f32;
            let turn = turn + now * if row == 1 { -0.9 } else { 0.8 };
            let away = spin(turn);
            let up = feet + Vec3::Y * height * (0.28 + 0.29 * row as f32 + 0.02 * libm::sinf(now * 2.0 + i as f32));
            let at = up + away * (radius + 0.30 + 0.4 * (1.0 - share));
            let right = away.cross(Vec3::Y) * 0.17;
            let ink = Ink {
                light: Vec3::ONE,
                cover: 1.0,
            };
            canvas.plane(
                Shape::Plate,
                at,
                right,
                Vec3::Y * 0.25 + away * 0.04,
                0.0,
                i as f32 * 0.137,
                ink.at(share * veil(away)),
            );
        }
        floor(
            canvas,
            realm,
            Shape::Circle,
            feet,
            1.15,
            0.0,
            0.0,
            0.0,
            LIME.at(0.45 * share),
        );
    }
    if conditions.healing > 0.0 {
        let share = ease(conditions.healing);
        const STRANDS: usize = 3;
        const PARTS: usize = 14;
        for strand in 0..STRANDS {
            let begin = TAU * strand as f32 / STRANDS as f32;
            let turn = |along: f32| spin(along * 5.2 - now * 3.4 + begin);
            let ribbon = |along: f32| {
                feet + turn(along) * (radius + 0.42 - 0.16 * along) + Vec3::Y * (0.08 + along * (height + 0.35))
            };
            for part in 0..PARTS {
                let (low, high) = (part as f32 / PARTS as f32, (part as f32 + 1.0) / PARTS as f32);
                // Thin at both ends
                let width = 0.17 * libm::sinf((0.5 * (low + high)) * PI).max(0.0) + 0.01;
                let along = high - low;
                // Neighbours overlap by half of their length and fade into each other.
                let (from, to) = (ribbon(low - 0.25 * along), ribbon(high + 0.25 * along));
                let share = share * veil(turn(0.5 * (low + high)));
                let ink = Ink {
                    light: Vec3::splat(share),
                    cover: 0.7 * share,
                };
                canvas.line(
                    Shape::Stream,
                    from,
                    to,
                    width,
                    now.fract(),
                    1.3 * part as f32 + 7.0 * strand as f32,
                    ink,
                );
            }
        }
        let ripple = (now * 0.8).fract();
        floor(
            canvas,
            realm,
            Shape::Ring,
            feet,
            0.4 + 1.1 * ripple,
            0.0,
            ripple,
            0.3,
            WATER.at(0.7 * share * (1.0 - ripple)),
        );
        // Fourteen times a second
        let is_time = show.dice.unit() < 14.0 / 60.0;
        show.spray(u32::from(is_time), |dice| Mote {
            at: feet + dice.around() * dice.range(0.3, 0.8) + Vec3::Y * 0.2,
            velocity: Vec3::Y * dice.range(0.9, 1.8),
            lasts: dice.range(0.6, 1.1),
            size: Vec2::splat(dice.range(0.04, 0.09)),
            grows: 0.2,
            ink: WATER.mix(LIME, dice.unit()),
            ..default()
        });
    }
    if conditions.stunned > 0.0 {
        let share = ease(conditions.stunned);
        for i in 0..4 {
            let away = spin(now * 4.5 + TAU * i as f32 / 4.0) * (radius + 0.12);
            let at = feet + Vec3::Y * (height + 0.22 + 0.05 * libm::sinf(now * 7.0 + i as f32)) + away;
            // Those of somebody right in front of the eye must not cover the fight behind him.
            let near = (0.22 * at.distance(canvas.eye)).clamp(0.3, 1.0);
            canvas.facing(
                Shape::Star,
                at,
                Vec2::splat(0.26 * near),
                0.3,
                0.0,
                0.0,
                Ink::light(2.4, 2.0, 0.5).at(share),
            );
        }
    }
    if conditions.slowed > 0.0 {
        let share = ease(conditions.slowed);
        for i in 0..7 {
            let away = spin(TAU * i as f32 / 7.0 + 0.3);
            let foot = feet + away * (radius + 0.16) - Vec3::Y * 0.05;
            let tip = foot + Vec3::Y * 0.55 * share - away * 0.24 + away.cross(Vec3::Y) * 0.12;
            canvas.line(
                Shape::Thorn,
                foot,
                tip,
                0.075,
                0.0,
                0.0,
                Ink::solid(1.0, 1.0, 1.0).at(share),
            );
        }
        floor(
            canvas,
            realm,
            Shape::Glow,
            feet,
            radius + 0.7,
            0.0,
            0.0,
            0.0,
            LIME.at(0.25 * share),
        );
    }
    // Lightning runs over a robot that cannot move. Whoever stands open for a harder blow, robot or not, has a star from `ts_enemies`.
    if is_robot && conditions.stunned > 0.0 {
        let share = ease(conditions.stunned);
        let middle = feet + Vec3::Y * 0.5 * height;
        for i in 0..2 {
            let from = middle + spin(now * 9.0 + 3.0 * i as f32) * radius - Vec3::Y * 0.3 * height;
            let to = middle + spin(now * 7.0 + 2.0 + 3.0 * i as f32) * radius + Vec3::Y * 0.4 * height;
            canvas.line(
                Shape::Lightning,
                from,
                to,
                0.16,
                0.0,
                (now * 11.0).floor() * 0.17 + i as f32,
                SHOCK.at(share),
            );
        }
    }
    if conditions.is_eager {
        leap(body, show, canvas, realm);
    }
}

/// The spirit of the jaguar: a golden rush while the hero cannot be touched, and glowing claws until the next blow lands.
fn leap(body: Shown, show: &mut Show, canvas: &mut Canvas, realm: Option<&Realm>) {
    let Shown {
        place,
        height,
        velocity,
        conditions,
        ..
    } = body;
    let (feet, forward) = (place.translation, Vec3::from(place.forward()));
    let middle = feet + Vec3::Y * 0.5 * height;
    let side = forward.cross(Vec3::Y);
    if conditions.untouchable > 0.0 && velocity.with_y(0.0).length() > 12.0 {
        // The spirit itself runs beside the hero. What it leaves behind are only thin lines, because the player looks after them.
        let along = velocity.with_y(0.0).normalize();
        show.spray(2, |dice| Mote {
            shape: Shape::Streak,
            pose: Pose::Along(0.2),
            at: middle + dice.ball() * Vec3::new(0.7, 0.9, 0.7),
            velocity: along * dice.range(6.0, 13.0),
            drag: 4.0,
            lasts: dice.range(0.2, 0.4),
            size: Vec2::new(0.03, 0.1),
            ink: GOLD.at(0.5),
            ..default()
        });
        show.spray(1, |dice| Mote {
            shape: Shape::Puff,
            at: feet + dice.ball() * Vec3::new(0.4, 0.05, 0.4),
            velocity: along * 2.0,
            drag: 3.0,
            lasts: dice.range(0.25, 0.4),
            size: Vec2::splat(0.12),
            grows: 1.7,
            turn: dice.angle(),
            ink: EARTH.at(0.55),
            seed: dice.unit(),
            floor: feet.y,
            ..default()
        });
        return;
    }
    // Claws at both hands
    let beat = 0.75 + 0.25 * libm::sinf(canvas.now * 9.0);
    for hand in [-1.0, 1.0] {
        let at = feet + Vec3::Y * 0.52 * height + side * 0.38 * hand + forward * 0.22;
        canvas.facing(
            Shape::Claws,
            at,
            Vec2::new(0.17, 0.24),
            0.35 * hand,
            0.4,
            0.0,
            GOLD.at(1.2 * beat),
        );
        canvas.facing(Shape::Glow, at, Vec2::splat(0.34), 0.0, 0.0, 0.0, GOLD.at(0.35 * beat));
    }
    floor(
        canvas,
        realm,
        Shape::Ring,
        feet,
        0.75,
        0.0,
        0.5,
        0.2,
        GOLD.at(0.4 * beat),
    );
}

/// The light behind a blade, the arrow on the string, the power that gathers.
pub(crate) fn deed(body: Shown, hero: &Hero, act: &Act, show: &mut Show, canvas: &mut Canvas, realm: Option<&Realm>) {
    let Shown { place, height, .. } = body;
    let (feet, forward) = (place.translation, Vec3::from(place.forward()));
    match act.deed {
        Some(Deed::Attack(number)) => {
            let blow = weapon(hero.weapon()).blow(number);
            let (Some(slash), Form::Swing { reach, arc }) = (blow.slash, blow.form) else {
                return;
            };
            // It goes with the weapon in the hands of the hero, and it is right in front of him when the blow lands.
            let share = (act.share() - (Act::LANDS - 0.08)) / 0.5;
            if !(0.0..1.0).contains(&share) {
                return;
            }
            let size = reach + 0.55;
            let ink = Ink {
                light: slash.light,
                cover: 0.0,
            };
            let at = feet + Vec3::Y * 0.50 * height + forward * 0.1;
            let half = (0.5 * arc).to_radians().min(PI);
            let (right, ahead) = slash.plane(forward);
            let (right, ahead) = canvas.open(at, right, ahead);
            canvas.plane(Shape::Slash, at, right * size, ahead * size, share, half, ink);
            // The same light once more, thinner and softer, gives the blade some thickness.
            let lower = at - Vec3::Y * 0.07;
            canvas.plane(
                Shape::Slash,
                lower,
                right * size * 0.94,
                ahead * size * 0.94,
                share,
                half,
                ink.at(0.4),
            );
        }
        Some(Deed::Windup) => {
            let charge = act.share();
            let at = feet + Vec3::Y * 0.78 * height + forward * 0.5;
            let is_full = charge >= Charge::FULL;
            let blows = &weapon(hero.weapon()).blows;
            let has_arrow = |blow: &Blow| matches!(blow.form, Form::Shot { look, .. } if look != Look::Orb);
            let beat = if is_full {
                1.0 + 0.3 * libm::sinf(canvas.now * 22.0)
            } else {
                1.0
            };
            if blows.iter().any(has_arrow) {
                canvas.line(
                    Shape::Arrow,
                    at - forward * 0.5,
                    at + forward * 0.42,
                    0.07,
                    0.0,
                    0.0,
                    Ink::solid(1.0, 1.0, 1.0),
                );
            }
            let tip = at + forward * 0.4;
            canvas.facing(
                Shape::Glow,
                tip,
                Vec2::splat(0.12 + 0.32 * charge),
                0.0,
                0.0,
                0.0,
                GOLD.at(0.9 * charge * beat),
            );
            if is_full {
                canvas.facing(
                    Shape::Star,
                    tip,
                    Vec2::splat(0.6 * beat),
                    canvas.now * 0.7,
                    0.0,
                    0.0,
                    GOLD,
                );
            }
            show.spray(u32::from(!is_full), |dice| {
                let away = dice.ball() * 0.7;
                Mote {
                    at: tip + away,
                    velocity: -away * 3.6,
                    lasts: 0.26,
                    size: Vec2::splat(0.045),
                    ink: GOLD,
                    ..default()
                }
            });
        }
        Some(Deed::Cast(slot)) => {
            let share = act.share();
            let gather = (share / Act::LANDS).min(1.0);
            let gone = 1.0 - ((share - Act::LANDS) / 0.3).clamp(0.0, 1.0);
            let ink = Ink {
                light: power(hero.power(slot)).light,
                cover: 0.0,
            };
            let at = feet + Vec3::Y * 0.62 * height;
            canvas.facing(
                Shape::Glow,
                canvas.behind(at, 0.9),
                Vec2::splat(0.6 + 0.7 * gather),
                0.0,
                0.0,
                0.0,
                ink.at(0.5 * gather * gone),
            );
            floor(
                canvas,
                realm,
                Shape::Circle,
                feet,
                0.5 + 0.7 * gather,
                0.0,
                0.0,
                0.0,
                ink.at(0.8 * gather * gone),
            );
            show.spray(if gather < 1.0 { 2 } else { 0 }, |dice| {
                let away = dice.ball() * 1.3;
                Mote {
                    shape: Shape::Streak,
                    pose: Pose::Along(0.05),
                    at: at + away,
                    velocity: -away * 5.0,
                    lasts: 0.19,
                    size: Vec2::new(0.035, 0.08),
                    ink,
                    ..default()
                }
            });
        }
        _ => {}
    }
}

/// Every shot, between its places in the last two steps.
pub(crate) fn shot(shot: &Shot, overstep: f32, archer: Option<Vec3>, show: &mut Show, canvas: &mut Canvas) {
    let at = shot.before.lerp(shot.at, overstep);
    let along = shot.velocity.normalize_or(Vec3::NEG_Z);
    let flown = at.distance(shot.from);
    let Form::Shot { look, .. } = shot.blow.form else {
        return;
    };
    match look {
        Look::Orb => {
            canvas.facing(
                Shape::Orb,
                at,
                Vec2::splat(0.27),
                0.0,
                canvas.now.fract(),
                0.5,
                Ink {
                    light: Vec3::ONE,
                    cover: 0.9,
                },
            );
            canvas.facing(Shape::Glow, at, Vec2::splat(0.8), 0.0, 0.0, 0.0, WATER.at(0.6));
            canvas.line(
                Shape::Streak,
                at - along * flown.min(5.0),
                at,
                0.2,
                0.0,
                0.0,
                WATER.at(0.8),
            );
            show.spray(2, |dice| Mote {
                shape: Shape::Drop,
                pose: Pose::Along(0.03),
                at: at + dice.ball() * 0.14,
                velocity: along * 4.0 + dice.ball() * 1.6,
                weight: 9.0,
                lasts: dice.range(0.3, 0.55),
                size: Vec2::new(0.035, 0.06) * dice.range(0.7, 1.5),
                ink: Ink {
                    cover: 0.4,
                    ..WATER.at(0.6)
                },
                ..default()
            });
        }
        Look::Arrow | Look::Bolt => {
            let is_bolt = look == Look::Bolt;
            let trail = if is_bolt { STEEL } else { GOLD };
            canvas.line(
                Shape::Streak,
                at - along * flown.min(9.0 + 6.0 * shot.charge),
                at,
                0.08 + 0.10 * shot.charge,
                0.0,
                0.0,
                trail.at(1.0 + 0.5 * shot.charge),
            );
            canvas.facing(Shape::Glow, at, Vec2::splat(0.32), 0.0, 0.0, 0.0, trail.at(0.6));
            let seed = f32::from(u8::from(is_bolt));
            canvas.line(
                Shape::Arrow,
                at - along * flown.min(0.95),
                at + along * 0.05,
                0.085,
                0.0,
                seed,
                Ink::solid(1.0, 1.0, 1.0),
            );
            if shot.charge >= 1.0 {
                canvas.facing(
                    Shape::Star,
                    at,
                    Vec2::splat(0.7),
                    FRAC_PI_2 * canvas.now,
                    0.0,
                    0.0,
                    GOLD,
                );
                show.spirits(2, at - Vec3::Y * 0.6, 0.15, 0.6, &[GOLD]);
            }
            if let Some(archer) = archer.filter(|_| is_bolt) {
                rope(archer, at - along * 0.6, canvas);
            }
        }
    }
}

/// Whoever hangs on a rope is dragged over the ground.
pub(crate) fn dragged(middle: Vec3, show: &mut Show, realm: Option<&Realm>) {
    let foot = middle.with_y(realm.map_or(middle.y - 0.6, |realm| realm.solids.ground(middle.x, middle.z)));
    if middle.y - foot.y > 1.6 {
        return;
    }
    show.spray(1, |dice| Mote {
        shape: Shape::Puff,
        at: foot + dice.around() * 0.4,
        velocity: Vec3::Y * 0.3,
        lasts: dice.range(0.25, 0.45),
        size: Vec2::splat(dice.range(0.10, 0.17)),
        grows: 1.7,
        turn: dice.angle(),
        ink: EARTH.at(0.6),
        seed: dice.unit(),
        floor: foot.y,
        ..default()
    });
    show.leaves(1, foot + Vec3::Y * 0.1, 0.5, 1.6, foot.y);
}

/// From the hands of the hero, whose middle is at `from`, to the hook.
pub(crate) fn rope(from: Vec3, to: Vec3, canvas: &mut Canvas) {
    let ink = Ink::solid(0.62, 0.50, 0.30);
    canvas.line(Shape::Rope, from + Vec3::Y * 0.4, to, 0.035, 0.0, 0.0, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_enemy_has_no_second_sign_and_a_stunned_robot_has_lightning() {
        let place = Transform::from_xyz(0.0, 0.0, -5.0);
        let sprites = |is_robot, conditions: Conditions| {
            let (mut show, mut canvas) = (Show::default(), Canvas::default());
            let body = Shown {
                place: &place,
                radius: 0.5,
                height: 1.5,
                velocity: Vec3::ZERO,
                is_robot,
                conditions: &conditions,
            };
            super::conditions(body, &mut show, &mut canvas, None);
            let is_lightning = |sprite: &&_| -> bool {
                let [[.., shape], ..]: &[[f32; 4]; 4] = sprite;
                *shape == f32::from(Shape::Lightning as u8)
            };
            (canvas.sprites.len(), canvas.sprites.iter().filter(is_lightning).count())
        };
        let open = |stunned| Conditions {
            stunned,
            exposed: 1.0,
            ..default()
        };
        for is_robot in [false, true] {
            assert_eq!(sprites(is_robot, open(0.0)), (0, 0), "a robot: {is_robot}");
        }
        assert_eq!(sprites(true, open(1.0)).1, 2);
        assert_eq!(sprites(false, open(1.0)).1, 0);
    }
}
