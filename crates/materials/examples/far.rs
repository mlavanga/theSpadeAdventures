//! Does anybody see where the simpler shader of the distance begins? `cargo run -p ts_materials --example far`
//!
//! It draws a wall and a piece of ground of every solid surface, dry and wet, before and behind that place, in both shaders, and says by how
//! many percent the pictures differ, without a window. Then it counts the shader programs that were made after loading. More than 3 % or one
//! program is an error. The pictures at a reach of 1 are saved in `artifacts/full/M1/far`.

#[expect(dead_code, reason = "the other examples need more of it")]
mod common;

use std::process::ExitCode;

use bevy::camera::visibility::RenderLayers;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use ts_contracts::{Coarse, MainCamera, SHADE_LAYER, Surface};
use ts_quality::graphics;

use common::{Piece, marks, take};

/// Metres at a reach of 1 where the meshes of the distance begin: the first level in `assets/data/world.ron`.
const BEGINS: f32 = 16.0;
/// Percent by which pictures may differ.
const MOST: f32 = 3.0;
/// Metres from the eye to the ground.
const HIGH: f32 = 2.0;

fn main() -> ExitCode {
    let (mut stage, programs) = common::stage();
    let loaded = programs.count();

    println!("percent by which the simpler shader differs, and the way from just before the place to just behind it");
    println!("surface   reach   nearby, on average   before it   behind it   on the way");
    let mut worst = 0.0_f32;
    for surface in [
        Surface::Bark,
        Surface::Ground,
        Surface::Planks,
        Surface::Stone,
        Surface::Metal,
    ] {
        for (reach, is_wet) in [(0.5, false), (1.0, false), (2.0, false), (1.0, true)] {
            let mut look = |share: f32, is_far: bool| {
                set_up(stage.world(), (surface, is_wet), reach, share * BEGINS * reach, is_far);
                let seen = take(&mut stage);
                if reach == 1.0 && !is_wet && share > 0.9 {
                    let shader = if is_far { "far" } else { "near" };
                    stage.picture(format!("artifacts/full/M1/far/{surface:?}-{share}-{shader}.png"));
                }
                seen
            };
            // Nearby the marks are still there, but without them it must not get darker, brighter or greener.
            let nearby = tone(&look(0.65, false), &look(0.65, true));
            let (before, behind) = (
                [look(0.95, false), look(0.95, true)],
                [look(1.05, false), look(1.05, true)],
            );
            let row = [
                nearby,
                marks(&before[0], &before[1]),
                marks(&behind[0], &behind[1]),
                tone(&before[0], &behind[1]),
            ];
            let name = format!("{surface:?}{}", if is_wet { ", wet" } else { "" });
            println!(
                "{name:11} {reach:3.1} {:20.2} {:11.2} {:11.2} {:12.2}",
                row[0], row[1], row[2], row[3]
            );
            worst = row.into_iter().fold(worst, f32::max);
        }
    }
    let made = programs.count() - loaded;
    println!("at most {worst:.2} %, {made} shader programs made after loading, {loaded} before");
    if worst < MOST && made == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// A wall and beside it a piece of ground, both so many metres before the camera, in the sun, with the shade of a fence that only the sun sees.
fn set_up(world: &mut World, (surface, is_wet): (Surface, bool), reach: f32, away: f32, is_far: bool) {
    common::clear(world);
    let graphics = graphics();
    let (light, step) = (&graphics.light, graphics.at(reach));
    let to_sun = Vec3::from(light.to_sun);
    let foot = common::glade();
    // The camera has the sun behind it.
    let (back, right) = (to_sun.with_y(0.0).normalize(), Vec3::Y.cross(to_sun).normalize());
    let mut cameras = world.query_filtered::<(&mut Transform, &mut DistanceFog), With<MainCamera>>();
    for (mut place, mut fog) in cameras.iter_mut(world) {
        *place = Transform::from_translation(foot + back * away + Vec3::Y * HIGH).looking_to(-back, Vec3::Y);
        fog.falloff = FogFalloff::ExponentialSquared {
            density: 1.0 / light.clear_at(reach),
        };
    }
    world.insert_resource(DirectionalLightShadowMap {
        size: step.shadow_size as usize,
    });
    let cascade = CascadeShadowConfigBuilder {
        num_cascades: 1,
        maximum_distance: step.shadow_reach,
        ..default()
    };
    let mut suns = world.query_filtered::<Entity, With<DirectionalLight>>();
    if let Ok(sun) = suns.single(world) {
        world.entity_mut(sun).insert(cascade.build());
    }
    // Always the same piece of the surface. It is small enough to lie before that place or behind it as a whole.
    let size = 0.13 * BEGINS * reach;
    let wall = card(foot + (right * 1.1 + Vec3::Y) * size, right * size, Vec3::Y * size);
    let ground = card(foot - right * (1.1 * size), right * size, -back * (0.3 * size));
    let pickets = (-3..=3).map(|i| {
        let place = foot + right * (i as f32 * 0.7 * size) + to_sun * (2.0 * size);
        card(place, right * (0.05 * size), Vec3::Y * (3.0 * size))
    });
    let dry = if is_wet { 0 } else { 255 };
    let (seen, fence) = (mesh([wall, ground], dry), mesh(pickets, dry));
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    let [seen, fence] = [seen, fence].map(|mesh| Mesh3d(meshes.add(mesh)));
    let pieces = [
        world.spawn((Piece, surface, seen, NotShadowCaster)).id(),
        world
            .spawn((Piece, surface, fence, RenderLayers::layer(SHADE_LAYER)))
            .id(),
    ];
    for piece in pieces.into_iter().filter(|_| is_far) {
        world.entity_mut(piece).insert(Coarse);
    }
}

/// The middle of a card, and the ways from there to its right and upper edge.
type Card = [Vec3; 3];

fn card(middle: Vec3, right: Vec3, up: Vec3) -> Card {
    [middle, right, up]
}

/// One unit of the texture coordinates for a metre. `dry`: from 0, wet, to 255.
fn mesh(cards: impl IntoIterator<Item = Card>, dry: u8) -> Mesh {
    let (mut corners, mut triangles) = (Vec::new(), Vec::new());
    for [middle, right, up] in cards {
        let first = corners.len() as u16;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            corners.push((
                middle + right * x + up * y,
                right.cross(up).normalize(),
                vec2(right.length() * x, -up.length() * y),
                [205, 190, 165, dry],
            ));
        }
        triangles.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    common::mesh(&corners, triangles)
}

/// By how many percent the mean colour of what is seen in two pictures differs at most, in red, green or blue.
fn tone(one: &[[f32; 3]], other: &[[f32; 3]]) -> f32 {
    let [one, other] = [one, other].map(|picture| {
        let seen: Vec<Vec3> = picture
            .iter()
            .map(|pixel| Vec3::from(*pixel))
            .filter(|pixel| *pixel != Vec3::ZERO)
            .collect();
        assert!(seen.len() > 1000, "hardly anything is seen");
        seen.iter().sum::<Vec3>() / seen.len() as f32
    });
    100.0 * ((one - other).abs() / one).max_element()
}
