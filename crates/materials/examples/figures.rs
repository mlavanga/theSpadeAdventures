//! How do heroes look in the shade, in the light and against the sun? `cargo run -p ts_materials --example figures -- [folder] [plain] [place] [step]`
//!
//! It draws the four heroes on a piece of the forest floor without a window, with the camera, the contrast and the light of the game: under a
//! closed roof of leaves, in spots of light, in an open place, there against the sun, and by the lamp of the page where the player chooses his
//! hero. From the front, from behind and from near by. The pictures are saved in `artifacts/full/M4/after`, and it prints how bright each hero is.
//!
//! Through the spots of light they walk 30 metres. It is an error if one of them is less than 1.6 times as bright in his brightest spot as in the
//! shade beside it, if a mesh of him wears a material of the engine, or if a shader program is made after loading.
//!
//! `plain` shows them with the material of the engine, as they were before they had one of their own. `shade`, `spots`, `light`, `against` or
//! `lamp` shows only this place. A number is the step of the walk at which the pictures in the spots of light are taken, so that they can be compared;
//! without it they are taken where the heroes are the brightest. With `WGPU_SETTINGS_PRIO=webgl2` before the command nothing may need more than a browser with WebGL2 promises.

#[expect(dead_code, reason = "the other examples need more of it")]
mod common;

// Camera, light and contrast of the game. Parts of the game do not depend on each other, so the example takes in the files of `ts_render`.
#[path = "../../render/src/around.rs"]
mod around;
#[path = "../../render/src/finish.rs"]
mod finish;
#[path = "../../render/src/glow.rs"]
mod glow;
#[path = "../../render/src/look.rs"]
mod look;
#[path = "../../render/src/order.rs"]
mod order;
#[expect(dead_code, reason = "only the desktop program shows a picture several times")]
#[path = "../../render/src/pace.rs"]
mod pace;
#[path = "../../render/src/sight.rs"]
mod sight;

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::time::TimeUpdateStrategy;
use ts_contracts::{Figure, MainCamera, Options, SHADE_LAYER, Stage, Surface};
use ts_core::{HeroId, Quality};
use ts_quality::graphics;

use common::{Corner, Piece, take};

/// Metres from one hero to the next.
const APART: f32 = 1.2;
/// Metres that one unit of the texture coordinates of ground and bark is long.
const UNIT: f32 = 3.5;
/// A hero in the light is at least so many times as bright as in the shade.
const BRIGHTER: f32 = 1.6;

/// An invisible hero in the middle of the others.
#[derive(Component)]
struct Guide;

/// Where they stand, and how the camera looks there.
struct Place {
    name: &'static str,
    foot: Vec3,
    /// From the sun to the direction of the camera, as an angle to the left.
    turn: f32,
}

