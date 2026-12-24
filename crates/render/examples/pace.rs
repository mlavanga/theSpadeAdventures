//! How evenly the pictures follow each other on this desktop: `cargo run -p ts_render --example pace -- [0 for Nitidezza] [seconds]`.
//!
//! A window with a bar that runs through it, and for every picture the milliseconds until the next one. With "60 frames per second" switched
//! off each picture is sent to the screen several times, so the bar runs evenly at half the speed of the screen.

use std::time::Instant;

use bevy::prelude::*;
use bevy::window::{Monitor, WindowResolution};
use ts_contracts::{ContractsPlugin, MainCamera, Options};
use ts_render::RenderPlugin;

#[derive(Component)]
struct Bar;

#[derive(Resource)]
struct Record {
    until: f32,
    last: Instant,
    times: Vec<f32>,
}

fn main() {
    let mut words = std::env::args().skip(1).map(|word| word.parse::<f32>().ok());
    let is_smooth = words.next().flatten() != Some(0.0);
    let until = words.next().flatten().unwrap_or(10.0);
    let window = Window {
        title: "TheSpade Adventures: pace".into(),
        resolution: WindowResolution::new(1280, 720),
        ..default()
    };
    let windows = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    let mut app = App::new();
    app.add_plugins((DefaultPlugins.set(windows), ContractsPlugin, RenderPlugin))
        .insert_resource(Record {
            until,
            last: Instant::now(),
            times: vec![],
        })
        .add_systems(Startup, build)
        .add_systems(Update, (run, record));
    app.world_mut().resource_mut::<Options>().0.is_smooth = is_smooth;
    app.run();
}

fn build(mut commands: Commands) {
    commands.spawn((Camera3d::default(), MainCamera));
    commands.spawn((
        Bar,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(30.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::WHITE),
    ));
}

fn run(time: Res<Time>, mut bars: Query<&mut Node, With<Bar>>) {
    for mut bar in &mut bars {
        bar.left = Val::Percent((time.elapsed_secs() * 25.0) % 100.0);
    }
}

fn record(time: Res<Time>, mut record: ResMut<Record>, monitors: Query<&Monitor>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    let gap = (now - record.last).as_secs_f32() * 1000.0;
    record.last = now;
    // The first second belongs to the window and the shaders.
    if time.elapsed_secs() > 1.0 {
        record.times.push(gap);
    }
    if time.elapsed_secs() < record.until + 1.0 {
        return;
    }
    let rates: Vec<_> = monitors.iter().map(|monitor| monitor.refresh_rate_millihertz).collect();
    let mut sorted = record.times.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |share: f32| sorted[((sorted.len() - 1) as f32 * share) as usize];
    println!("screens in millihertz: {rates:?}");
    println!(
        "{} pictures, mean {:.2} ms; 1 %: {:.1}, 10 %: {:.1}, middle {:.1}, 90 %: {:.1}, 99 %: {:.1}",
        sorted.len(),
        sorted.iter().sum::<f32>() / sorted.len() as f32,
        at(0.01),
        at(0.1),
        at(0.5),
        at(0.9),
        at(0.99)
    );
    let all: Vec<String> = record.times.iter().take(200).map(|gap| format!("{gap:.0}")).collect();
    println!("{}", all.join(" "));
    exit.write(AppExit::Success);
}
