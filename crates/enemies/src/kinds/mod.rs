//! The models and movements of all kinds, one file each. The next kind is one more file and one more line in each function.

mod drone;
mod spider;
mod troll;

use bevy::prelude::*;
use ts_contracts::Sound;
use ts_core::EnemyKind;

use crate::rig::{Model, Motion};
use crate::shape::Shape;
use crate::skin::Grain;

/// Something that flies through the air and stays on the ground for a while.
pub struct Thrown {
    /// 1 m in radius.
    pub shape: Shape,
    /// That of the body if there is none.
    pub material: Option<StandardMaterial>,
    /// Size in the air as a factor of the radius that hits.
    pub size: f32,
    /// What stays on the ground if it does not look like what flies, also 1 m in radius. A tenth of its height is seen.
    pub splash: Option<(Shape, StandardMaterial)>,
    /// Radius of what stays, in metres.
    pub trace: f32,
}

pub fn model(kind: EnemyKind) -> Model {
    match kind {
        EnemyKind::RagnoTessitore => spider::model(),
        EnemyKind::DroneSegatore => drone::model(),
        EnemyKind::TrollDiFango => troll::model(),
    }
}

pub fn motion(kind: EnemyKind) -> Box<dyn Motion> {
    match kind {
        EnemyKind::RagnoTessitore => Box::new(spider::Spider::default()),
        EnemyKind::DroneSegatore => Box::new(drone::Drone::default()),
        EnemyKind::TrollDiFango => Box::new(troll::Troll::default()),
    }
}

/// The surface of a kind.
pub fn grain(kind: EnemyKind) -> Grain {
    match kind {
        EnemyKind::RagnoTessitore => spider::grain(),
        EnemyKind::DroneSegatore => drone::grain(),
        EnemyKind::TrollDiFango => troll::grain(),
    }
}

/// How its eyes shine.
pub fn eyes(kind: EnemyKind) -> LinearRgba {
    match kind {
        EnemyKind::RagnoTessitore => LinearRgba::rgb(3.2, 0.75, 0.06),
        EnemyKind::DroneSegatore => LinearRgba::rgb(7.0, 0.35, 0.05),
        EnemyKind::TrollDiFango => LinearRgba::rgb(3.6, 1.7, 0.12),
    }
}

/// What it throws, if it throws anything.
pub fn thrown(kind: EnemyKind) -> Option<Thrown> {
    match kind {
        EnemyKind::RagnoTessitore => Some(Thrown {
            shape: spider::web(),
            material: Some(StandardMaterial {
                perceptual_roughness: 0.6,
                // Threads catch the light even in the shade.
                emissive: LinearRgba::rgb(0.06, 0.065, 0.06),
                cull_mode: None,
                double_sided: true,
                ..default()
            }),
            size: 1.5,
            splash: None,
            trace: 0.9,
        }),
        EnemyKind::DroneSegatore => None,
        EnemyKind::TrollDiFango => Some(Thrown {
            shape: troll::mud(),
            material: None,
            size: 1.0,
            splash: Some((
                troll::splash(),
                StandardMaterial {
                    // It lies flat under the open sky and must not mirror it.
                    perceptual_roughness: 0.95,
                    reflectance: 0.2,
                    ..default()
                },
            )),
            trace: 0.75,
        }),
    }
}

