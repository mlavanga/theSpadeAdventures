//! Pictures of the forest in its light, without a window: `cargo run -p ts_render --example light -- [name ...]`.
//!
//! They are saved in `artifacts/B/light`. The forest is that of the game, drawn once for every picture. How bright each of them is for the
//! eye is printed as well, and for five views whether there is a real dark and a real light in them.
//!
//! With `cost` as the first name there are no pictures: it prints what a frame and its most expensive parts cost the graphics card, in the
//! order of the engine and with near things first. There every mesh has a draw call of its own, as in the browser. It takes half a minute
//! per view.
//!
//! With `glow` as the first name there is no forest, but small lights in the dark, `glow.png`. It tells whether the glow around each of them
//! gets weaker on all sides. This is the only check of the glow with the real shader, because tests do not draw.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore};
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::light::{DirectionalLightShadowMap, NotShadowCaster};
use bevy::math::{DVec2, dvec2};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::view::NoIndirectDrawing;
use ts_contracts::{AppState, Coarse, Loading, MainCamera, Options, SHADE_LAYER, Stage, Surface};
use ts_core::Quality;
use ts_flora::{Cover, Forest, Geometry, GrabVine, Layer, Parts, STEPS};
use ts_render::{RenderPlugin, Rings};
use ts_worldgen::WorldData;

/// The part that dresses the surfaces. Parts of the game do not depend on each other, so the example takes in its files.
#[path = "../../materials/src/lib.rs"]
mod materials;

/// Everything that is drawn for one picture.
#[derive(Component)]
struct Piece;

/// Leaves that throw no shadow for a moment.
#[derive(Component)]
struct Hushed;

/// The views that must be dark and bright enough. The others look at the ground or at a trunk, or repeat one of these.
const JUDGED: [&str; 5] = ["01-ground", "04-wild", "05-wild-sun", "06-platform", "11-ceiba"];
/// Their darkest 5 % are at most so bright for the eye, and their brightest 2 % at least.
const DARK: f32 = 0.05;
const BRIGHT: f32 = 0.85;
/// Width of the lights in the dark, in pixels: from a spark to more than a few texels of the small images, which are 7 pixels wide here.
const SPARKS: [u32; 5] = [3, 7, 10, 14, 22];
/// How much brighter the glow may get on its way out: two of the 255 values that a pixel has.
const EVEN: f32 = 2.0 / 255.0;

struct View {
    name: &'static str,
    eye: Vec3,
    at: Vec3,
    quality: Quality,
}

fn main() {
    let mut wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.first().is_some_and(|name| name == "glow") {
        tell_glow("artifacts/B/light/glow.png");
        return;
    }
    let is_cost = wanted.first().is_some_and(|name| name == "cost");
    if is_cost {
        wanted.remove(0);
    }
    let mut stage = Stage::new(|app| {
        app.add_plugins((RenderPlugin, materials::MaterialsPlugin))
            .add_systems(PreStartup, camera);
        if is_cost {
            app.add_plugins(RenderDiagnosticsPlugin)
                .add_systems(PreStartup, draw_like_a_browser.after(camera));
        }
    });
    stage.play_until("the shaders", |world| {
        let is_title = *world.resource::<State<AppState>>().get() == AppState::Title;
        world.resource::<Loading>().is_done() && is_title
    });
    let forest = Forest::grow(WorldData::of_the_game());
    for view in views(&forest) {
        if !wanted.is_empty() && !wanted.iter().any(|name| view.name.starts_with(name.as_str())) {
            continue;
        }
        draw(stage.world(), &forest, view.eye);
        stage.world().resource_mut::<Options>().0.quality = if is_cost { Quality::Medio } else { view.quality };
        let mut cameras = stage.world().query_filtered::<&mut Transform, With<MainCamera>>();
        for mut place in cameras.iter_mut(stage.world()) {
            *place = Transform::from_translation(view.eye).looking_at(view.at, Vec3::Y);
        }
        // The contrast needs a moment to follow.
        stage.play(2.0);
        if is_cost {
            tell_cost(&mut stage, view.name);
            continue;
        }
        let path = format!("artifacts/B/light/{}.png", view.name);
        stage.picture(&path);
        let [darkest, middle, brightest] = brightness(&path);
        let verdict = match JUDGED.contains(&view.name) {
            true if darkest > DARK => ", NOT DARK ENOUGH",
            true if brightest < BRIGHT => ", NOT BRIGHT ENOUGH",
            true => ", as it should be",
            false => "",
        };
        println!("{path:40} darkest 5 % {darkest:.3}, middle {middle:.3}, brightest 2 % {brightest:.3}{verdict}");
    }
}