fn main() -> ExitCode {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/full/M4/after".into());
    let words: Vec<String> = std::env::args().skip(2).collect();
    let is_plain = words.iter().any(|word| word == "plain");
    let (mut stage, programs) = common::stage_with(|app| {
        let registry = app.world().resource::<EmbeddedAssetRegistry>();
        registry.insert_asset(
            PathBuf::from("finish.wesl"),
            Path::new("ts_render/finish.wesl"),
            include_bytes!("../../render/src/finish.wesl"),
        );
        app.add_plugins((
            look::plugin,
            around::plugin,
            sight::plugin,
            finish::plugin,
            order::plugin,
            pace::plugin,
        ))
        .add_systems(PreStartup, camera);
    });
    let world = stage.world();
    world.resource_mut::<Options>().0.quality = Quality::Alto;
    let mut suns = world.query_filtered::<Entity, With<DirectionalLight>>();
    for sun in suns.iter(world).collect::<Vec<_>>() {
        world
            .entity_mut(sun)
            .insert(RenderLayers::from_layers(&[0, SHADE_LAYER]));
    }
    // The first picture needs a program of its own.
    take(&mut stage);
    let loaded = programs.count();
    let heroes = bring(&mut stage, is_plain);
    let mut faults = Vec::new();

    let places = [
        ("shade", common::thicket(), 2.2),
        ("spots", half_open(), 2.2),
        ("light", common::glade(), 2.2),
        ("against", common::glade(), 0.25),
        // Nothing takes the lamp away again, so it comes last.
        ("lamp", common::thicket(), 2.2),
    ]
    .map(|(name, foot, turn)| Place { name, foot, turn });
    let mut seen: BTreeMap<(&str, &str), [f32; 4]> = BTreeMap::new();
    let is_named = |place: &&Place| words.iter().any(|word| word == place.name);
    let has_choice = places.iter().any(|place| is_named(&place));
    for place in places.iter().filter(|place| !has_choice || is_named(place)) {
        let ahead = Quat::from_rotation_y(place.turn) * Vec3::from(graphics().light.to_sun).with_y(0.0).normalize();
        plant(stage.world(), place.foot, ahead);
        let mut foot = place.foot;
        if place.name == "spots" {
            let (brightest, ratios) = walk(&mut stage, &heroes, foot, ahead);
            let step = words.iter().find_map(|word| word.parse().ok()).unwrap_or(brightest);
            println!("the pictures in the spots of light are taken at step {step}");
            foot = place_of(step, foot, ahead);
            for (hero, ratio) in HeroId::ALL.iter().zip(ratios) {
                let is_right = ratio >= BRIGHTER;
                let verdict = if is_right { "" } else { "   WRONG" };
                println!("{hero:?}: {ratio:.2} times as bright in a spot of light as beside it{verdict}");
                if !is_right {
                    faults.push(format!("{hero:?} in a spot of light"));
                }
            }
        }
        for (side, turn) in [("front", PI), ("back", 0.0)] {
            line_up(stage.world(), &heroes, foot, ahead, turn + 0.45);
            aim(stage.world(), foot + Vec3::Y, ahead, 5.6, 0.30);
            if place.name == "lamp" {
                light_lamp(stage.world(), foot, ahead);
            }
            settle(&mut stage, 25);
            stage.picture(format!("{folder}/{}-{side}.png", place.name));
            let who = silhouettes(&mut stage);
            let bright = brightness(&take(&mut stage), &who);
            println!(
                "{:8} {side:6} {}",
                place.name,
                bright.map(|value| format!("{value:.4}")).join("  ")
            );
            seen.insert((place.name, side), bright);
        }
        for (index, hero) in HeroId::ALL.iter().enumerate() {
            line_up(stage.world(), &heroes, foot, ahead, PI + 0.55);
            let right = ahead.cross(Vec3::Y);
            let soles = foot + right * (APART * (index as f32 - 1.5));
            aim(stage.world(), soles + Vec3::Y * 1.45, ahead, 1.7, 0.12);
            if place.name == "lamp" {
                light_lamp(stage.world(), soles, ahead);
            }
            settle(&mut stage, 25);
            stage.picture(format!("{folder}/close/{}-{}.png", hero.key(), place.name));
        }
        // As the player sees them: from behind and above.
        line_up(stage.world(), &heroes, foot, ahead, 0.2);
        aim(stage.world(), foot + Vec3::Y * 1.6, ahead, 6.5, 0.28);
        settle(&mut stage, 25);
        stage.picture(format!("{folder}/game-{}.png", place.name));
    }
    // The contrast follows the brightness of the whole picture, so an open place looks less bright than it is. This is only printed.
    for side in ["front", "back"] {
        let (Some(dark), Some(light)) = (seen.get(&("shade", side)), seen.get(&("light", side))) else {
            continue;
        };
        let ratios: [String; 4] = std::array::from_fn(|index| format!("{:.2}", light[index] / dark[index]));
        println!("an open place against a closed one, {side}: {}", ratios.join("  "));
    }
    let world = stage.world();
    let plain = world
        .query::<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>()
        .iter(world)
        .count();
    println!("meshes of the heroes with a material of the engine: {plain}");
    if plain > 0 {
        faults.push("a material of the engine".into());
    }
    let made = programs.count() - loaded;
    println!("shader programs made after loading: {made}, {loaded} before");
    if made > 0 {
        faults.push("shader programs made after loading".into());
    }
    if faults.is_empty() {
        ExitCode::SUCCESS
    } else {
        println!("wrong: {}", faults.join("; "));
        ExitCode::FAILURE
    }
}

