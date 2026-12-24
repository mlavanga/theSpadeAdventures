//! Loads the heroes while the loading screen is shown, and shows each of them once behind it. The people of the village who have a
//! file of their own come later: nobody waits for them.

use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::gltf::{GltfLoaderSettings, GltfMaterial};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use ts_contracts::{AppState, Figure, Loading, MainCamera};
use ts_core::{HeroId, PersonId};

use crate::clips::Clips;
use crate::dress::Doll;
use crate::looks::looks;

pub(crate) const PART: &str = "heroes";
/// Frames for which every hero is shown while loading.
const FRAMES: u32 = 6;
/// Seconds without any news after which the game begins without whatever is still missing.
const PATIENCE: f32 = 60.0;

/// The files of the heroes and of the village. They stay loaded, so a figure is dressed at once.
#[derive(Resource)]
pub(crate) struct Wardrobe {
    models: BTreeMap<PersonId, Handle<Gltf>>,
    /// Names of the files that nobody has asked for yet.
    pub(crate) later: BTreeMap<PersonId, String>,
    clips: BTreeMap<&'static str, Handle<Clips>>,
}

/// What somebody can put on.
pub(crate) struct Dress {
    pub scene: Handle<WorldAsset>,
    /// It is made for somebody else.
    pub is_borrowed: bool,
}

impl Wardrobe {
    /// The body of somebody, as soon as its file is there. Whoever has no file, or one that cannot be had, borrows the body of a hero.
    pub(crate) fn dress(&self, models: &Assets<Gltf>, who: PersonId) -> Option<Dress> {
        let has_own = self.models.contains_key(&who) || self.later.contains_key(&who);
        let instead = looks().villagers.get(&who).filter(|_| !has_own);
        let owner = instead.map_or(who, |villager| villager.instead.into());
        // Whoever asks the server for `x.glb#Scene0` while `x.glb` is on its way gets the whole file twice.
        let scene = models.get(self.models.get(&owner)?)?.scenes.first()?;
        Some(Dress {
            scene: scene.clone(),
            is_borrowed: owner != who,
        })
    }

    pub(crate) fn clips(&self, who: PersonId) -> &Handle<Clips> {
        &self.clips[looks().of(who).body.as_str()]
    }
}

pub(crate) fn model_file(model: &str) -> String {
    format!("characters/{model}.glb")
}

pub(crate) fn clips_file(body: &str) -> String {
    format!("characters/{body}.clips")
}

impl FromWorld for Wardrobe {
    fn from_world(world: &mut World) -> Self {
        let files = world.resource::<AssetServer>();
        let model = |hero: &HeroId| ((*hero).into(), fetch(files, hero.key()));
        let bodies = looks().heroes.values().map(|look| look.body.as_str());
        let later = looks().villagers.iter();
        Self {
            models: HeroId::ALL.iter().map(model).collect(),
            later: later
                .filter_map(|(who, villager)| Some((*who, villager.model.clone()?)))
                .collect(),
            clips: bodies.map(|body| (body, files.load(clips_file(body)))).collect(),
        }
    }
}

fn fetch(files: &AssetServer, model: &str) -> Handle<Gltf> {
    // The pictures wait for their smaller copies before they go to the graphics chip.
    let settings = |settings: &mut GltfLoaderSettings| {
        settings.load_materials = RenderAssetUsages::MAIN_WORLD;
        settings.load_animations = false;
    };
    files.load_builder().with_settings(settings).load(model_file(model))
}

/// Asks for the files of the village when the player leaves the title. Before that they would take the time of what the title needs.
pub(crate) fn invite(state: Option<Res<State<AppState>>>, files: Res<AssetServer>, mut wardrobe: ResMut<Wardrobe>) {
    let is_early = state.is_some_and(|state| matches!(state.get(), AppState::Loading | AppState::Title));
    if is_early || wardrobe.later.is_empty() {
        return;
    }
    for (who, model) in std::mem::take(&mut wardrobe.later) {
        wardrobe.models.insert(who, fetch(&files, &model));
    }
}

#[derive(Default)]
pub(crate) struct Progress {
    /// Pictures that still need smaller copies.
    pictures: Vec<Handle<Image>>,
    /// Heroes and other people whose file is there or cannot be had.
    people: Vec<PersonId>,
    specimens: Vec<Entity>,
    frames: u32,
    /// Seconds since the last news.
    quiet: f32,
    is_done: bool,
}

