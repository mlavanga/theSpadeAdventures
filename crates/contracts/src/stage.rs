//! Plays the game without a window, as fast as it goes, and takes pictures. For examples and tests, never for the game.
//!
//! It needs no screen, so any number of agents can look at their work at the same time. It says nothing about speed.
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use ts_contracts::Stage;
//! let mut stage = Stage::new(|app| {
//!     // app.add_plugins(MyPlugin).add_systems(Startup, my_scene);
//! });
//! stage.play(2.5);
//! stage.picture("artifacts/hero.png");
//! ```

use std::path::Path;
use std::time::Duration;

use bevy::app::SubApps;
use bevy::audio::AudioPlugin;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::{PollType, TextureFormat};
use bevy::render::renderer::RenderDevice;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

use crate::ContractsPlugin;

/// Size of the pictures: the 3D image of the lowest quality.
const SIZE: UVec2 = UVec2::new(1280, 720);
/// Longest wait for files and shaders in frames.
const PATIENCE: u32 = 3000;

pub struct Stage(SubApps);

/// Every camera draws into this image instead of a window.
#[derive(Resource)]
struct Canvas(Handle<Image>);

impl Stage {
    /// `add` adds what is to be seen to the engine and [`ContractsPlugin`]. The stage is silent: whoever needs the engine's
    /// sound adds its `AudioPlugin` there.
    pub fn new(add: impl FnOnce(&mut App)) -> Self {
        let window = WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        };
        // Everything is drawn from the first frame on.
        let render = RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        };
        // The folder of the project, wherever the example is started.
        let files = AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
            ..default()
        };
        let plugins = DefaultPlugins.set(window).set(render).set(files);
        let mut app = App::new();
        app.add_plugins(plugins.disable::<WinitPlugin>().disable::<AudioPlugin>())
            .add_plugins(ContractsPlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / 60))
            .add_systems(First, redirect_cameras);
        let image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.insert_resource(Canvas(image));
        add(&mut app);
        app.finish();
        app.cleanup();
        Self(std::mem::take(app.sub_apps_mut()))
    }

    pub fn world(&mut self) -> &mut World {
        self.0.main.world_mut()
    }

    /// Goes on for some seconds of the game, 60 frames each.
    pub fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0).round() as u32 {
            self.frame();
        }
    }

    /// Goes on, by one frame at least, until something has happened, for example until files are loaded.
    ///
    /// # Panics
    ///
    /// If it has not happened after about a minute.
    pub fn play_until(&mut self, what: &str, mut has_happened: impl FnMut(&mut World) -> bool) {
        for _ in 0..PATIENCE {
            self.frame();
            if has_happened(self.world()) {
                return;
            }
            // Files come from other threads and need real time.
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("waited in vain for: {what}");
    }

    /// Saves what the cameras see.
    pub fn picture(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref().to_owned();
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
        }
        let canvas = self.world().resource::<Canvas>().0.clone();
        let shot = self
            .world()
            .spawn(Screenshot::image(canvas))
            .observe(save_to_disk(path))
            .id();
        // It is gone as soon as the picture has been saved.
        self.play_until("the picture", |world| world.get_entity(shot).is_err());
    }

    fn frame(&mut self) {
        self.0.update();
        let device = self.0.main.world().resource::<RenderDevice>();
        let done = device.wgpu_device().poll(PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        done.unwrap_or_else(|error| panic!("the graphics card does not answer: {error}"));
    }
}

/// The engine draws the interface with the camera of the main window. Here there is none, so the first camera takes over.
fn redirect_cameras(
    mut commands: Commands,
    canvas: Res<Canvas>,
    mut cameras: Query<(Entity, &mut RenderTarget), Added<Camera>>,
    interface: Query<(), With<IsDefaultUiCamera>>,
) {
    let mut has_interface = !interface.is_empty();
    for (camera, mut target) in &mut cameras {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(canvas.0.clone().into());
            if !std::mem::replace(&mut has_interface, true) {
                commands.entity(camera).insert(IsDefaultUiCamera);
            }
        }
    }
}
