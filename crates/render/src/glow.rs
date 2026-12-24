//! What is bright spreads light over its surroundings, as in an eye or a lens: gaps between the leaves glow over the edges of the trunks.
//!
//! Two passes over small images make this light, and the last pass over the picture adds it: see `finish.wesl`. The first one shrinks the
//! picture and keeps what is bright, the second one blurs it. Beside the light they carry how bright the picture is at every place, and was in
//! the frames before: from this the last pass learns its contrast. The bloom of the engine needs a camera with HDR, makes ten passes, and took
//! 4 ms on the laptop.

use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::render_resource::{
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
};
use bevy::render::renderer::RenderDevice;
use ts_quality::graphics;

use crate::finish::Finish;

/// The blur in `finish.wesl` reaches so many texels to each side.
const REACH: f32 = 6.0;
/// All colours of the picture fit into it, and every browser can draw into it.
pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

/// The small images on their way through the two passes.
#[derive(Component)]
pub struct Small {
    pub size: UVec2,
    /// What is bright, and then the same, blurred.
    pub picked: TextureView,
    pub blurred: TextureView,
}

/// Whether anybody needs the small images. Without them nothing is prepared, and nothing is drawn.
pub fn is_on() -> bool {
    graphics().glow.strength > 0.0 || graphics().grade.follows()
}

/// Width and height of the small images for a picture of this size. The glow is as wide on every screen, and costs the same.
pub fn size_for(target: UVec2) -> UVec2 {
    let lines = REACH / graphics().glow.wide;
    let columns = lines * target.x as f32 / target.y.max(1) as f32;
    vec2(columns, lines).round().as_uvec2().max(UVec2::ONE)
}

/// Makes the images at the start and when the window changes its shape.
pub fn prepare(mut commands: Commands, device: Res<RenderDevice>, views: Query<(Entity, &Finish, Option<&Small>)>) {
    for (entity, finish, small) in &views {
        let size = finish.small();
        if !is_on() || small.is_some_and(|small| small.size == size) {
            continue;
        }
        let image = |label| {
            let image = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: size.to_extents(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            image.create_view(&TextureViewDescriptor::default())
        };
        commands.entity(entity).insert(Small {
            size,
            picked: image("glow, picked"),
            blurred: image("glow, blurred"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers behind the name of a constant of `finish.wesl`.
    fn constant<const COUNT: usize>(name: &str) -> [f32; COUNT] {
        let shader = include_str!("finish.wesl");
        let line = shader.lines().find(|line| line.starts_with(&format!("const {name}:")));
        let (_, numbers) = line.unwrap().rsplit_once('(').unwrap();
        let numbers = numbers.trim_end_matches(");").split(", ");
        let numbers: Vec<f32> = numbers.map(|number| number.parse().unwrap()).collect();
        numbers.try_into().unwrap()
    }

    /// How far each texel is from a single bright one, and how much of its light it gets: 1 is the most that a texel gets.
    fn halo() -> Vec<(f32, f32)> {
        let shader = include_str!("finish.wesl");
        assert!(shader.contains("max(1.0 / (1.0 + FALL.x * dot(offset, offset)) - FALL.y, 0.0)"));
        let ([steep, end], places) = (constant("FALL"), constant::<3>("PLACES"));
        let places = places.map(|place| [place, -place]).concat();
        // Between two texels a lookup gets something of both, the more the nearer they are.
        let share = |texel: i32, place: f32| (1.0 - (texel as f32 - place).abs()).max(0.0);
        let light = |x: i32, y: i32| -> f32 {
            let lookups = places
                .iter()
                .flat_map(|across| places.iter().map(move |down| (across, down)));
            let parts = lookups.map(|(&across, &down)| {
                let weight = 1.0 / (1.0 + steep * (across * across + down * down)) - end;
                weight.max(0.0) * share(x, across) * share(y, down)
            });
            parts.sum()
        };
        let texels = (-8..=8).flat_map(|x| (-8..=8).map(move |y| (x, y)));
        let halo = texels.map(|(x, y)| (vec2(x as f32, y as f32).length(), light(x, y)));
        let mut halo: Vec<(f32, f32)> = halo.collect();
        halo.sort_by(|one, other| one.0.total_cmp(&other.0));
        let most = halo.iter().map(|(_, light)| *light).fold(0.0, f32::max);
        halo.into_iter().map(|(far, light)| (far, light / most)).collect()
    }

    /// Otherwise a spark in the dark has a grid of dots around it, or a cross, and not a soft and round light. That was so as long as every
    /// lookup saw the middle of one texel: the images of both passes have the same size.
    #[test]
    fn the_light_of_a_spark_gets_weaker_on_all_sides_and_leaves_no_texel_out() {
        let halo = halo();
        for &(far, light) in &halo {
            assert!(light > 0.0 || far > REACH - 1.0, "nothing arrives {far} texels away");
            assert!(light == 0.0 || far < REACH, "{light} arrives {far} texels away");
            let farther = halo.iter().filter(|(other, _)| *other > far + 0.3);
            let most = farther.map(|(_, light)| *light).fold(0.0, f32::max);
            assert!(most < light + 0.02, "{light} at {far} texels, {most} beyond");
        }
    }
}
