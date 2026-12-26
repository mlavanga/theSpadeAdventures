//! What the reviewer of E14 has found in the fight with a lord.

use ts_collision::Mover;

use super::*;

const LORD: Shape = Shape {
    radius: 1.3,
    height: 4.6,
    ..Shape::HERO
};

/// The player looks around by hand, and one of the pillars of the arena comes between hero and camera. The lord is far away and hides
/// nothing. `Rig::is_patient` compared the rest that was left with `follow.rest`. In such a fight it begins at `lord.rest`, so the hand always
/// counted as resting, and the camera jumped to the hero at once instead of waiting for `follow.glimpse`.
#[test]
fn turned_by_hand_beside_a_pillar_it_does_not_jump_in_a_fight_with_a_lord() {
    let jumps = |far: f32, is_calm: bool, lord: Option<(Vec3, Vec3)>| {
        let (mut jumps, mut worst) = (0, 0.0_f32);
        for rate in [0.6, 1.0, 1.4, 1.8, 2.2, 2.6, 3.0] {
            let hero = Seen {
                lord,
                ..standing(Vec3::ZERO)
            };
            let mut shot = Shot::new(plain(vec![trunk(0.0, far, 0.7)], vec![]), &hero);
            // It begins on the other side of the hero, as far away as in the fight.
            (shot.is_calm, shot.rig.yaw) = (is_calm, PI);
            let zoom = if lord.is_none() { shot.tuning.lord.farther } else { 1.0 };
            shot.step(&hero, &FrameInput { zoom, ..default() });
            let mut last = shot.rest(&hero, 1.0).translation;
            let turn = FrameInput {
                orbit: Vec2::X * rate * STEP_SECONDS,
                ..default()
            };
            for _ in 0..(2.0 * TAU / rate / STEP_SECONDS) as u32 {
                let eye = shot.step(&hero, &turn).translation;
                jumps += u32::from(eye.distance(last) > 0.5);
                worst = worst.max(eye.distance(last));
                last = eye;
            }
        }
        (jumps, worst)
    };
    let mut bad = vec![];
    for is_calm in [false, true] {
        for far in [2.5, 3.5, 4.5, 5.5] {
            let (nobody, worst) = jumps(far, is_calm, None);
            assert_eq!(nobody, 0, "without a lord, {far} m: {worst:.1} m at most");
            let (jumps, worst) = jumps(far, is_calm, Some((Vec3::NEG_Z * 60.0, Vec3::ZERO)));
            if jumps > 0 {
                bad.push(format!(
                    "calm {is_calm}, pillar {far} m away: {jumps} jumps in 14 turns, {worst:.1} m at most"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "without a lord there are none: {bad:#?}");
}

/// He has turned the view away from the lord and runs. A blow, a sip or a loose thumb stops him for a fifth of a second. The camera swung back
/// to the lord then, and the same key led him there.
#[test]
fn whoever_halts_for_a_moment_on_his_flight_is_not_led_back_to_the_lord() {
    const HALT: f32 = 0.2;
    let flight = |near: f32, lord_counts: bool| {
        let (mut nearby, mut mover) = (Nearby::default(), Mover::at(Shape::HERO, Vec3::ZERO));
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let (mut lord, mut eye) = (Vec3::NEG_Z * near, shot.rest(&hero, 1.0));
        for step in 0..60 * 6 {
            let time = step as f32 * STEP_SECONDS;
            let apart = (mover.feet - lord).with_y(0.0);
            let speed = apart.normalize() * if apart.length() > 3.0 { 4.5 } else { 0.0 };
            lord += speed * STEP_SECONDS;
            let ahead = eye.forward().with_y(0.0).normalize();
            let is_halting = (1.4..1.4 + HALT).contains(&time);
            let way = if is_halting { Vec3::ZERO } else { ahead * 6.0 };
            mover.walk(&shot.solids, &mut nearby, way);
            hero = standing(mover.feet);
            hero.velocity = mover.velocity;
            hero.lord = lord_counts.then_some((lord, speed));
            shot.rig.foes = vec![Foe {
                velocity: speed - mover.velocity,
                ..foe(LORD, lord)
            }];
            // Half a turn in 0.4 seconds while he runs
            let orbit = if time < 0.4 { PI / 0.4 * STEP_SECONDS } else { 0.0 };
            let input = FrameInput {
                orbit: Vec2::X * orbit,
                ..default()
            };
            eye = shot.step(&hero, &input);
        }
        mover.feet.distance(lord)
    };
    for near in [4.0, 6.0, 8.0] {
        let (nobody, lord) = (flight(near, false), flight(near, true));
        println!("from {near} m: {nobody:.1} m away if the camera does not know the lord, {lord:.1} m if it does");
        assert!(
            lord > 6.0,
            "from {near} m: {lord:.1} m from the lord after a flight of six seconds, {nobody:.1} m if the camera does not know him"
        );
    }
}