/// The lamp of the page where the player chooses, as crates/ui/src/figure.rs has it, before somebody who stands here.
fn light_lamp(world: &mut World, soles: Vec3, ahead: Vec3) {
    let suns: Vec<f32> = world
        .query::<&DirectionalLight>()
        .iter(world)
        .map(|sun| sun.illuminance)
        .collect();
    let from = vec3(1.9, 2.7, 2.3);
    let far = from.distance(Vec3::Y * 1.2);
    let lamp = PointLight {
        color: Color::srgb(1.0, 0.93, 0.82),
        intensity: 0.45 * suns.into_iter().fold(0.0, f32::max) * 4.0 * PI * far * far,
        range: 12.0,
        ..default()
    };
    let place = soles + ahead.cross(Vec3::Y) * from.x + Vec3::Y * from.y - ahead * from.z;
    let old: Vec<Entity> = world.query_filtered::<Entity, With<PointLight>>().iter(world).collect();
    for lamp in old {
        world.despawn(lamp);
    }
    world.spawn((lamp, Transform::from_translation(place)));
}

/// The walk through the spots of light. It is long enough that each of them passes a gap that is larger than he is.
const STEPS: u8 = 36;
const METRES: f32 = 30.0;

/// The middle of the four at this step of the walk past `foot`.
fn place_of(step: u8, foot: Vec3, ahead: Vec3) -> Vec3 {
    foot + ahead.cross(Vec3::Y) * (METRES * (f32::from(step) / f32::from(STEPS) - 0.5))
}

/// They walk through the spots of light. Returns the step at which they are the brightest, and how many times as bright each of them is in his
/// brightest place as in his darkest.
fn walk(stage: &mut Stage, heroes: &[Entity; 4], foot: Vec3, ahead: Vec3) -> (u8, [f32; 4]) {
    let go = |stage: &mut Stage, step: u8| {
        let place = place_of(step, foot, ahead);
        line_up(stage.world(), heroes, place, ahead, PI + 0.45);
        aim(stage.world(), place + Vec3::Y, ahead, 5.6, 0.30);
        settle(stage, 8);
    };
    go(stage, 0);
    // The camera walks with them, so they stay where they are in the picture.
    let who = silhouettes(stage);
    let bright: Vec<[f32; 4]> = (0..=STEPS)
        .map(|step| {
            go(stage, step);
            brightness(&take(stage), &who)
        })
        .collect();
    let best = (0..=STEPS).max_by(|a, b| {
        let sum = |step: &u8| bright[usize::from(*step)].iter().sum::<f32>();
        sum(a).total_cmp(&sum(b))
    });
    let ratios = std::array::from_fn(|hero| {
        let of_hero = || bright.iter().map(|four| four[hero]);
        of_hero().fold(0.0, f32::max) / of_hero().fold(f32::MAX, f32::min)
    });
    (best.unwrap_or_default(), ratios)
}

fn camera(mut commands: Commands) {
    let lens = PerspectiveProjection {
        fov: 30f32.to_radians(),
        ..default()
    };
    commands.spawn((MainCamera, Camera3d::default(), Projection::Perspective(lens)));
}

/// A point of the ground where the roof of leaves is half open, so that spots of light lie on everything, with shade between them.
fn half_open() -> Vec3 {
    let spots = (0..400).map(|i| vec3((i % 20) as f32 * 6.0, 0.0, (i / 20) as f32 * 6.0));
    let off = |spot: &Vec3| (graphics().light.open_above(spot.to_array()) - 0.58).abs();
    spots.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or_default()
}

