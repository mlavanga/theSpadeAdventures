//! Leaves between the camera and the hero open around him, or nobody would see him behind a fern. The shader of the forest has to know in
//! every frame where he is. If that were in its material, the engine would have to prepare every mesh of the forest again. So it comes with
//! the camera: the engine reads the range of the midtones only if shadows, midtones and lights are graded apart, which this game never does.

use std::ops::Range;

use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use ts_contracts::{Figure, MainCamera};

/// The middle of what has to be seen of him, in metres above his soles.
const CHEST: f32 = 1.0;
/// `surface.wesl` of `ts_materials` knows these two as well: steps for a metre to the right per metre ahead, and the most of those metres.
const STEPS: f32 = 512.0;
const MOST: f32 = 2.0;
/// Closer than this he fills the picture anyway.
const NEAREST: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, follow);
}

/// Metres to the hero along the view, and then his place in the picture as one number: how many metres to the right he is per metre ahead,
/// in steps before the point, and how many upwards, behind it. No metres if he cannot be hidden.
fn sight(camera: &Transform, soles: Vec3) -> Range<f32> {
    let place = camera.rotation.inverse() * (soles + Vec3::Y * CHEST - camera.translation);
    let ahead = -place.z;
    if ahead < NEAREST {
        return 0.0..0.0;
    }
    let [right, up] = [place.x, place.y].map(|side| (side / ahead + MOST).clamp(0.0, 2.0 * MOST - 0.01));
    ahead..(right * STEPS).floor() + up / (2.0 * MOST)
}

fn follow(
    figures: Query<&Transform, With<Figure>>,
    mut cameras: Query<(&Transform, &mut ColorGrading), (With<MainCamera>, Without<Figure>)>,
) {
    for (camera, mut grading) in &mut cameras {
        let hero = figures.iter().next().map(|figure| figure.translation);
        grading.global.midtones_range = hero.map_or(0.0..0.0, |soles| sight(camera, soles));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the shader reads it: to the right and up, per metre ahead.
    fn read(sight: Range<f32>) -> (Vec2, f32) {
        let line = vec2(sight.end.floor() / 512.0, sight.end.fract() * 4.0) - 2.0;
        (line, sight.start)
    }

    #[test]
    fn the_shader_finds_the_hero_where_the_camera_sees_him() {
        let shader = include_str!("../../materials/src/surface.wesl");
        assert!(shader.contains("vec2(floor(hero.y) / 512.0, fract(hero.y) * 4.0) - 2.0"));
        let camera = Transform::from_xyz(3.0, 4.0, -7.0).looking_at(vec3(1.0, 1.5, -1.0), Vec3::Y);
        for soles in [vec3(1.0, 0.0, -1.0), vec3(2.2, 0.4, -1.5), vec3(-0.5, -1.0, 2.0)] {
            let (line, ahead) = read(sight(&camera, soles));
            let found = camera.transform_point(vec3(line.x * ahead, line.y * ahead, -ahead));
            assert!(
                found.distance(soles + Vec3::Y * CHEST) < 0.02,
                "{soles} is seen at {found}"
            );
        }
    }

    #[test]
    fn nothing_opens_for_somebody_who_is_not_ahead() {
        let camera = Transform::from_xyz(0.0, 1.0, 0.0).looking_to(Vec3::NEG_Z, Vec3::Y);
        assert_eq!(sight(&camera, vec3(0.0, 0.0, 3.0)), 0.0..0.0);
        assert!(sight(&camera, vec3(0.0, 0.0, -3.0)).start > 2.9);
    }
}