/// Lights of different sizes, each at another place between the texels of the small images, and how bright it gets around them.
fn tell_glow(path: &str) {
    let mut stage = Stage::new(|app| {
        app.add_plugins(RenderPlugin).add_systems(PreStartup, camera);
    });
    stage.play(0.1);
    let world = stage.world();
    world.insert_resource(ClearColor(Color::BLACK));
    let white = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::linear_rgb(60.0, 60.0, 60.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let place = |index: usize| uvec2(140 + 251 * index as u32, 200 + 83 * index as u32);
    // Metres that a pixel covers ten metres before the eye
    let pixel = 20.0 * 30f32.to_radians().tan() / 720.0;
    for (index, size) in SPARKS.into_iter().enumerate() {
        let square = world
            .resource_mut::<Assets<Mesh>>()
            .add(Rectangle::from_length(size as f32 * pixel));
        let at = (place(index).as_vec2() - vec2(640.0, 360.0)) * pixel;
        world.spawn((
            Mesh3d(square),
            MeshMaterial3d(white.clone()),
            Transform::from_xyz(at.x, -at.y, -10.0),
        ));
    }
    stage.play(3.0);
    stage.picture(path);
    let (pixels, columns) = seen(path);
    for (index, size) in SPARKS.into_iter().enumerate() {
        let center = place(index).as_vec2();
        // From beside the light, whose edges are smoothed, to where nothing of the glow is left
        let way = |turn: usize| {
            let direction = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 32.0);
            (0..60).map(move |step| {
                let at = (center + direction * (size as f32 * 0.71 + 4.0 + step as f32)).as_uvec2();
                (at.y * columns + at.x) as usize
            })
        };
        let rise = |turn: usize| {
            let mut least = f32::MAX;
            let rises = way(turn).map(|at| {
                least = least.min(pixels[at]);
                pixels[at] - least
            });
            rises.fold(0.0, f32::max)
        };
        let most = (0..32).map(rise).fold(0.0, f32::max);
        let outward: Vec<String> = (way(0).step_by(6))
            .map(|at| format!("{:.0}", pixels[at] * 255.0))
            .collect();
        let verdict = if most > EVEN {
            "IN DOTS OR STRIPES"
        } else {
            "as it should be"
        };
        println!(
            "{size:2} pixels wide, every 6 pixels to the right {}, rises by {:.0} of 255 at most, {verdict}",
            outward.join(" "),
            most * 255.0
        );
    }
}

/// How bright a picture is for the eye. The average of the darkest 5 % of its pixels, its middle, and the average of the brightest 2 %.
fn brightness(path: &str) -> [f32; 3] {
    let (mut pixels, _) = seen(path);
    pixels.sort_by(f32::total_cmp);
    let average = |pixels: &[f32]| pixels.iter().sum::<f32>() / pixels.len() as f32;
    let count = pixels.len();
    [
        average(&pixels[..count.div_ceil(20)]),
        pixels[count / 2],
        average(&pixels[count - count.div_ceil(50)..]),
    ]
}

/// How bright every pixel is for the eye: 0 is black, 1 is white, and a grey has the value that stands in the file. And how many of them there
/// are in a line.
fn seen(path: &str) -> (Vec<f32>, u32) {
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
    let bytes = image.data.as_deref().unwrap_or_default();
    let (pixels, _) = bytes.as_chunks::<4>();
    let pixels: Vec<f32> = pixels
        .iter()
        .map(|&[red, green, blue, _]| LinearRgba::from(Srgba::rgb_u8(red, green, blue)).luminance())
        .map(Srgba::gamma_function_inverse)
        .collect();
    assert!(!pixels.is_empty(), "{path}: no picture");
    (pixels, image.width())
}

