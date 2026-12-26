//! Is it the same picture when it goes straight into the window? `cargo run -p ts_render --example straight -- [folder]`
//!
//! Without a window, but with everything that the end of a picture has to do with: edges that are smoothed, lights that glow, and over them an
//! interface with letters, round corners and dark glass. Each scene is drawn in the way of the engine, which copies the finished picture once
//! more, and without this copy. It is an error if a pixel differs by more than [`SAME`] or if the copy is still made. The pictures are saved in
//! `artifacts/full/S1/straight`. It also tells how long the graphics card works for the end of a frame in both ways.

use std::process::ExitCode;

use bevy::asset::RenderAssetUsages;
use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore};
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use ts_contracts::{MainCamera, Stage};
use ts_render::{RenderPlugin, Straight};

/// Steps of 255 by which a pixel may differ: the contrast follows the picture with a little noise, which is another one in every frame.
const SAME: u8 = 2;

/// Everything of the interface.
#[derive(Component)]
struct Display;

fn main() -> ExitCode {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/full/S1/straight".into());
    let mut stage = Stage::new(|app| {
        app.add_plugins((RenderPlugin, RenderDiagnosticsPlugin))
            .add_systems(PreStartup, camera)
            .add_systems(Startup, (build, write));
    });
    // Shaders come from other threads, and the contrast follows the picture.
    stage.play_until("the first picture", |world| passes(world, "finish") > 0);
    stage.play(4.0);
    tell_cost(&mut stage);
    let mut is_right = true;
    for name in ["display", "bare"] {
        if name == "bare" {
            let world = stage.world();
            let all: Vec<Entity> = world.query_filtered::<Entity, With<Display>>().iter(world).collect();
            all.into_iter().for_each(|entity| _ = world.despawn(entity));
            stage.play(1.0);
        }
        let [copied, straight] = [false, true].map(|is_straight| {
            stage.world().insert_resource(Straight(is_straight));
            stage.play(0.2);
            forget(stage.world());
            let path = format!(
                "{folder}/{name}-{}.png",
                if is_straight { "straight" } else { "copied" }
            );
            stage.picture(&path);
            // The last frames are still on their way back from the graphics card.
            stage.play(0.2);
            let copies = passes(stage.world(), "upscaling");
            let is_kept = (copies == 0) == is_straight && passes(stage.world(), "finish") > 0;
            if !is_kept {
                println!("{path}: {copies} copies, WRONG");
            }
            is_right &= is_kept;
            pixels(&path)
        });
        let apart = copied.iter().zip(&straight).map(|(one, other)| one.abs_diff(*other));
        let (most, count) = apart.fold((0, 0), |(most, count), apart| {
            (apart.max(most), count + usize::from(apart > 0))
        });
        let is_same = copied.len() == straight.len() && most <= SAME;
        println!(
            "{name}: {count} of {} values differ, by {most} of 255 at most{}",
            copied.len(),
            if is_same { "" } else { ", WRONG" }
        );
        is_right &= is_same;
    }
    if is_right { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn camera(mut commands: Commands) {
    let place = Transform::from_xyz(0.0, 2.5, 9.0).looking_at(Vec3::Y, Vec3::Y);
    commands.spawn((MainCamera, Camera3d::default(), place));
}

/// Balls on a floor, dark ones and some that shine by themselves.
fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let ball = meshes.add(Sphere::new(0.5));
    let floor = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(20.0)));
    commands.spawn((
        Mesh3d(floor),
        MeshMaterial3d(materials.add(Color::srgb(0.30, 0.42, 0.16))),
    ));
    for index in 0..60u32 {
        let (row, column) = (index / 12, index % 12);
        let color = Color::hsl(index as f32 * 67.0 % 360.0, 0.7, 0.4);
        let glow = if index % 7 == 0 { 9.0 } else { 0.0 };
        let paint = StandardMaterial {
            base_color: color,
            emissive: color.to_linear() * glow,
            ..default()
        };
        let place = vec3(
            column as f32 * 1.3 - 7.0,
            0.5 + (index % 5) as f32 * 0.4,
            2.0 - row as f32 * 2.0,
        );
        commands.spawn((
            Mesh3d(ball.clone()),
            MeshMaterial3d(materials.add(paint)),
            Transform::from_translation(place),
        ));
    }
}

/// Glass, corners and borders as the display of the game has them, and letters of all sizes.
fn write(mut commands: Commands) {
    for index in 0..12u32 {
        let (row, column) = (index / 4, index % 4);
        commands.spawn((
            Display,
            Node {
                position_type: PositionType::Absolute,
                left: px(20 + column * 316),
                top: px(24 + row * 240),
                width: px(290),
                height: px(200),
                border: UiRect::all(px(1 + index % 4)),
                border_radius: BorderRadius::all(px(index * 6)),
                padding: UiRect::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.02, 0.08 * index as f32)),
            BorderColor::all(Color::srgba(0.95, 0.75, 0.25, 0.9)),
            children![(
                Text::new("Seme Antico 100 m"),
                TextFont::from_font_size(12.0 + 3.0 * index as f32),
                TextColor(Color::srgba(1.0, 0.95, 0.85, 0.95)),
            )],
        ));
    }
}

fn pixels(path: &str) -> Vec<u8> {
    let file = std::fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let image = Image::from_buffer(
        &file,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    );
    let image = image.unwrap_or_else(|error| panic!("{path}: {error}"));
    image.data.unwrap_or_else(|| panic!("{path}: no picture"))
}

/// Forgets which passes there were.
fn forget(world: &mut World) {
    let all = &mut world.resource_mut::<DiagnosticsStore>();
    all.iter_mut().for_each(bevy::diagnostic::Diagnostic::clear_history);
}

/// How often the graphics card was given this pass, as far as anybody remembers.
fn passes(world: &World, name: &str) -> usize {
    let path = DiagnosticPath::new(format!("render/{name}/elapsed_cpu"));
    let pass = world.resource::<DiagnosticsStore>().get(&path);
    pass.map_or(0, |pass| pass.history_len())
}

/// In turns, because others use this computer as well.
fn tell_cost(stage: &mut Stage) {
    const PASSES: [&str; 3] = ["finish", "ui", "upscaling"];
    let mut costs = [[0.0; 3]; 2];
    let turns = 5;
    for _ in 0..turns {
        for (is_straight, costs) in [false, true].into_iter().zip(&mut costs) {
            stage.world().insert_resource(Straight(is_straight));
            stage.play(0.1);
            forget(stage.world());
            stage.play(0.5);
            for (cost, pass) in costs.iter_mut().zip(PASSES) {
                let path = DiagnosticPath::new(format!("render/{pass}/elapsed_gpu"));
                let time = stage.world().resource::<DiagnosticsStore>().get(&path);
                *cost += time.and_then(|time| time.average()).unwrap_or_default() / f64::from(turns);
            }
        }
    }
    for (way, costs) in ["copied", "straight"].into_iter().zip(costs) {
        let parts: Vec<String> = PASSES
            .iter()
            .zip(costs)
            .map(|(pass, cost)| format!("{pass} {cost:.2}"))
            .collect();
        println!(
            "{way}: {} ms, together {:.2}",
            parts.join(", "),
            costs.iter().sum::<f64>()
        );
    }
}