/// One picture in each frame, so that the loading screen goes on moving. A file that comes after the game has begun is prepared
/// as well.
pub(crate) fn prepare(
    mut commands: Commands,
    mut progress: Local<Progress>,
    mut loading: ResMut<Loading>,
    time: Res<Time>,
    state: Option<Res<State<AppState>>>,
    mut wardrobe: ResMut<Wardrobe>,
    files: Res<AssetServer>,
    models: Res<Assets<Gltf>>,
    materials: Res<Assets<GltfMaterial>>,
    mut images: ResMut<Assets<Image>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    dolls: Query<&Doll>,
) {
    let progress = &mut *progress;
    progress.quiet += time.delta_secs();
    let mut missing = None;
    for (who, model) in &wardrobe.models {
        if progress.people.contains(who) {
            continue;
        }
        if files.recursive_dependency_load_state(model).is_failed() {
            error!("{who:?} has no model");
            missing = Some(*who);
            progress.people.push(*who);
            progress.quiet = 0.0;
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
            progress.people.push(*who);
            progress.quiet = 0.0;
        }
    }
    // Without a file somebody of the village borrows a body.
    if let Some(who) = missing.filter(|who| who.hero().is_none()) {
        wardrobe.models.remove(&who);
    }
    if let Some(mut image) = progress.pictures.pop().and_then(|picture| images.get_mut(&picture)) {
        add_smaller_copies(&mut image);
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        progress.quiet = 0.0;
    }
    if progress.is_done {
        return;
    }
    let is_patient = progress.quiet < PATIENCE;
    let have_clips = wardrobe.clips.values().all(|clips| {
        let state = files.load_state(clips);
        state.is_loaded() || state.is_failed()
    });
    let count = HeroId::ALL.len();
    let ready = progress.people.iter().filter(|who| who.hero().is_some()).count();
    let is_complete = ready == count && progress.pictures.is_empty() && have_clips;
    if !is_complete && is_patient {
        loading.report(PART, 0.9 * ready as f32 / count as f32);
        return;
    }
    // Nobody waits for a specimen in a scene that has no loading screen or no camera, nor for a hero without a model.
    let is_covered = state.is_some_and(|state| *state.get() == AppState::Loading);
    if progress.specimens.is_empty()
        && is_covered
        && let Ok(eye) = camera.single()
    {
        for (i, hero) in HeroId::ALL.iter().enumerate() {
            if wardrobe.dress(&models, (*hero).into()).is_none() {
                continue;
            }
            let place = eye.transform_point(Vec3::new(i as f32 - 1.5, -1.0, -7.0));
            let figure = Figure { hero: *hero, held: 0 };
            progress
                .specimens
                .push(commands.spawn((figure, Transform::from_translation(place))).id());
        }
    }
    let is_settled = |entity: &Entity| dolls.get(*entity).is_ok_and(Doll::is_settled);
    if progress.specimens.iter().all(is_settled) {
        progress.frames += 1;
    }
    if progress.specimens.is_empty() || progress.frames > FRAMES || !is_patient {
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
pub(crate) mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use bevy::asset::io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader, VecReader,
    };
    use bevy::audio::AudioPlugin;
    use bevy::render::RenderPlugin;
    use bevy::render::render_resource::{Extent3d, TextureDimension};
    use bevy::render::settings::WgpuSettings;
    use bevy::tasks::futures_lite::future::yield_now;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::ExitCondition;
    use bevy::winit::WinitPlugin;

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

    /// What is wrong with a file.
    #[derive(Clone)]
    pub(crate) enum Fault {
        Missing,
        /// There is none in the folder, but this one serves instead.
        Copy(&'static str),
        /// The same bytes, but with another name in the place of a name.
        Renamed(&'static str, &'static str),
        /// The answer comes when this turns true.
        Late(Arc<AtomicBool>),
    }

    /// The folder with the files, one of which has a fault, and the list of what was read.
    #[derive(Clone)]
    pub(crate) struct Folder {
        pub fault: Option<(&'static str, Fault)>,
        pub reads: Arc<Mutex<Vec<String>>>,
    }

    impl AssetReader for Folder {
        async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
            let name = path.to_string_lossy().into_owned();
            let missing = || AssetReaderError::NotFound(path.to_owned());
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
            let fault = self.fault.as_ref().filter(|(file, _)| *file == name);
            self.reads.lock().expect("nobody panics here").push(name.clone());
            let source = match fault {
                Some((_, Fault::Copy(source))) => source,
                _ => name.as_str(),
            };
            let mut bytes = std::fs::read(format!("{folder}{source}")).map_err(|_| missing())?;
            match fault.map(|(_, fault)| fault) {
                Some(Fault::Missing) => return Err(missing()),
                Some(Fault::Renamed(from, to)) => {
                    let at = bytes.windows(from.len()).position(|part| part == from.as_bytes());
                    bytes[at.expect("the name is in the file")..][..to.len()].copy_from_slice(to.as_bytes());
                }
                Some(Fault::Late(may_come)) => {
                    while !may_come.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(1));
                        yield_now().await;
                    }
                }
                Some(Fault::Copy(_)) | None => {}
            }
            Ok(VecReader::new(bytes))
        }

        async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
            Err::<VecReader, _>(AssetReaderError::NotFound(path.to_owned()))
        }

        async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
            Err(AssetReaderError::NotFound(path.to_owned()))
        }

        async fn is_directory<'a>(&'a self, _: &'a Path) -> Result<bool, AssetReaderError> {
            Ok(false)
        }
    }

    /// The loading screen, without a window and without a graphics chip.
    pub(crate) fn start(folder: &Folder) -> App {
        let window = WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        };
        let render = RenderPlugin {
            render_creation: WgpuSettings {
                backends: None,
                ..default()
            }
            .into(),
            ..default()
        };
        let mut app = App::new();
        let folder = folder.clone();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(folder.clone())),
        );
        app.add_plugins(
            DefaultPlugins
                .set(window)
                .set(render)
                .disable::<WinitPlugin>()
                .disable::<AudioPlugin>()
                .disable::<bevy::log::LogPlugin>(),
        )
        .add_plugins((ts_contracts::ContractsPlugin, crate::AnimationPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)));
        app.world_mut().spawn((MainCamera, Transform::default()));
        app.finish();
        app.cleanup();
        app
    }

    /// Goes on for half a minute at most, in which the game believes that hardly any time goes by.
    pub(crate) fn play_until(app: &mut App, mut has_happened: impl FnMut(&mut World) -> bool) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed().as_secs() < 30 {
            app.update();
            if has_happened(app.world_mut()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    pub(crate) fn has_title(world: &mut World) -> bool {
        *world.resource::<State<AppState>>().get() == AppState::Title
    }

    /// Heroes that are seen when all of them are asked for.
    fn seen(app: &mut App) -> Vec<HeroId> {
        let figures: Vec<Entity> = HeroId::ALL
            .iter()
            .map(|hero| app.world_mut().spawn(Figure { hero: *hero, held: 0 }).id())
            .collect();
        for _ in 0..20 {
            app.update();
        }
        let is_ready = |figure: &Entity| app.world().get::<Doll>(*figure).is_some_and(Doll::is_ready);
        let seen = HeroId::ALL.iter().zip(&figures).filter(|(_, figure)| is_ready(figure));
        let seen = seen.map(|(hero, _)| *hero).collect();
        for figure in figures {
            app.world_mut().despawn(figure);
        }
        seen
    }

    const OTHERS: [HeroId; 3] = [HeroId::Ambra, HeroId::Iara, HeroId::Zeno];

    #[test]
    fn the_game_begins_without_a_hero_whose_file_is_missing_or_wrong() {
        for fault in [Fault::Missing, Fault::Renamed("\"hand_r\"", "\"hand_x\"")] {
            let folder = Folder {
                fault: Some(("characters/toro.glb", fault)),
                reads: Arc::default(),
            };
            let mut app = start(&folder);
            assert!(play_until(&mut app, has_title), "the loading screen stays");
            assert_eq!(seen(&mut app), OTHERS);
        }
    }

    #[test]
    fn the_game_does_not_wait_for_ever_for_a_file_that_comes_late() {
        let may_come = Arc::new(AtomicBool::new(false));
        let folder = Folder {
            fault: Some(("characters/toro.glb", Fault::Late(may_come.clone()))),
            reads: Arc::default(),
        };
        let mut app = start(&folder);
        let are_others_there = |world: &mut World| world.resource::<Assets<Gltf>>().len() == OTHERS.len();
        assert!(play_until(&mut app, are_others_there));
        assert!(!has_title(app.world_mut()));
        let quick = Duration::from_millis(100);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(quick));
        for _ in 0..(1.5 * PATIENCE / quick.as_secs_f32()) as u32 {
            app.update();
        }
        assert!(has_title(app.world_mut()), "the loading screen stays");
        assert_eq!(seen(&mut app), OTHERS);
        // It is worn as soon as it comes, and does not stay in the main memory either.
        may_come.store(true, Ordering::Relaxed);
        assert!(play_until(&mut app, |world| world.resource::<Assets<Gltf>>().len() == 4));
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(seen(&mut app), HeroId::ALL);
        assert_eq!(kept(&app), 0);
    }

    /// Number of pictures of the heroes that stay in the main memory, although the graphics chip has them.
    pub(crate) fn kept(app: &App) -> usize {
        let pictures = app.world().resource::<Assets<Image>>();
        let files = app.world().resource::<AssetServer>();
        let of_heroes: Vec<&Image> = pictures
            .iter()
            .filter(|(id, _)| {
                files
                    .get_path(*id)
                    .is_some_and(|path| path.path().starts_with("characters"))
            })
            .map(|(_, picture)| picture)
            .collect();
        assert!(
            of_heroes.len() >= 3 * HeroId::ALL.len(),
            "only {} pictures",
            of_heroes.len()
        );
        of_heroes
            .iter()
            .filter(|picture| picture.asset_usage != RenderAssetUsages::RENDER_WORLD)
            .count()
    }

    #[test]
    fn every_file_is_asked_for_once_and_no_picture_stays_in_the_main_memory() {
        let folder = Folder {
            fault: None,
            reads: Arc::default(),
        };
        let mut app = start(&folder);
        assert!(play_until(&mut app, has_title), "the loading screen stays");
        assert_eq!(seen(&mut app), HeroId::ALL);
        assert_eq!(kept(&app), 0);
        let mut reads = folder.reads.lock().expect("nobody panics here").clone();
        reads.sort();
        let models = HeroId::ALL.iter().map(|hero| model_file(hero.key()));
        let mut wanted: Vec<String> = models.chain(["female", "male"].map(clips_file)).collect();
        wanted.sort();
        assert_eq!(reads, wanted);
    }
}
