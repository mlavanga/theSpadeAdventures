//! The bodies and movements of all kinds, one file each. The next kind is one more file, one more line in each function and in [`BODIES`], and
//! one more `assets/enemies/<key>.body`, which `--example bake` writes.

mod drill;
mod drone;
mod jaguar;
mod roots;
mod spider;
mod troll;
mod troll_frame;

use bevy::prelude::*;
use ts_core::EnemyKind;

use crate::rig::{Model, Motion};
use crate::skin::Grain;

/// How something looks that flies through the air and stays on the ground for a while. Its shapes are in the file of the body.
pub struct Thrown {
    /// That of the body if there is none.
    pub material: Option<StandardMaterial>,
    /// Size in the air as a factor of the radius that hits.
    pub size: f32,
    /// What stays on the ground, if it does not look like what flies.
    pub splash: Option<StandardMaterial>,
    /// Radius of what stays, in metres.
    pub trace: f32,
}

/// The kinds that have a body of their own. The others would wear that of their elder, but nobody sends them.
pub const BODIES: [EnemyKind; 6] = [
    EnemyKind::RagnoTessitore,
    EnemyKind::DroneSegatore,
    EnemyKind::TrollDiFango,
    EnemyKind::GiaguaroDOmbra,
    EnemyKind::SentinellaTrivella,
    EnemyKind::TrollDelleRadici,
];

/// The kinds whose body is there. Nobody else is sent to the player.
#[derive(Resource)]
pub struct Ready(pub Vec<EnemyKind>);

impl Default for Ready {
    /// Rules without pictures need no files.
    fn default() -> Self {
        Self(BODIES.to_vec())
    }
}

/// The file of a body, in the folder with everything that the game loads.
pub fn file(kind: EnemyKind) -> String {
    format!("enemies/{}.body", kind.key())
}

/// The body as the code makes it, if this kind has one of its own. The game never asks for it but reads the file, and so the browser does not
/// have to load the code: only `--example bake` and the tests call this.
pub fn model(kind: EnemyKind) -> Option<Model> {
    match kind {
        EnemyKind::RagnoTessitore => Some(spider::model()),
        EnemyKind::DroneSegatore => Some(drone::model()),
        EnemyKind::TrollDiFango => Some(troll::model()),
        EnemyKind::GiaguaroDOmbra => Some(jaguar::model()),
        EnemyKind::SentinellaTrivella => Some(drill::model()),
        EnemyKind::TrollDelleRadici => Some(roots::model()),
        _ => None,
    }
}

/// The movements of a kind, or of its elder as long as it has none of its own. The same holds for what follows.
pub fn motion(kind: EnemyKind) -> Box<dyn Motion> {
    match kind {
        EnemyKind::RagnoTessitore => Box::new(spider::Spider::default()),
        EnemyKind::DroneSegatore => Box::new(drone::Drone::default()),
        EnemyKind::TrollDiFango => Box::new(troll::Troll::default()),
        EnemyKind::GiaguaroDOmbra => Box::new(jaguar::Jaguar::default()),
        EnemyKind::SentinellaTrivella => Box::new(drill::Drill::default()),
        EnemyKind::TrollDelleRadici => Box::new(roots::Roots::default()),
        _ => motion(kind.elder()),
    }
}

/// How its eyes shine.
pub fn eyes(kind: EnemyKind) -> LinearRgba {
    match kind {
        EnemyKind::RagnoTessitore => LinearRgba::rgb(3.2, 0.75, 0.06),
        EnemyKind::DroneSegatore => LinearRgba::rgb(7.0, 0.35, 0.05),
        EnemyKind::TrollDiFango => LinearRgba::rgb(3.6, 1.7, 0.12),
        EnemyKind::GiaguaroDOmbra => LinearRgba::rgb(0.10, 3.0, 2.5),
        EnemyKind::TrollDelleRadici => LinearRgba::rgb(3.8, 0.95, 0.03),
        _ => eyes(kind.elder()),
    }
}

/// How the things look that it throws. Whether it throws anything stands in its file.
pub fn thrown(kind: EnemyKind) -> Thrown {
    match kind {
        EnemyKind::RagnoTessitore => Thrown {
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
        },
        EnemyKind::TrollDiFango => Thrown {
            material: None,
            size: 1.0,
            splash: Some(StandardMaterial {
                // It lies flat under the open sky and must not mirror it.
                perceptual_roughness: 0.95,
                reflectance: 0.2,
                // Like the web: so both share a pipeline, which is there when the first lump falls.
                cull_mode: None,
                ..default()
            }),
            trace: 0.75,
        },
        _ => Thrown {
            material: None,
            size: 1.0,
            splash: None,
            trace: 1.0,
        },
    }
}

