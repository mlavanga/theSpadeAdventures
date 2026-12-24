//! Do wet things shine more than dry ones? `cargo run -p ts_materials --example review_wet` (from the review of M2)
//!
//! Every solid surface is drawn without its own colour and without the moss on it, so that one sees only what it mirrors: the sun as a highlight,
//! the haze and the roof of leaves. Dry (alpha 255) and wet (alpha 0), towards the sun, across and away from it, in an open place and under a
//! closed roof. It is an error if a surface mirrors less light when it is wet, or if its highlights are weaker, in any of the six.

#[expect(dead_code, reason = "the other examples need more of it")]
mod common;

use std::process::ExitCode;

use bevy::light::NotShadowCaster;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::shader::{Shader, Source};
use ts_contracts::{MainCamera, Surface};
use ts_quality::graphics;

use common::{Corner, Piece, take};

fn main() -> ExitCode {
    let (mut stage, _) = common::stage();
    blacken(stage.world());
    let light = &graphics().light;
    let mut dull = Vec::new();
    println!("mirrored light, in thousandths of white: mean and the brightest hundredth");
    for surface in [
        Surface::Ground,
        Surface::Bark,
        Surface::Planks,
        Surface::Stone,
        Surface::Metal,
    ] {
        let mut sums = [0.0; 2];
        for (roof, foot) in [("open", common::glade()), ("closed", common::thicket())] {
            for (looking, turn) in [("to the sun", 0.3), ("across", 1.6), ("from the sun", 2.9)] {
                let ahead = Quat::from_rotation_y(turn) * Vec3::from(light.to_sun).with_y(0.0).normalize();
                let [dry, wet] = [255, 0].map(|alpha| {
                    lay(stage.world(), foot, surface, ahead, alpha);
                    weigh(&take(&mut stage))
                });
                sums = [sums[0] + dry[0], sums[1] + wet[0]];
                let is_dull = wet[0] < dry[0] || wet[1] < dry[1];
                println!(
                    "{surface:?}, roof {roof}, {looking}: dry {:.1} and {:.1}, wet {:.1} and {:.1}{}",
                    dry[0],
                    dry[1],
                    wet[0],
                    wet[1],
                    if is_dull { "   WRONG" } else { "" }
                );
                if is_dull {
                    dull.push(format!("{surface:?}, roof {roof}, {looking}"));
                }
            }
        }
        println!("{surface:?}: wet mirrors {:.2} times as much as dry", sums[1] / sums[0]);
    }
    if dull.is_empty() {
        ExitCode::SUCCESS
    } else {
        println!("duller when wet: {}", dull.join("; "));
        ExitCode::FAILURE
    }
}

/// Everything that a surface throws back without mirroring it is left out: its colour and the colour of moss.
fn blacken(world: &mut World) {
    let mut shaders = world.resource_mut::<Assets<Shader>>();
    let forest = shaders
        .iter()
        .find(|(_, shader)| shader.path.ends_with("surface.wesl"))
        .map(|(id, _)| id);
    let Some(mut shader) = forest.and_then(|id| shaders.get_mut(id)) else {
        panic!("the shader of the forest is not loaded");
    };
    let own = "var color = mix(varied * in.tint.rgb, green, moss * 0.92);";
    assert!(shader.source.as_str().contains(own), "the shader has changed: {own}");
    let black = shader
        .source
        .as_str()
        .replace(own, &format!("{own}\n    color = vec3(0.0);"));
    shader.source = Source::Wesl(black.into());
}

/// A piece of the surface, 24 m wide, seen from the camera of the game: bark as a wall, everything else as a floor. Without haze.
fn lay(world: &mut World, foot: Vec3, surface: Surface, ahead: Vec3, alpha: u8) {
    common::clear(world);
    let right = ahead.cross(Vec3::Y);
    let (up, normal, middle) = if surface == Surface::Bark {
        (Vec3::Y * 12.0, -ahead, foot)
    } else {
        (ahead * 12.0, Vec3::Y, foot)
    };
    let corners: Vec<Corner> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| {
            let at = middle + right * (12.0 * x) + up * y;
            (at, normal, vec2(x, -y) * 12.0 / 3.5, [0, 0, 0, alpha])
        })
        .to_vec();
    let mesh = common::mesh(&corners, vec![0, 1, 2, 0, 2, 3]);
    let mesh = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(mesh));
    world.spawn((Piece, surface, mesh, NotShadowCaster));
    let eye = foot - ahead * 5.3 + Vec3::Y * 3.1;
    let mut cameras = world.query_filtered::<(&mut Transform, &mut DistanceFog), With<MainCamera>>();
    for (mut place, mut fog) in cameras.iter_mut(world) {
        *place = Transform::from_translation(eye).looking_at(foot + Vec3::Y * 1.5, Vec3::Y);
        fog.falloff = FogFalloff::ExponentialSquared { density: 0.001 };
    }
}

/// Mean and brightest hundredth of the lower half of the picture, in thousandths of white, in linear light.
fn weigh(picture: &[[f32; 3]]) -> [f32; 2] {
    let mut all = common::light(&picture[picture.len() / 2..]);
    let mean = all.iter().sum::<f32>() / all.len() as f32;
    all.sort_by(f32::total_cmp);
    [1000.0 * mean, 1000.0 * all[all.len() * 99 / 100]]
}
