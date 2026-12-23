//! Directions of blows and shots.

use glam::Vec3;

/// The same direction on the level, with length 1, or zero if it points straight up or down.
pub fn flat(direction: Vec3) -> Vec3 {
    Vec3::new(direction.x, 0.0, direction.z).normalize_or_zero()
}

/// Whether something in the direction `to` lies within an `arc` of so many degrees around `forward`, seen from above.
pub fn faces(forward: Vec3, to: Vec3, arc: f32) -> bool {
    let to = flat(to);
    to == Vec3::ZERO || arc >= 360.0 || flat(forward).dot(to) >= libm::cosf((0.5 * arc).to_radians())
}

/// Turns a velocity towards a direction by at most `most` radians, for small angles. Its length stays the same.
pub fn steer(velocity: Vec3, towards: Vec3, most: f32) -> Vec3 {
    let (speed, wanted) = (velocity.length(), towards.normalize_or_zero());
    if speed == 0.0 || wanted == Vec3::ZERO {
        return velocity;
    }
    let ahead = velocity / speed;
    (ahead + (wanted - ahead).clamp_length_max(most)).normalize_or(ahead) * speed
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn an_arc_opens_to_both_sides() {
        let at = |degrees: f32| Vec3::new(degrees.to_radians().sin(), 0.4, degrees.to_radians().cos()) * 3.0;
        for (degrees, is_inside) in [
            (0.0, true),
            (44.0, true),
            (-44.0, true),
            (46.0, false),
            (-46.0, false),
            (180.0, false),
        ] {
            assert_eq!(faces(Vec3::Z, at(degrees), 90.0), is_inside, "{degrees}");
            assert!(faces(Vec3::Z, at(degrees), 360.0));
        }
        assert!(faces(Vec3::Z, Vec3::Y, 90.0), "somebody right above is in reach");
    }

    proptest! {
        #[test]
        fn a_shot_keeps_its_speed_and_comes_closer_to_its_direction(
            velocity in prop::array::uniform3(-40.0f32..40.0),
            towards in prop::array::uniform3(-10.0f32..10.0),
        ) {
            let (velocity, towards) = (Vec3::from(velocity), Vec3::from(towards));
            prop_assume!(velocity.length() > 1.0 && towards.length() > 0.1);
            let turned = steer(velocity, towards, 0.05);
            prop_assert!((turned.length() - velocity.length()).abs() < 1e-3 * velocity.length());
            let (before, after) = (velocity.angle_between(towards), turned.angle_between(towards));
            prop_assert!(after <= before + 1e-3, "{before} to {after}");
            prop_assert!(turned.angle_between(velocity) <= 0.052);
        }
    }
}
