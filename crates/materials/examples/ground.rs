//! What is the ground like near the eye, dry, at a shore and after rain? `cargo run -p ts_materials --example ground`
//!
//! It draws a piece of the forest floor without a window, in an open place and under a closed roof of leaves, from the height of the camera of the
//! game and from one metre, and a card of every solid surface that is dry on its left and wet on its right. The pictures are saved in
//! `artifacts/full/M2/example`. It is an error if most of what is wet is not darker or not enough of it shines, if a surface jumps when it begins to
//! get wet, if a fallen leaf moves or hangs in the light, or if a shader program is made after loading. Whether the other surfaces shine more when
//! they are wet is the question of the example `review_wet`.

mod common;

use std::process::ExitCode;
use std::time::Duration;

use bevy::light::NotShadowCaster;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_contracts::{MainCamera, Stage, Surface};
use ts_quality::graphics;

use common::{Corner, Piece, marks, take};

/// Metres that one unit of the texture coordinates of the ground is long, as `ts_flora` has it.
const UNIT: f32 = 3.5;
/// Metres from the middle of the ground to its edge, in steps.
const WIDE: i16 = 24;
const STEP: f32 = 0.5;
/// Where the shore begins and where it is under water, in metres to the right of the middle.
const SHORE: [f32; 2] = [-1.0, 1.6];
/// Percent of quite wet ground that has to shine at least. When it mirrored as much haze as one sees when one looks down at it, and not as much as
/// there is where the mirrored light comes from, it was 4 to 6 in the open place and less than 2 under the closed roof.
const SHINES: f32 = 10.0;

fn main() -> ExitCode {
    let (mut stage, programs) = common::stage();
    let loaded = programs.count();
    let mut faults = Vec::new();
    let mut check = |what: &str, value: f32, is_right: bool| {
        println!("{what}: {value:.2}{}", if is_right { "" } else { "   WRONG" });
        if !is_right {
            faults.push(what.to_owned());
        }
    };

    // From 1 m, looking down, and from the camera of the game, 3.1 m above the ground and 17 degrees down, towards the light.
    let views = [("near", 1.0, 0.75), ("camera", 3.1, 0.30)];
    for (roof, foot) in [("open", common::glade()), ("closed", common::thicket())] {
        let mut seen = |how: &str, wet: &dyn Fn(Vec2) -> f32| {
            lay(stage.world(), foot, wet);
            views.map(|(name, high, down)| {
                look(stage.world(), foot, high, down);
                let pixels = take(&mut stage);
                if how != "damp" {
                    stage.picture(format!("artifacts/full/M2/example/{roof}-{how}-{name}.png"));
                }
                pixels
            })
        };
        let dry = seen("dry", &|_| 0.0);
        let damp = seen("damp", &|_| 1.0 / 255.0);
        seen("shore", &|at| smooth(SHORE[0], SHORE[1], at.x));
        seen("rain", &|at| 0.65 + 0.35 * (at.x * 0.9).sin() * (at.y * 0.7).cos());
        let wet = seen("wet", &|_| 1.0);
        for (i, (view, ..)) in views.iter().enumerate() {
            let place = format!("{roof} roof, {view}");
            let [middle, shines] = compare(&dry[i], &wet[i]);
            check(
                &format!("{place}: how bright half of the wet ground is at most, 1 is dry"),
                middle,
                (0.4..0.95).contains(&middle),
            );
            check(&format!("{place}: percent of it that shines"), shines, shines > SHINES);
            let jump = marks(&dry[i], &damp[i]);
            check(
                &format!("{place}: percent by which it jumps when it begins to get wet"),
                jump,
                jump < 1.0,
            );
        }
    }

    let foot = common::glade();
    show_solids(stage.world(), foot);
    look(stage.world(), foot, 1.7, 0.42);
    take(&mut stage);
    stage.picture("artifacts/full/M2/example/solids.png");

    // Numbers 4 to 7 are twigs. Sixteen more, and they have fallen.
    for (what, number, moves) in [("hanging", 4, true), ("fallen", 20, false)] {
        strew(stage.world(), foot, number);
        look(stage.world(), foot, 1.0, 0.75);
        let before = take(&mut stage);
        stage.picture(format!("artifacts/full/M2/example/{what}.png"));
        wait(&mut stage, 0.6);
        let moved = marks(&before, &take(&mut stage));
        check(
            &format!("percent by which {what} leaves differ after 0.6 s"),
            moved,
            if moves { moved > 0.5 } else { moved < 0.01 },
        );
    }

    let made = programs.count() - loaded;
    check("shader programs made after loading", made as f32, made == 0);
    if faults.is_empty() {
        ExitCode::SUCCESS
    } else {
        println!("wrong: {}", faults.join(", "));
        ExitCode::FAILURE
    }
}

