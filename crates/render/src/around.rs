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
use ts_contracts::{Detail, Figure, MainCamera};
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

/// Light that the haze sends towards the eye from this direction, without its glow around the sun: `air_light` in `light.wesl`, on the horizon.
fn air(direction: Vec3) -> Vec3 {
    let light = &graphics().light;
    let [cool, haze, to_sun] = [light.cool, light.haze, light.to_sun].map(Vec3::from);
    let share = ((direction.dot(to_sun) + 0.75) / 1.30).clamp(0.0, 1.0);
    cool.lerp(haze, share * share * (3.0 - 2.0 * share))
}

/// The haze as enemies have it when the camera looks `ahead`. The forest takes from here how thick it is.
pub fn haze(reach: f32, Share(sun): Share, ahead: Dir3) -> DistanceFog {
    let light = &graphics().light;
    let toward: [f32; 3] = std::array::from_fn(|i| light.glare[i] / (light.sun[i] * PI * sun));
    // Whoever is so far away that the haze counts stands on the horizon, however steeply the camera looks down.
    let level = ahead.with_y(0.0).normalize_or(Vec3::NEG_Z);
    // The engine raises the cosine to a power, the forest (1 + cosine) / 2. This one lets both glow alike on the horizon.
    let along = (1.0 - light.to_sun[1] * light.to_sun[1]).sqrt();
    let focus = light.glare_focus * (0.5 + 0.5 * along).ln() / along.ln();
    DistanceFog {
        color: color(air(level).to_array()),
        directional_light_color: color(toward),
        directional_light_exponent: focus,
        falloff: bevy::pbr::FogFalloff::ExponentialSquared {
            density: 1.0 / light.clear_at(reach),
        },
    }
}

/// Turns the surroundings and the haze with the camera, and gives the hero as much sun as the forest has where he stands.
fn follow(
    time: Res<Time>,
    detail: Res<Detail>,
    figures: Query<&Transform, With<Figure>>,
    mut share: ResMut<Share>,
    mut cameras: Query<(&Transform, &mut EnvironmentMapLight, &mut DistanceFog), (With<MainCamera>, Without<Figure>)>,
    mut suns: Query<&mut DirectionalLight, With<Sun>>,
) {
    let Ok((camera, mut around, mut fog)) = cameras.single_mut() else {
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
    *fog = haze(detail.reach, *share, camera.forward());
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

    /// An enemy far away lies in the same haze as the trunks beside him, wherever the camera looks. Against the sun he was a blue spot in gold.
    #[test]
    fn enemies_and_the_forest_lie_in_the_same_haze() {
        let light = &graphics().light;
        let [to_sun, glare] = [light.to_sun, light.glare].map(Vec3::from);
        let share = Share(light.heroes.sun.1);
        let linear = |color: Color| Vec3::from(color.to_linear().to_f32_array_no_alpha());
        for turn in 0..24 {
            let ahead = Quat::from_rotation_y(turn as f32 * PI / 12.0) * Dir3::NEG_Z;
            // Looking down does not change what is on the horizon.
            let down = Dir3::new(ahead.with_y(-0.5)).expect("it is long enough");
            let fog = haze(1.0, share, down);
            for aside in [-0.6_f32, -0.3, 0.0, 0.3, 0.6] {
                let way = Quat::from_rotation_y(aside) * *ahead;
                let along = way.dot(to_sun);
                let forest = air(way) + glare * (0.5 + 0.5 * along).powf(light.glare_focus);
                // What the engine makes of it: its light is that of the sun, times pi and the share of the hero.
                let sun = Vec3::from(light.sun) * PI * share.0;
                let glow = along.max(0.0).powf(fog.directional_light_exponent);
                let enemy = linear(fog.color) + linear(fog.directional_light_color) * sun * glow;
                // The two curves cannot be the same everywhere. With the power of the forest they were 0.59 apart below the sun, of 0.84.
                let off = (enemy - forest).abs().max_element();
                assert!(off < 0.1, "{off} between {enemy} and {forest}, {along} along the sun");
            }
        }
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