/// Loads the four heroes and lets them stand as they do in the game. Whoever is no [`Figure`] keeps the material of the engine.
fn bring(stage: &mut Stage, is_plain: bool) -> [Entity; 4] {
    let heroes = std::array::from_fn(|index| {
        let hero = HeroId::ALL[index];
        let file = format!("characters/{}.glb", hero.key());
        let scene = stage
            .world()
            .resource::<AssetServer>()
            .load(GltfAssetLabel::Scene(0).from_asset(file));
        let world = stage.world();
        let figure = world.spawn((Transform::default(), Visibility::default())).id();
        if !is_plain {
            world.entity_mut(figure).insert(Figure { hero, held: 0 });
        }
        // The files look along +Z, the game along −Z.
        world.spawn((
            WorldAssetRoot(scene),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            ChildOf(figure),
        ));
        figure
    });
    if is_plain {
        // The light of `ts_render` follows him.
        let hero = HeroId::Ambra;
        stage
            .world()
            .spawn((Guide, Figure { hero, held: 0 }, Transform::default()));
    }
    stage.play_until("the heroes", |world| {
        world.query::<(&GltfMaterialName, &Mesh3d)>().iter(world).count() == 3 * HeroId::ALL.len()
    });
    let world = stage.world();
    for mesh in world
        .query_filtered::<Entity, With<GltfMaterialName>>()
        .iter(world)
        .collect::<Vec<_>>()
    {
        world.entity_mut(mesh).insert(NoFrustumCulling);
    }
    let pictures: Vec<_> = {
        let materials = world.resource::<Assets<bevy::gltf::GltfMaterial>>();
        materials
            .iter()
            .flat_map(|(_, material)| {
                [
                    &material.base_color_texture,
                    &material.normal_map_texture,
                    &material.metallic_roughness_texture,
                    &material.emissive_texture,
                ]
            })
            .flatten()
            .cloned()
            .collect()
    };
    for picture in pictures {
        if let Some(mut image) = world.resource_mut::<Assets<Image>>().get_mut(&picture) {
            add_smaller_copies(&mut image);
        }
    }
    for (hero, figure) in HeroId::ALL.iter().zip(heroes) {
        let body = if matches!(hero, HeroId::Ambra | HeroId::Iara) {
            "female"
        } else {
            "male"
        };
        pose(world, figure, body);
    }
    heroes
}

/// The first pose of the first clip: he stands and breathes. The file begins with its head, see crates/animation/src/clips.rs.
fn pose(world: &mut World, figure: Entity, body: &str) {
    let path = format!("{}/../../assets/characters/{body}.clips", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let head = str::from_utf8(&bytes[12..12 + size]).unwrap_or_default();
    let names = head
        .split_once("\"joints\":[")
        .and_then(|(_, rest)| rest.split_once(']'))
        .unwrap_or_default()
        .0;
    let step = head
        .split_once("\"step\":")
        .and_then(|(_, rest)| rest.split_once(','))
        .unwrap_or_default()
        .0;
    let step: f32 = step.parse().unwrap_or_default();
    let numbers = bytes[12 + size..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)));
    let numbers: Vec<f32> = numbers.take(3 + 4 * 52).collect();
    let turns = numbers[3..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|turn| Quat::from_array(*turn).normalize());
    let turns: BTreeMap<&str, Quat> = names.split(',').map(|name| name.trim_matches('"')).zip(turns).collect();
    let mut below = vec![figure];
    while let Some(entity) = below.pop() {
        below.extend(world.get::<Children>(entity).into_iter().flatten());
        let Some(name) = world.get::<Name>(entity).map(|name| name.as_str().to_owned()) else {
            continue;
        };
        let (Some(turn), Some(mut place)) = (turns.get(name.as_str()), world.get_mut::<Transform>(entity)) else {
            continue;
        };
        place.rotation = *turn;
        if name == "pelvis" {
            place.translation = vec3(numbers[0], numbers[1], numbers[2]) * step;
        }
    }
}