/// The ground, and at the shore the mud that lies in the water.
fn lay(world: &mut World, foot: Vec3, wet: &dyn Fn(Vec2) -> f32) {
    let has_shore = wet(vec2(SHORE[0], 0.0)) < 0.01 && wet(vec2(SHORE[1], 0.0)) > 0.99;
    let height = |at: Vec2| {
        let bumps = 0.06 * (at.x * 0.8).sin() * (at.y * 0.6 + 1.0).sin();
        let sinks = if has_shore { 0.30 * smooth(-1.5, 3.0, at.x) } else { 0.0 };
        bumps - sinks
    };
    let corner = |x: i16, y: i16| {
        let at = vec2(f32::from(x), f32::from(y)) * STEP;
        let slope = vec2(
            height(at + Vec2::X * 0.1) - height(at - Vec2::X * 0.1),
            height(at + Vec2::Y * 0.1) - height(at - Vec2::Y * 0.1),
        ) / 0.2;
        let dry = (255.0 * (1.0 - wet(at))).round() as u8;
        (
            foot + vec3(at.x, height(at), at.y),
            vec3(-slope.x, 1.0, -slope.y).normalize(),
            (foot.xz() + at) / UNIT,
            [198, 182, 158, dry],
        )
    };
    let corners: Vec<Corner> = (-WIDE..=WIDE)
        .flat_map(|y| (-WIDE..=WIDE).map(move |x| (x, y)))
        .map(|(x, y)| corner(x, y))
        .collect();
    let row = (2 * WIDE + 1) as u16;
    let squares = (0..row - 1).flat_map(|y| (0..row - 1).map(move |x| y * row + x));
    let triangles = squares.flat_map(|first| [0, row, 1, 1, row, row + 1].map(|corner| first + corner));
    let ground = common::mesh(&corners, triangles.collect());
    common::clear(world);
    put(world, Surface::Ground, ground);
    if has_shore {
        let middle = foot + vec3(6.8, -0.20, 0.0);
        put(
            world,
            Surface::Mud,
            card(middle, Vec3::X * 5.0, Vec3::NEG_Z * 10.0, 1.0, |_| 255),
        );
    }
}

/// Bark, planks, stone and metal side by side, dry on the left and wet on the right.
fn show_solids(world: &mut World, foot: Vec3) {
    lay(world, foot, &|_| 0.4);
    let (_, right, back) = towards_the_light();
    for (i, surface) in [Surface::Bark, Surface::Planks, Surface::Stone, Surface::Metal]
        .into_iter()
        .enumerate()
    {
        let middle = foot + right * (1.5 * i as f32 - 2.25) + Vec3::Y * 0.55;
        let up = (Vec3::Y * 0.8 - back * 0.6) * 0.65;
        put(
            world,
            surface,
            card(middle, right * 0.70, up, 1.0, |x| if x < 0.0 { 255 } else { 0 }),
        );
    }
}

