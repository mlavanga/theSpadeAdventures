//! Loads the heroes while the loading screen is shown, and shows each of them once behind it.

use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::gltf::{GltfLoaderSettings, GltfMaterial};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use ts_contracts::{AppState, Figure, Loading, MainCamera};
use ts_core::HeroId;

use crate::clips::Clips;
use crate::dress::Doll;
use crate::looks::looks;

pub(crate) const PART: &str = "heroes";
/// Frames for which every hero is shown while loading.
const FRAMES: u32 = 6;

/// The files of the heroes. They stay loaded, so a figure is dressed at once.
#[derive(Resource)]
pub(crate) struct Wardrobe {
    models: BTreeMap<HeroId, Handle<Gltf>>,
    scenes: BTreeMap<HeroId, Handle<WorldAsset>>,
    clips: BTreeMap<&'static str, Handle<Clips>>,
}

impl Wardrobe {
    pub(crate) fn scene(&self, hero: HeroId) -> Handle<WorldAsset> {
        self.scenes[&hero].clone()
    }

    pub(crate) fn clips(&self, hero: HeroId) -> &Handle<Clips> {
        &self.clips[looks().of(hero).body.as_str()]
    }
}

pub(crate) fn model_file(hero: HeroId) -> String {
    format!("characters/{}.glb", hero.key())
}

pub(crate) fn clips_file(body: &str) -> String {
    format!("characters/{body}.clips")
}