/// Tells the costs of everything and of each part, in the order of the engine and with near things first. All of it is measured in turns,
/// because others use this machine as well, and its graphics card is faster at one moment than at another.
fn tell_cost(stage: &mut Stage, name: &str) {
    println!(
        "{name}: work of the graphics card for a frame, and how often it shades a pixel (nobody else disturbs this number),"
    );
    println!("  in the order of the engine -> with near things first");
    let tell = |what: &str, costs: [Vec<DVec2>; 2]| {
        let [before, after] = costs.map(|costs| middle(&costs));
        let (time, shaded) = ((before.x, after.x), (before.y, after.y));
        println!(
            "  {what:18} {:4.1} -> {:4.1} ms, {:5.2} -> {:5.2} times",
            time.0, time.1, shaded.0, shaded.1
        );
    };
    let orders = [Rings(Vec::new()), Rings::default()];
    let mut all = [Vec::new(), Vec::new()];
    for part in [
        "air",
        "leaves",
        "ground",
        "bark",
        "shadows",
        "fine shadows",
        "shadows of leaves",
    ] {
        let mut costs = [Vec::new(), Vec::new()];
        for _ in 0..5 {
            for (index, order) in orders.iter().enumerate() {
                stage.world().insert_resource(order.clone());
                let with = measure(stage);
                show(stage.world(), part, false);
                let without = measure(stage);
                show(stage.world(), part, true);
                all[index].push(with);
                costs[index].push(with - without);
            }
        }
        tell(part, costs);
    }
    tell("everything", all);
    // They are always there, so the graphics card tells their time itself.
    for (pass, what) in [
        ("pick", "what glows"),
        ("blur", "its blur"),
        ("finish", "edges and contrast"),
    ] {
        let path = DiagnosticPath::new(format!("render/{pass}/elapsed_gpu"));
        let time = stage.world().resource::<DiagnosticsStore>().get(&path);
        if let Some(time) = time.and_then(|time| time.average()) {
            println!("  {what:18} {time:.2} ms");
        }
    }
}

fn middle(costs: &[DVec2]) -> DVec2 {
    let middle = |one: fn(&DVec2) -> f64| {
        let mut numbers: Vec<f64> = costs.iter().map(one).collect();
        numbers.sort_by(f64::total_cmp);
        numbers[numbers.len() / 2]
    };
    dvec2(middle(|cost| cost.x), middle(|cost| cost.y))
}