/// Leaves that lie a little above the ground.
fn strew(world: &mut World, foot: Vec3, number: u8) {
    lay(world, foot, &|_| 0.0);
    let (_, right, back) = towards_the_light();
    for i in 0..12_u8 {
        let at = right * (f32::from(i % 4) - 1.5) + back * (f32::from(i / 4) * 0.8 - 0.7);
        let turn = Quat::from_rotation_y(f32::from(i) * 1.9);
        let middle = foot + at * 0.6 + Vec3::Y * 0.12;
        let leaf = card(middle, turn * Vec3::X * 0.22, turn * Vec3::NEG_Z * 0.22, 0.0, |_| {
            number + i % 4
        });
        put(world, Surface::Leaves, leaf);
    }
}

fn put(world: &mut World, surface: Surface, mesh: Mesh) {
    let mesh = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(mesh));
    world.spawn((Piece, surface, mesh, NotShadowCaster));
}

/// Its middle, and the ways from there to its right and upper edge. `unit`: metres for one unit of the texture coordinates, 0: the whole
/// picture lies on it. `alpha`: of the corners on the left, -1, and on the right, 1.
fn card(middle: Vec3, right: Vec3, up: Vec3, unit: f32, alpha: impl Fn(f32) -> u8) -> Mesh {
    let corner = |(x, y): (f32, f32)| {
        let uv = if unit > 0.0 {
            vec2(right.length() * x, -up.length() * y) / unit
        } else {
            vec2(0.5 + 0.5 * x, 0.5 - 0.5 * y)
        };
        let normal = right.cross(up).normalize();
        (middle + right * x + up * y, normal, uv, [198, 182, 158, alpha(x)])
    };
    // Two halves, each as wet as its outer edge
    let corners = [
        (-1.0, -1.0),
        (-0.01, -1.0),
        (-0.01, 1.0),
        (-1.0, 1.0),
        (0.01, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
        (0.01, 1.0),
    ];
    common::mesh(
        &corners.map(corner),
        vec![0, 1, 2, 0, 2, 3, 1, 4, 7, 1, 7, 2, 4, 5, 6, 4, 6, 7],
    )
}

/// On the ground towards the sun, but not quite, and from there to the right and back.
fn towards_the_light() -> (Vec3, Vec3, Vec3) {
    let ahead = Quat::from_rotation_y(0.5) * Vec3::from(graphics().light.to_sun).with_y(0.0).normalize();
    (ahead, ahead.cross(Vec3::Y), -ahead)
}

/// The eye is `high` metres above the ground and looks at it, `down` metres for every metre ahead.
fn look(world: &mut World, foot: Vec3, high: f32, down: f32) {
    let (ahead, ..) = towards_the_light();
    let eye = foot - ahead * (high / down) + Vec3::Y * high;
    let mut cameras = world.query_filtered::<(&mut Transform, &mut DistanceFog), With<MainCamera>>();
    for (mut place, mut fog) in cameras.iter_mut(world) {
        *place = Transform::from_translation(eye).looking_at(foot, Vec3::Y);
        fog.falloff = FogFalloff::ExponentialSquared {
            density: 1.0 / graphics().light.clear_at(1.0),
        };
    }
}

/// One long step, and then nothing moves again.
fn wait(stage: &mut Stage, seconds: f32) {
    let pace = |seconds| TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds));
    stage.world().insert_resource(pace(seconds));
    stage.play_until("the wind", |_| true);
    stage.world().insert_resource(pace(0.0));
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Only of the pixels that change, in linear light: how bright the one in the middle is when wet, 1 is dry, and how many percent of them shine, which
/// means that they are brighter by a hundredth of white.
fn compare(dry: &[[f32; 3]], wet: &[[f32; 3]]) -> [f32; 2] {
    let (dry, wet) = (common::light(dry), common::light(wet));
    let changed = || dry.iter().zip(&wet).filter(|(dry, wet)| dry != wet);
    let mut shares: Vec<f32> = changed().map(|(dry, wet)| wet / dry.max(1.0e-4)).collect();
    shares.sort_by(f32::total_cmp);
    let shines = changed().filter(|(dry, wet)| **wet > **dry + 0.01).count();
    let middle = shares.get(shares.len() / 2).copied().unwrap_or(1.0);
    [middle, 100.0 * shines as f32 / shares.len().max(1) as f32]
}