impl FromWorld for Wardrobe {
    fn from_world(world: &mut World) -> Self {
        let files = world.resource::<AssetServer>();
        // The pictures wait for their smaller copies before they go to the graphics chip.
        let settings = |settings: &mut GltfLoaderSettings| {
            settings.load_materials = RenderAssetUsages::MAIN_WORLD;
            settings.load_animations = false;
        };
        let model = |hero: &HeroId| {
            (
                *hero,
                files.load_builder().with_settings(settings).load(model_file(*hero)),
            )
        };
        let scene = |hero: &HeroId| {
            let file = GltfAssetLabel::Scene(0).from_asset(model_file(*hero));
            (*hero, files.load_builder().with_settings(settings).load(file))
        };
        let bodies = looks().heroes.values().map(|look| look.body.as_str());
        Self {
            models: HeroId::ALL.iter().map(model).collect(),
            scenes: HeroId::ALL.iter().map(scene).collect(),
            clips: bodies.map(|body| (body, files.load(clips_file(body)))).collect(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Progress {
    /// Pictures that still need smaller copies.
    pictures: Vec<Handle<Image>>,
    heroes: Vec<HeroId>,
    specimens: Vec<Entity>,
    frames: u32,
    is_done: bool,
}

/// One picture in each frame, so that the loading screen goes on moving.
pub(crate) fn prepare(
    mut commands: Commands,
    mut progress: Local<Progress>,
    mut loading: ResMut<Loading>,
    state: Option<Res<State<AppState>>>,
    wardrobe: Res<Wardrobe>,
    files: Res<AssetServer>,
    models: Res<Assets<Gltf>>,
    materials: Res<Assets<GltfMaterial>>,
    mut images: ResMut<Assets<Image>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    dolls: Query<&Doll>,
) {
    let progress = &mut *progress;
    if progress.is_done {
        return;
    }
    for (hero, model) in &wardrobe.models {
        if progress.heroes.contains(hero) {
            continue;
        }
        if files.load_state(model).is_failed() {
            error!("{:?} has no model", hero);
            progress.heroes.push(*hero);
        } else if files.is_loaded_with_dependencies(model)
            && let Some(model) = models.get(model)
        {
            let pictures = model
                .materials
                .iter()
                .filter_map(|material| materials.get(material))
                .flat_map(|material| {
                    [
                        &material.base_color_texture,
                        &material.normal_map_texture,
                        &material.metallic_roughness_texture,
                        &material.emissive_texture,
                    ]
                });
            progress.pictures.extend(pictures.flatten().cloned());
            progress.heroes.push(*hero);
        }
    }
    if let Some(mut image) = progress.pictures.pop().and_then(|picture| images.get_mut(&picture)) {
        add_smaller_copies(&mut image);
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    }
    let have_clips = wardrobe.clips.values().all(|clips| {
        let state = files.load_state(clips);
        state.is_loaded() || state.is_failed()
    });
    let count = wardrobe.models.len();
    if progress.heroes.len() < count || !progress.pictures.is_empty() || !have_clips {
        loading.report(PART, 0.9 * progress.heroes.len() as f32 / count as f32);
        return;
    }
    // Nobody waits for a specimen in a scene that has no loading screen or no camera.
    let is_covered = state.is_some_and(|state| *state.get() == AppState::Loading);
    if progress.specimens.is_empty()
        && is_covered
        && let Ok(eye) = camera.single()
    {
        for (i, hero) in HeroId::ALL.iter().enumerate() {
            let place = eye.transform_point(Vec3::new(i as f32 - 1.5, -1.0, -7.0));
            let figure = Figure { hero: *hero, held: 0 };
            progress
                .specimens
                .push(commands.spawn((figure, Transform::from_translation(place))).id());
        }
    }
    let is_dressed = |entity: &Entity| dolls.get(*entity).is_ok_and(Doll::is_ready);
    if progress.specimens.iter().all(is_dressed) {
        progress.frames += 1;
    }
    if progress.specimens.is_empty() || progress.frames > FRAMES {
        for entity in progress.specimens.drain(..) {
            commands.entity(entity).despawn();
        }
        progress.is_done = true;
        loading.report(PART, 1.0);
    }
}

/// The engine has no compute shader on WebGL2 that would make them, and without them cloth and metal would flicker from afar.
fn add_smaller_copies(image: &mut Image) {
    let descriptor = &image.texture_descriptor;
    let is_colour = match descriptor.format {
        TextureFormat::Rgba8UnormSrgb => true,
        TextureFormat::Rgba8Unorm => false,
        _ => return,
    };
    let (mut width, mut height) = (descriptor.size.width as usize, descriptor.size.height as usize);
    let Some(data) = &mut image.data else { return };
    if descriptor.mip_level_count != 1 || !width.is_power_of_two() || !height.is_power_of_two() {
        return;
    }
    data.reserve_exact(data.len() / 2);
    let (mut levels, mut start) = (1, 0);
    while width > 1 && height > 1 {
        let end = data.len();
        for y in 0..height / 2 {
            for x in 0..width / 2 {
                for channel in 0..4 {
                    let part = |dx: usize, dy: usize| {
                        u32::from(data[start + 4 * ((2 * y + dy) * width + 2 * x + dx) + channel])
                    };
                    let four = [part(0, 0), part(1, 0), part(0, 1), part(1, 1)];
                    data.push(if is_colour && channel < 3 {
                        // Colours are stored roughly as the square root of the light.
                        (four.iter().map(|part| part * part).sum::<u32>() as f32 / 4.0).sqrt() as u8
                    } else {
                        ((four.iter().sum::<u32>() + 2) / 4) as u8
                    });
                }
            }
        }
        (width, height) = (width / 2, height / 2);
        start = end;
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
}

#[cfg(test)]
mod tests {
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    use super::*;

    #[test]
    fn a_picture_gets_all_its_smaller_copies() {
        let size = Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        };
        let pixel = [200, 100, 50, 255];
        let mut image = Image::new_fill(
            size,
            TextureDimension::D2,
            &pixel,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        );
        add_smaller_copies(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        let data = image.data.expect("the picture has pixels");
        assert_eq!(data.len(), 4 * (64 + 16 + 4 + 1));
        assert!(data.chunks(4).all(|other| other == pixel));
    }
}