/// As crates/animation makes them, or cloth and metal would flicker from afar.
fn add_smaller_copies(image: &mut Image) {
    let is_colour = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let mut size = image.texture_descriptor.size.width as usize;
    let Some(data) = &mut image.data else { return };
    let (mut levels, mut start) = (1, 0);
    while size > 1 {
        let end = data.len();
        for index in 0..(size / 2) * (size / 2) {
            let (x, y) = (2 * (index % (size / 2)), 2 * (index / (size / 2)));
            for channel in 0..4 {
                let part = |dx: usize, dy: usize| f32::from(data[start + 4 * ((y + dy) * size + x + dx) + channel]);
                let four = [part(0, 0), part(1, 0), part(0, 1), part(1, 1)];
                data.push(if is_colour && channel < 3 {
                    (four.iter().map(|part| part * part).sum::<f32>() / 4.0).sqrt() as u8
                } else {
                    (four.iter().sum::<f32>() / 4.0).round() as u8
                });
            }
        }
        (size, start, levels) = (size / 2, end, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
}

/// Side by side. `turn`: from the direction of the camera to theirs, as an angle to the left.
fn line_up(world: &mut World, heroes: &[Entity; 4], foot: Vec3, ahead: Vec3, turn: f32) {
    let right = ahead.cross(Vec3::Y);
    let faces = Transform::default()
        .looking_to(Quat::from_rotation_y(turn) * ahead, Vec3::Y)
        .rotation;
    for (index, hero) in heroes.iter().enumerate() {
        let place = foot + right * (APART * (index as f32 - 1.5));
        world
            .entity_mut(*hero)
            .insert(Transform::from_translation(place).with_rotation(faces));
    }
    for mut guide in world.query_filtered::<&mut Transform, With<Guide>>().iter_mut(world) {
        guide.translation = foot;
    }
}

/// The eye is `far` metres away from this point and higher by `down` metres for every metre.
fn aim(world: &mut World, at: Vec3, ahead: Vec3, far: f32, down: f32) {
    let eye = at + (Vec3::Y * down - ahead).normalize() * far;
    for mut place in world
        .query_filtered::<&mut Transform, With<MainCamera>>()
        .iter_mut(world)
    {
        *place = Transform::from_translation(eye).looking_at(at, Vec3::Y);
    }
}

/// The contrast needs a moment to follow.
fn settle(stage: &mut Stage, frames: u32) {
    stage
        .world()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
    for _ in 0..frames {
        stage.play_until("the contrast", |_| true);
    }
    stage
        .world()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

/// A piece of the forest floor and some trunks behind it. None stands in the light.
fn plant(world: &mut World, foot: Vec3, ahead: Vec3) {
    common::clear(world);
    let (wide, step) = (40_i16, 1.0);
    let height =
        |at: Vec2| 0.12 * (at.x * 0.31 + 1.0).sin() * (at.y * 0.27).sin() * ((at.length() - 3.0) / 4.0).clamp(0.0, 1.0);
    let corners: Vec<Corner> = (-wide..=wide)
        .flat_map(|y| (-wide..=wide).map(move |x| vec2(f32::from(x), f32::from(y)) * step))
        .map(|at| {
            let slope = |by: Vec2| (height(at + by * 0.1) - height(at - by * 0.1)) / 0.2;
            let normal = vec3(-slope(Vec2::X), 1.0, -slope(Vec2::Y)).normalize();
            (
                foot + vec3(at.x, height(at), at.y),
                normal,
                (foot.xz() + at) / UNIT,
                [198, 182, 158, 255],
            )
        })
        .collect();
    let row = (2 * wide + 1) as u16;
    let squares = (0..row - 1).flat_map(|y| (0..row - 1).map(move |x| y * row + x));
    let triangles = squares.flat_map(|first| [0, row, 1, 1, row, row + 1].map(|corner| first + corner));
    put(world, Surface::Ground, common::mesh(&corners, triangles.collect()));
    let right = ahead.cross(Vec3::Y);
    let to_sun = Vec3::from(graphics().light.to_sun).with_y(0.0).normalize();
    for (away, aside, radius) in [
        (9.0, -4.6, 0.55),
        (12.0, 5.2, 0.9),
        (16.0, -9.0, 1.3),
        (19.0, -1.5, 0.5),
        (24.0, 3.5, 1.1),
        (27.0, 12.0, 1.6),
        (32.0, -5.0, 0.9),
        (36.0, -14.0, 1.2),
    ] {
        // How far its shadow passes by the middle of the four.
        let passes = |aside: f32| (ahead * away + right * aside).cross(to_sun).y.abs();
        let is_before_the_sun = (ahead * away).dot(to_sun) > 0.0;
        let mut aside = aside;
        while is_before_the_sun && passes(aside) < 4.0 + radius {
            aside += 0.5 * f32::signum(aside);
        }
        put(world, Surface::Bark, trunk(foot + ahead * away + right * aside, radius));
    }
}

fn trunk(foot: Vec3, radius: f32) -> Mesh {
    const ROUND: u16 = 20;
    let corners: Vec<Corner> = [-0.5, 34.0]
        .into_iter()
        .flat_map(|height| {
            (0..=ROUND).map(move |step| {
                let normal = Quat::from_rotation_y(TAU * f32::from(step) / f32::from(ROUND)) * Vec3::X;
                let around = TAU * radius * f32::from(step) / f32::from(ROUND);
                let uv = vec2(around, height) / UNIT;
                (
                    foot + normal * radius + Vec3::Y * height,
                    normal,
                    uv,
                    [150, 128, 104, 255],
                )
            })
        })
        .collect();
    let row = ROUND + 1;
    let triangles = (0..ROUND).flat_map(|step| [step, step + 1, row + step, step + 1, row + step + 1, row + step]);
    common::mesh(&corners, triangles.collect())
}

fn put(world: &mut World, surface: Surface, mesh: Mesh) {
    let mesh = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(mesh));
    world.spawn((Piece, surface, mesh));
}

/// Which hero every pixel shows. Each of them stands in a quarter of the picture.
fn silhouettes(stage: &mut Stage) -> Vec<Option<usize>> {
    const EMPTY: [f32; 3] = [255.0, 0.0, 255.0];
    let world = stage.world();
    let sky = world.resource::<ClearColor>().0;
    world.insert_resource(ClearColor(Color::srgb(1.0, 0.0, 1.0)));
    let others = |world: &mut World, how: Visibility| {
        let mut others = world.query_filtered::<&mut Visibility, (With<Mesh3d>, Without<GltfMaterialName>)>();
        others.iter_mut(world).for_each(|mut seen| *seen = how);
    };
    others(world, Visibility::Hidden);
    let alone = take(stage);
    others(stage.world(), Visibility::Inherited);
    stage.world().insert_resource(ClearColor(sky));
    let is_hero = |pixel: &[f32; 3]| pixel.iter().zip(EMPTY).any(|(tone, empty)| (tone - empty).abs() > 60.0);
    // 1280 pixels in a row
    let pixels = alone.iter().enumerate();
    pixels
        .map(|(index, pixel)| is_hero(pixel).then_some(index % 1280 / 320))
        .collect()
}

/// How bright each hero is in the picture, on average, from 0 to 1 in linear light.
fn brightness(picture: &[[f32; 3]], who: &[Option<usize>]) -> [f32; 4] {
    let mut sums = [(0.0, 0); 4];
    for (light, hero) in common::light(picture).iter().zip(who) {
        if let Some(hero) = hero {
            sums[*hero] = (sums[*hero].0 + light, sums[*hero].1 + 1);
        }
    }
    sums.map(|(sum, count)| sum / count.max(1) as f32)
}
