//! The gleam that begins with every warning and flares up right before the blow. The pose says the same, but in the shade of the
//! forest and from afar a player sees the light first: now is the moment to dodge.

use std::f32::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use ts_ai::Mood;

/// Share of the warning after which it flares up.
const FLARE: f32 = 0.72;
/// Radius as a share of the distance to the camera, so that it is seen from everywhere, and its limits in metres.
const SPREAD: f32 = 0.055;
const SIZES: (f32, f32) = (0.22, 0.85);
/// So much farther from the middle of the body than the eyes, in metres: before the head, also when it looks to the side.
const BEFORE: f32 = 0.35;
/// Seen from behind it stands behind the back, so far from the middle as a multiple of the radius of the body: outside its longest part.
const BACK: f32 = 3.2;

/// A star of four long and four short rays, 1 m in radius. It is bright in the middle and black at the tips, which adds nothing.
pub fn mesh() -> Mesh {
    const RAYS: u32 = 8;
    let at = |step: u32, radius: f32| {
        let turn = PI * step as f32 / RAYS as f32;
        [radius * turn.sin(), radius * turn.cos(), 0.0]
    };
    let (mut places, mut colors, mut corners) = (vec![[0.0; 3]], vec![[1.0; 4]], Vec::new());
    for step in 0..2 * RAYS {
        // Tips on the even steps, the corners between them on the odd ones.
        let (radius, light) = match step % 4 {
            0 => (1.0, 0.0),
            2 => (0.42, 0.0),
            _ => (0.13, 0.35),
        };
        places.push(at(step, radius));
        colors.push([light, light, light, 1.0]);
        corners.extend([0, step + 1, (step + 1) % (2 * RAYS) + 1]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; places.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(corners))
}

pub fn material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgb(5.0, 2.3, 0.55),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        // It shines through the mist.
        fog_enabled: false,
        ..default()
    }
}

/// Where the gleam of an enemy is seen by a camera, in the space of the body like `eyes`, or `None` if it does not shine. `radius`: of the
/// body. `share`: how much of the warning is over.
///
/// It lies on the line from the camera to the eyes, and the body never covers it: an enemy that attacks from between the camera and the
/// hero warns as clearly as any other.
pub fn place(
    eyes: Vec3,
    radius: f32,
    mood: Mood,
    share: f32,
    body: &Transform,
    camera: &Transform,
) -> Option<Transform> {
    let Mood::Windup(_) = mood else { return None };
    let eyes = body.transform_point(eyes);
    let way = camera.translation - eyes;
    let far = way.length();
    let way = way / far.max(0.01);
    // Out of a ball around the middle of the body at the height of the eyes. From the front that is right before the eyes.
    let from = eyes - Vec3::new(body.translation.x, eyes.y, body.translation.z);
    let along = from.dot(way);
    let ball = from.length().max(BACK * radius * smooth(-along)) + BEFORE;
    let out = (along * along + ball * ball - from.length_squared()).sqrt() - along;
    let out = out.min(0.75 * far);
    let far = far - out;
    // It grows slowly at first. The flare lasts until the blow begins.
    let flare = ((share - FLARE) / (1.0 - FLARE)).clamp(0.0, 1.0);
    let size = (SPREAD * far).clamp(SIZES.0, SIZES.1) * (0.35 * (share / 0.2).min(1.0) + 1.0 * flare.sqrt());
    let at = eyes + way * out;
    let back = body.rotation.inverse();
    Some(Transform {
        translation: back * (at - body.translation),
        rotation: back * camera.rotation * Quat::from_rotation_z(0.5 * share),
        scale: Vec3::splat(size.max(1e-3)),
    })
}

/// From 0 to 1 while an enemy turns its back to the camera. `turned`: metres by which the eyes are farther from the camera than the middle
/// of the body.
fn smooth(turned: f32) -> f32 {
    let share = (turned / 0.3 + 0.5).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_is_seen_from_afar_and_tells_the_moment_of_the_blow() {
        let body = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        let eyes = vec3(0.0, 0.7, -0.7);
        for far in [4.0, 12.0, 20.0] {
            let camera = body.translation + body.forward() * far + Vec3::Y * 2.0;
            let camera = Transform::from_translation(camera).looking_at(body.translation, Vec3::Y);
            let shown = |share: f32| {
                let place = place(eyes, 0.55, Mood::Windup(0), share, &body, &camera);
                body * place.unwrap_or_else(|| panic!("no warning"))
            };
            let (early, late) = (shown(0.3), shown(0.98));
            assert!(late.scale.x > 2.5 * early.scale.x, "no flare");
            // Radius on a picture of 720 lines with a view of 60 degrees.
            let distance = late.translation.distance(camera.translation);
            let lines = 360.0 * late.scale.x / (30.0_f32.to_radians().tan() * distance);
            assert!((20.0..90.0).contains(&lines), "{lines:.0} lines from {far} m");
            // It looks at the player and stands before the eyes.
            assert!(late.forward().dot(*camera.forward()) > 0.999);
            let eyes = body.transform_point(eyes);
            assert!(late.translation.distance(eyes) < 0.4 && distance < eyes.distance(camera.translation) - 0.3);
        }
        // From every side it is outside the body, and in the picture always right at the eyes.
        for step in 0..72 {
            let around = Quat::from_rotation_y(PI * step as f32 / 36.0) * vec3(0.0, 2.2, 5.0);
            let camera = Transform::from_translation(body.translation + around).looking_at(body.translation, Vec3::Y);
            let star =
                body * place(eyes, 0.55, Mood::Windup(0), 0.9, &body, &camera).unwrap_or_else(|| panic!("no warning"));
            let from = star.translation - body.translation;
            let is_behind = around.dot(*body.forward()) < -3.0;
            assert!(
                from.length() > if is_behind { 1.9 } else { 1.05 },
                "inside the body at step {step}: {from}"
            );
            let [seen, eyes] =
                [star.translation, body.transform_point(eyes)].map(|at| (at - camera.translation).normalize());
            assert!(seen.dot(eyes) > 0.99999, "beside the eyes at step {step}");
        }
        for mood in [Mood::Chase, Mood::Strike(0), Mood::Reel] {
            assert_eq!(place(eyes, 0.55, mood, 0.5, &body, &Transform::default()), None);
        }
    }
}
