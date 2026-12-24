//! The light on heroes and enemies. They have the engine's own material, which knows neither the pattern of the light between the leaves nor
//! the bright haze behind them, so both come from here: the sun gets stronger and weaker with the place, and the light from all sides is a
//! small picture of the surroundings that turns with the camera, brighter where it looks to. This gives them a soft edge of light, and the
//! graphics card does no more than before.

use std::f32::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::math::EulerRot;
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use ts_contracts::{Figure, MainCamera};
use ts_quality::graphics;

use crate::look::{Sun, color, white};

/// Texels along an edge of the cube. Between them the graphics card blends.
const SIDE: u32 = 16;
/// Where the hero is on a screen without one: so many metres before the camera.
const AHEAD: f32 = 4.0;

/// The share of the sun that heroes and enemies get at the moment.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Share(pub f32);

pub fn plugin(app: &mut App) {
    app.insert_resource(Share(graphics().light.heroes.sun.1))
        .add_systems(PostUpdate, follow);
}

/// What the sun gives where nothing is in its way.
pub fn illuminance() -> f32 {
    graphics().light.sun.into_iter().fold(0.0, f32::max) * PI * white()
}

/// Light that a surface with this normal gets. The camera looks along −Z.
fn light_on(normal: Vec3) -> Vec3 {
    let light = &graphics().light;
    let [above, below, edge] = [light.sky, light.bounce, light.heroes.edge].map(Vec3::from);
    // Bright sky between the leaves, over the heads of those who stand before it
    let behind = vec3(0.0, 0.62, -0.78);
    let turned = ((normal.dot(behind) - 0.10) / 0.75).clamp(0.0, 1.0);
    below.lerp(above, normal.y * 0.5 + 0.5) * light.heroes.around + edge * (turned * turned * (3.0 - 2.0 * turned))
}

/// The direction of a texel. Cubes count their sides +X, −X, +Y, −Y, +Z, −Z and are left-handed: the engine turns Z around.
fn direction(side: u32, column: u32, row: u32) -> Vec3 {
    let [right, down] = [column, row].map(|index| (index as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0);
    let place = match side {
        0 => vec3(1.0, -down, -right),
        1 => vec3(-1.0, -down, right),
        2 => vec3(right, 1.0, down),
        3 => vec3(right, -1.0, -down),
        4 => vec3(right, -down, 1.0),
        _ => vec3(-right, -down, -1.0),
    };
    (place * vec3(1.0, 1.0, -1.0)).normalize()
}

/// The surroundings as a cube of pictures.
pub fn around(images: &mut Assets<Image>) -> EnvironmentMapLight {
    let texels = (0..6 * SIDE * SIDE).map(|index| {
        let (side, place) = (index / (SIDE * SIDE), index % (SIDE * SIDE));
        light_on(direction(side, place % SIDE, place / SIDE))
    });
    let texels: Vec<Vec3> = texels.collect();
    // A byte holds only up to 1, so the brightest one becomes 1.
    let brightest = texels.iter().map(|light| light.max_element()).fold(0.0, f32::max);
    let bytes = texels.iter().flat_map(|light| {
        let light = *light / brightest;
        Srgba::from(LinearRgba::rgb(light.x, light.y, light.z)).to_u8_array()
    });
    let size = Extent3d {
        width: SIDE,
        height: SIDE,
        depth_or_array_layers: 6,
    };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        bytes.collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    let image = images.add(image);
    EnvironmentMapLight {
        diffuse_map: image.clone(),
        specular_map: image,
        intensity: brightest * white(),
        ..default()
    }
}

/// The haze as heroes and enemies have it. The forest takes from here how thick it is.
pub fn haze(reach: f32, Share(sun): Share) -> DistanceFog {
    let light = &graphics().light;
    let toward: [f32; 3] = std::array::from_fn(|i| light.glare[i] / (light.sun[i] * PI * sun));
    DistanceFog {
        color: color(light.haze),
        directional_light_color: color(toward),
        directional_light_exponent: light.glare_focus,
        falloff: bevy::pbr::FogFalloff::ExponentialSquared {
            density: 1.0 / light.clear_at(reach),
        },
    }
}

/// Turns the surroundings with the camera, and gives the hero as much sun as the forest has where he stands.
fn follow(
    time: Res<Time>,
    figures: Query<&Transform, With<Figure>>,
    mut share: ResMut<Share>,
    mut cameras: Query<(&Transform, &mut EnvironmentMapLight), (With<MainCamera>, Without<Figure>)>,
    mut suns: Query<&mut DirectionalLight, With<Sun>>,
) {
    let Ok((camera, mut around)) = cameras.single_mut() else {
        return;
    };
    around.rotation = Quat::from_rotation_y(camera.rotation.to_euler(EulerRot::YXZ).0);
    let ahead = || camera.translation + *camera.forward() * AHEAD;
    let hero = figures.iter().next().map_or_else(ahead, |figure| figure.translation);
    let light = &graphics().light;
    let (closed, open) = light.heroes.sun;
    let wanted = closed + (open - closed) * light.open_above(hero.to_array());
    let step = 1.0 - (-time.delta_secs() / light.heroes.change).exp();
    let now = Share(share.0 + (wanted - share.0) * step);
    if (now.0 - share.0).abs() > 1e-4 {
        *share = now;
        for mut sun in &mut suns {
            sun.illuminance = illuminance() * now.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brightest_light_comes_from_behind_and_above() {
        let bright = |normal: Vec3| light_on(normal.normalize()).dot(vec3(0.2126, 0.7152, 0.0722));
        let (front, edge) = (bright(vec3(0.0, 0.1, 1.0)), bright(vec3(0.0, 0.7, -0.7)));
        assert!(edge > 1.5 * front, "{edge} at the edge, {front} in front");
        // The front is not in the dark either: it gets more than the ground beside it, whose relief takes 15 % of the light of the sky.
        let ground = 0.85 * Vec3::from(graphics().light.sky).dot(vec3(0.2126, 0.7152, 0.0722));
        assert!(front > ground, "{front} in front, {ground} on the ground");
    }

    /// The six sides fit together: neighbours across an edge of the cube look nearly the same way.
    #[test]
    fn every_direction_is_once_on_the_cube() {
        let all: Vec<Vec3> = (0..6)
            .flat_map(|side| (0..SIDE * SIDE).map(move |index| direction(side, index % SIDE, index / SIDE)))
            .collect();
        for wanted in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::ONE.normalize(),
        ] {
            let near = all.iter().filter(|other| other.dot(wanted) > 0.99).count();
            assert!(near >= 1, "{wanted}");
        }
        // As the engine looks them up: to the right of the camera is the first side.
        assert!(direction(0, SIDE / 2, SIDE / 2).dot(Vec3::X) > 0.99);
        assert!(
            direction(4, SIDE / 2, SIDE / 2).dot(Vec3::NEG_Z) > 0.99,
            "ahead is the fifth side, because Z is turned around"
        );
    }
}