/// What it cries when it notices the hero and before it strikes.
pub fn voice(kind: EnemyKind) -> Sound {
    match kind {
        EnemyKind::RagnoTessitore => Sound::SpiderHiss,
        EnemyKind::DroneSegatore => Sound::DroneSaw,
        EnemyKind::TrollDiFango => Sound::TrollRoar,
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;
    use ts_ai::{Mood, species};

    use super::*;
    use crate::rig::Now;

    /// Lowest point of the skin that belongs to each bone, in the space of the body.
    fn lowest(model: &Model, bones: &[Transform]) -> Vec<f32> {
        let mesh = &model.mesh;
        let (
            Some(VertexAttributeValues::Float32x3(places)),
            Some(VertexAttributeValues::Uint16x4(holds)),
            Some(VertexAttributeValues::Float32x4(shares)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
        )
        else {
            panic!("no skin");
        };
        let moves: Vec<Mat4> = bones
            .iter()
            .zip(&model.bind)
            .map(|(bone, bind)| bone.to_matrix() * bind.to_matrix().inverse())
            .collect();
        let mut lowest = vec![f32::MAX; bones.len()];
        for ((place, hold), share) in places.iter().zip(holds).zip(shares) {
            let at: Vec3 = (0..4)
                .map(|i| share[i] * moves[usize::from(hold[i])].transform_point3(Vec3::from(*place)))
                .sum();
            let bone = usize::from(hold[0]);
            lowest[bone] = lowest[bone].min(at.y);
        }
        lowest
    }

    #[test]
    fn whoever_is_defeated_lies_on_the_ground() {
        let mut wrong = Vec::new();
        for kind in EnemyKind::ALL {
            let model = model(*kind);
            let mut motion = motion(*kind);
            let mut bones = model.bind.clone();
            for frame in 0..200 {
                let mut now = Now::calm(Transform::default(), frame as f32 / 60.0);
                now.mood = Mood::Reel;
                now.down = (frame >= 60).then(|| (frame - 60) as f32 / 60.0);
                motion.pose(&now, &mut bones);
            }
            let lowest = lowest(&model, &bones);
            println!("{kind:?}: {lowest:.2?}");
            let least = lowest.iter().copied().fold(f32::MAX, f32::min);
            if !(-0.12..0.03).contains(&least) {
                wrong.push(format!("{kind:?}: the lowest point is at {least:.2} m"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn every_kind_has_a_model_of_the_agreed_size() {
        for kind in EnemyKind::ALL {
            let model = model(*kind);
            let triangles = model.mesh.indices().map_or(0, |indices| indices.len() / 3);
            println!(
                "{kind:?}: {triangles} triangles, {} points",
                model.mesh.count_vertices()
            );
            assert!(
                (3_000..=8_000).contains(&triangles),
                "{kind:?} has {triangles} triangles"
            );
            // Every point is held by bones that exist, and wholly.
            let (Some(VertexAttributeValues::Uint16x4(bones)), Some(VertexAttributeValues::Float32x4(shares))) = (
                model.mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
                model.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
            ) else {
                panic!("{kind:?} has no bones");
            };
            assert!(
                bones.iter().flatten().all(|bone| usize::from(*bone) < model.bind.len()),
                "{kind:?}"
            );
            assert!(
                shares
                    .iter()
                    .all(|shares| (shares.iter().sum::<f32>() - 1.0).abs() < 1e-3),
                "{kind:?}"
            );
            for bone in &model.bind {
                assert!(bone.is_finite(), "{kind:?}");
            }
        }
    }

    #[test]
    fn no_movement_tears_a_body_apart() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            let bind = model(*kind).bind;
            let calm = [Mood::Guard, Mood::Chase, Mood::Recover, Mood::Retreat, Mood::Reel].map(|mood| (mood, None));
            let attacks = species.attacks.iter().enumerate().flat_map(|(i, attack)| {
                let i = i as u8;
                [Mood::Windup(i), Mood::Strike(i)].map(|mood| (mood, Some((i, attack))))
            });
            for (mood, attack) in calm.into_iter().chain(attacks) {
                for fate in 0..4 {
                    let (mut motion, mut bones) = (motion(*kind), bind.clone());
                    let mut place = Transform::from_xyz(30.0, 2.0, -7.0).with_rotation(Quat::from_rotation_y(2.0));
                    for frame in 0..120 {
                        let share = frame as f32 / 120.0;
                        let ahead = place.rotation * Vec3::NEG_Z * species.speed;
                        place.translation += ahead / 60.0;
                        let now = Now {
                            velocity: ahead,
                            is_grounded: fate != 3 && !species.flies(),
                            mood,
                            share,
                            attack,
                            hurt: 1.0 - share,
                            is_stunned: fate == 1,
                            down: (fate == 2).then_some(2.0 * share),
                            ..Now::calm(place, share)
                        };
                        motion.pose(&now, &mut bones);
                        for (i, bone) in bones.iter().enumerate() {
                            let is_sound =
                                bone.is_finite() && bone.rotation.is_normalized() && bone.translation.length() < 5.0;
                            assert!(
                                is_sound,
                                "{kind:?} {mood:?} fate {fate} frame {frame}: bone {i} is {bone:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// How long the loading screen has to wait. Only for looking at: `cargo test -- --ignored --nocapture cost`.
    #[test]
    #[ignore = "prints a time, proves nothing"]
    fn cost_of_making_the_models() {
        for kind in EnemyKind::ALL {
            let start = std::time::Instant::now();
            let model = model(*kind);
            let made = start.elapsed().as_secs_f32();
            let _ = model.mesh.with_generated_skinned_mesh_bounds();
            let bounds = start.elapsed().as_secs_f32();
            let mut painting = crate::skin::Painting::new(grain(*kind));
            while painting.go_on() < 1.0 {}
            let done = start.elapsed().as_secs_f32();
            println!(
                "{kind:?}: model {made:.2} s, bounds {:.2} s, textures {:.2} s",
                bounds - made,
                done - bounds
            );
        }
    }
}