fn show(world: &mut World, part: &str, is_shown: bool) {
    if part == "shadows" {
        for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
            sun.shadow_maps_enabled = is_shown;
        }
        return;
    }
    if part == "fine shadows" {
        let map = &mut world.resource_mut::<DirectionalLightShadowMap>();
        map.size = if is_shown { map.size * 2 } else { map.size / 2 };
        return;
    }
    if part == "shadows of leaves" {
        if is_shown {
            let hushed: Vec<Entity> = world.query_filtered::<Entity, With<Hushed>>().iter(world).collect();
            hushed.into_iter().for_each(|leaves| {
                world.entity_mut(leaves).remove::<(Hushed, NotShadowCaster)>();
            });
        } else {
            let mut casters = world.query_filtered::<(Entity, &Surface), Without<NotShadowCaster>>();
            let leaves = casters.iter(world).filter(|(_, surface)| **surface == Surface::Leaves);
            let leaves: Vec<Entity> = leaves.map(|(entity, _)| entity).collect();
            leaves.into_iter().for_each(|leaves| {
                world.entity_mut(leaves).insert((Hushed, NotShadowCaster));
            });
        }
        return;
    }
    let is_part = |name: Option<&Name>, surface: Option<&Surface>| match part {
        "air" => name.is_some_and(|name| name.as_str() == "Air"),
        "leaves" => surface == Some(&Surface::Leaves),
        "ground" => surface == Some(&Surface::Ground),
        _ => surface == Some(&Surface::Bark),
    };
    for (mut visibility, name, surface) in world
        .query::<(&mut Visibility, Option<&Name>, Option<&Surface>)>()
        .iter_mut(world)
    {
        if is_part(name, surface) {
            *visibility = if is_shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

/// Milliseconds that the graphics card works for a frame, and how often it shades every pixel of the picture for solid things and leaves.
fn measure(stage: &mut Stage) -> DVec2 {
    // The last change needs some frames to get there.
    stage.play(0.05);
    let before = worked();
    stage.play(0.15);
    dvec2((worked() - before) / 9.0, shaded(stage.world()))
}

fn shaded(world: &mut World) -> f64 {
    let path = DiagnosticPath::const_new("render/main_opaque_pass_3d/fragment_shader_invocations");
    let all = world.resource::<DiagnosticsStore>().get(&path);
    let all = all.and_then(|all| all.value()).unwrap_or_default();
    let cameras = &mut world.query_filtered::<&Camera, With<MainCamera>>();
    let size = cameras.iter(world).find_map(Camera::physical_target_size);
    all / size.unwrap_or(UVec2::ONE).as_dvec2().element_product()
}

/// Milliseconds that the graphics card has worked for this process, as Linux counts them for Intel and AMD. Otherwise 0.
fn worked() -> f64 {
    let files = std::fs::read_dir("/proc/self/fdinfo").into_iter().flatten().flatten();
    let texts = files.filter_map(|file| std::fs::read_to_string(file.path()).ok());
    let field = |text: &str, name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        line.trim_start_matches(':')
            .split_whitespace()
            .next()?
            .parse::<f64>()
            .ok()
    };
    // Several files can belong to one client.
    let mut clients = std::collections::BTreeMap::new();
    for text in texts {
        if let (Some(client), Some(time)) = (field(&text, "drm-client-id"), field(&text, "drm-engine-render")) {
            clients.insert(client as u64, time / 1e6);
        }
    }
    clients.values().sum()
}

fn camera(mut commands: Commands) {
    let lens = PerspectiveProjection {
        fov: 60f32.to_radians(),
        ..default()
    };
    commands.spawn((MainCamera, Camera3d::default(), Projection::Perspective(lens)));
}

/// Every mesh gets a draw call of its own. Otherwise the graphics card of a desktop computer takes many of them with one call.
fn draw_like_a_browser(mut commands: Commands, cameras: Query<Entity, With<MainCamera>>) {
    cameras.iter().for_each(|camera| {
        commands.entity(camera).insert(NoIndirectDrawing);
    });
}

/// Where the camera stands. Heights are above the ground.
fn views(forest: &Forest) -> Vec<View> {
    let land = &forest.land;
    let spot = |place: usize| land.sites[place].spot.unwrap_or_default();
    let (start, heart) = (spot(land.data.start()), spot(land.data.heart()));
    let above = |at: Vec2, height: f32| vec3(at.x, land.height(at.x, at.y) + height, at.y);
    let sun = Vec3::from(ts_quality::graphics().light.to_sun);
    let level = sun.xz().normalize();
    let mut views = Vec::new();
    let mut add = |name, eye, at, quality| views.push(View { name, eye, at, quality });
    let ahead = (heart - start).normalize();
    let ground = start - ahead * 5.0;
    add(
        "01-ground",
        above(ground, 2.8),
        above(start + ahead * 6.0, 2.4),
        Quality::Alto,
    );
    add(
        "02-ground-scaled",
        above(ground, 2.8),
        above(start + ahead * 6.0, 2.4),
        Quality::Basso,
    );
    add(
        "03-sun",
        above(start, 2.0),
        above(start, 2.0) + (sun * 0.75 + vec3(level.x, 0.1, level.y)) * 10.0,
        Quality::Alto,
    );
    let wild = vec2(38.0, 52.0);
    add(
        "04-wild",
        above(wild, 1.9),
        above(wild + vec2(-12.0, -14.0), 2.6),
        Quality::Alto,
    );
    add(
        "05-wild-sun",
        above(wild, 1.9),
        above(wild + level * 14.0, 6.5),
        Quality::Alto,
    );
    let floor = forest.routes.stops[1];
    let foot = vec2(floor.foot.x, floor.foot.z);
    let edge = (heart - foot).normalize();
    let height = floor.center.y - land.height(foot.x, foot.y);
    add(
        "06-platform",
        above(foot, height) + vec3(edge.x, 0.0, edge.y) * 2.4 + Vec3::Y * 2.3,
        above(foot + edge * 26.0, height - 1.5),
        Quality::Alto,
    );
    let bark = foot - edge * 3.2;
    add("07-bark", above(bark, 1.7), above(foot, 2.6), Quality::Alto);
    add(
        "08-floor",
        above(wild, 1.6),
        above(wild + vec2(-2.4, -2.0), 0.0),
        Quality::Alto,
    );
    let fangaia = land.data.places[1].center();
    add(
        "09-fangaia",
        above(fangaia + vec2(14.0, 14.0), 2.4),
        above(fangaia, 1.5),
        Quality::Alto,
    );
    let tana = land.data.places[3].center();
    add(
        "10-tana",
        above(tana + vec2(6.0, 20.0), 2.4),
        above(tana, 2.0),
        Quality::Alto,
    );
    add(
        "11-ceiba",
        above(heart + vec2(4.0, 25.0), 2.6),
        above(heart, 9.0),
        Quality::Alto,
    );
    add(
        "12-up",
        above(wild, 1.7),
        above(wild + vec2(-6.0, 3.0), 16.0),
        Quality::Alto,
    );
    views
}

/// Draws the forest as finely as the game does around this place. Only the largest meshes are in more pieces there.
fn draw(world: &mut World, forest: &Forest, eye: Vec3) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<Piece>>().iter(world).collect();
    old.into_iter().for_each(|entity| {
        world.despawn(entity);
    });
    let suns: Vec<Entity> = world
        .query_filtered::<Entity, With<DirectionalLight>>()
        .iter(world)
        .collect();
    for sun in suns {
        world
            .entity_mut(sun)
            .insert(RenderLayers::from_layers(&[0, SHADE_LAYER]));
    }
    let grid = forest.land.grid;
    let levels = &forest.land.data.levels;
    // Leaves throw the shade of this level at every distance.
    let shade = levels.iter().position(|level| level.shade.is_some());
    let mut parts = Parts::default();
    let mut fill = |cells: &[usize], center: Vec2, level: usize| {
        parts.clear(vec3(center.x, 0.0, center.y));
        for cell in cells {
            (0..STEPS).for_each(|step| forest.draw(*cell, step, level, &mut parts));
        }
        std::mem::take(&mut parts)
    };
    for block in 0..grid.block_count() {
        let distance = grid.block_distance(block, eye.xz());
        let Some(level) = levels.iter().position(|level| distance < level.reach) else {
            continue;
        };
        let cells: Vec<usize> = grid.cells_of(block).collect();
        let center = grid.block_center(block);
        // Close to the camera every cell has meshes of its own.
        let pieces: Vec<Parts> = if level == 0 {
            let center = |cell: usize| grid.cell_center(grid.cell(cell));
            cells.iter().map(|cell| fill(&[*cell], center(*cell), level)).collect()
        } else {
            vec![fill(&cells, center, level)]
        };
        for parts in &pieces {
            for layer in Layer::ALL {
                let casts = match layer {
                    Layer::Ground | Layer::Mud | Layer::Foliage => false,
                    Layer::Wood | Layer::Planks => levels[level].wood_casts,
                    Layer::Stone | Layer::Metal => levels[level].small_casts,
                };
                let surface = match layer {
                    Layer::Ground => Surface::Ground,
                    Layer::Wood => Surface::Bark,
                    Layer::Foliage => Surface::Leaves,
                    Layer::Stone => Surface::Stone,
                    Layer::Mud => Surface::Mud,
                    Layer::Metal => Surface::Metal,
                    Layer::Planks => Surface::Planks,
                };
                let piece = spawn(world, parts.get(layer), parts.get(layer).origin, surface, casts);
                // As in the game: whatever is not close gets the simpler shader.
                if let Some(mut piece) = piece.filter(|_| level > 0) {
                    piece.insert(Coarse);
                }
            }
        }
        if let Some(shade) = shade.filter(|shade| level <= *shade) {
            let parts = fill(&cells, center, shade);
            for cover in Cover::ALL {
                let cover = parts.cover(cover);
                if let Some(mut piece) = spawn(world, cover, cover.origin, Surface::Leaves, true) {
                    piece.insert(RenderLayers::layer(SHADE_LAYER));
                }
            }
        }
    }
    let seed = forest.land.data.seed;
    let swings = forest
        .routes
        .swings
        .iter()
        .map(|swing| (swing.anchor, swing.length, None));
    let ladders = forest.routes.ladders.iter();
    let ladders = ladders.map(|ladder| (ladder.anchor, ladder.length, Some(ladder.out.perp())));
    for (index, (anchor, length, rungs)) in swings.chain(ladders).enumerate() {
        let vine = GrabVine::new(length, rungs, seed ^ index as u64, 0);
        spawn(world, &vine.geometry, anchor, Surface::GrabVine, false);
    }
}

fn spawn<'a>(
    world: &'a mut World,
    geometry: &Geometry,
    place: Vec3,
    surface: Surface,
    casts: bool,
) -> Option<EntityWorldMut<'a>> {
    if geometry.triangles() == 0 {
        return None;
    }
    let mut color = Mesh::ATTRIBUTE_COLOR;
    color.format = VertexFormat::Unorm8x4;
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, geometry.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, geometry.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, geometry.uvs.clone())
        .with_inserted_attribute(color, VertexAttributeValues::Unorm8x4(geometry.colors.clone()))
        .with_inserted_indices(Indices::U32(geometry.indices.clone()));
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let mut piece = world.spawn((Piece, surface, Mesh3d(mesh), Transform::from_translation(place)));
    if !casts {
        piece.insert(NotShadowCaster);
    }
    Some(piece)
}