/// The painted surface of a whole family, named by its eldest kind.
pub fn grain(elder: EnemyKind) -> Grain {
    match elder {
        EnemyKind::DroneSegatore => drone::grain(),
        EnemyKind::TrollDiFango => troll::grain(),
        _ => spider::grain(),
    }
}

#[cfg(test)]
mod tests {
    use ts_ai::{Form, Mood, species};

    use super::*;
    use crate::rig::Now;
    use crate::shape::Hold;

    fn body(kind: EnemyKind) -> Model {
        model(kind).unwrap_or_else(|| panic!("{kind:?} has no body of its own"))
    }

    /// Lowest point of the skin that belongs to each bone, in the space of the body.
    fn lowest(model: &Model, bones: &[Transform]) -> Vec<f32> {
        let moves: Vec<Mat4> = bones
            .iter()
            .zip(&model.bind)
            .map(|(bone, bind)| bone.to_matrix() * bind.to_matrix().inverse())
            .collect();
        let mut lowest = vec![f32::MAX; bones.len()];
        for point in &model.shape.points {
            let Hold { bones, shares } = point.hold;
            let at: Vec3 = (0..4)
                .map(|i| shares[i] * moves[usize::from(bones[i])].transform_point3(point.at))
                .sum();
            let bone = usize::from(bones[0]);
            lowest[bone] = lowest[bone].min(at.y);
        }
        lowest
    }

    #[test]
    fn whoever_is_defeated_lies_on_the_ground() {
        let mut wrong = Vec::new();
        for kind in &BODIES {
            let model = body(*kind);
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
        for kind in &BODIES {
            let Model { shape, bind, .. } = body(*kind);
            let triangles = shape.triangles.len();
            println!("{kind:?}: {triangles} triangles, {} points", shape.points.len());
            assert!(
                (3_000..=8_000).contains(&triangles),
                "{kind:?} has {triangles} triangles"
            );
            // Every point is held by bones that exist, and wholly.
            for Hold { bones, shares } in shape.points.iter().map(|point| point.hold) {
                assert!(bones.iter().all(|bone| usize::from(*bone) < bind.len()), "{kind:?}");
                assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{kind:?}");
            }
            assert!(bind.iter().all(Transform::is_finite), "{kind:?}");
        }
    }

    #[test]
    fn whoever_throws_has_something_to_throw() {
        for kind in &BODIES {
            let attacks = &species(*kind).attacks;
            let throws = attacks.iter().any(|attack| matches!(attack.form, Form::Throw { .. }));
            assert_eq!(body(*kind).missile.is_some(), throws, "{kind:?}");
        }
    }

    #[test]
    fn no_movement_tears_a_body_apart() {
        for kind in &BODIES {
            let species = species(*kind);
            let bind = body(*kind).bind;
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

    /// What the loading screen waits for, with the file and without it. Only for looking at: `cargo test -- --ignored --nocapture cost`.
    #[test]
    #[ignore = "prints a time, proves nothing"]
    fn cost_of_making_the_models() {
        for kind in &BODIES {
            let path = format!("{}/../../assets/{}", env!("CARGO_MANIFEST_DIR"), file(*kind));
            let clock = std::time::Instant::now();
            let mut last = 0.0;
            let mut lap = || {
                let now = clock.elapsed().as_secs_f32() * 1e3;
                now - std::mem::replace(&mut last, now)
            };
            let bytes = std::fs::read(&path).expect("bake it first");
            let body = crate::body::Baked::read(&bytes).expect("a sound file");
            let read = lap();
            let model = super::tests::body(*kind);
            let made = lap();
            let mut painting = crate::skin::Painting::new(grain(*kind));
            while painting.go_on() < 1.0 {}
            println!(
                "{kind:?}: {} bytes, {} bones, {} points; file {read:.1} ms, code {made:.0} ms, surface {:.0} ms",
                bytes.len(),
                body.bind.len(),
                model.shape.points.len(),
                lap()
            );
        }
    }
}
