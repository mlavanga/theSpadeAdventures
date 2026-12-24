//! Pictures of the forest in its light, without a window: `cargo run -p ts_render --example light -- [name ...]`.
//!
//! They are saved in `artifacts/B/light`. The forest is that of the game, drawn once for every picture. With `cost` as the first name
//! there are no pictures: it prints how long the graphics card works for a frame, and how long without its most expensive parts.

use bevy::asset::RenderAssetUsages;
use bevy::light::{DirectionalLightShadowMap, NotShadowCaster};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use ts_contracts::{AppState, Loading, MainCamera, Options, Stage, Surface};
use ts_core::Quality;
use ts_flora::{Forest, Geometry, GrabVine, Layer, Parts, STEPS};
use ts_render::RenderPlugin;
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

struct View {
    name: &'static str,
    eye: Vec3,
    at: Vec3,
    quality: Quality,
}

fn main() {
    let mut wanted: Vec<String> = std::env::args().skip(1).collect();
    let is_cost = wanted.first().is_some_and(|name| name == "cost");
    if is_cost {
        wanted.remove(0);
    }
    let mut stage = Stage::new(|app| {
        app.add_plugins((RenderPlugin, materials::MaterialsPlugin))
            .add_systems(PreStartup, camera);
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
        stage.play(1.0);
        if is_cost {
            tell_cost(&mut stage, view.name);
            continue;
        }
        stage.picture(format!("artifacts/B/light/{}.png", view.name));
        println!("artifacts/B/light/{}.png", view.name);
    }
}

/// Milliseconds per frame, once with everything and once without each part.
fn tell_cost(stage: &mut Stage, name: &str) {
    let mut line = format!("{name}: {:.1} ms", measure(stage));
    for part in [
        "air",
        "leaves",
        "ground",
        "bark",
        "shadows",
        "fine shadows",
        "shadows of leaves",
    ] {
        show(stage.world(), part, false);
        line += &format!(", without {part} {:.1}", measure(stage));
        show(stage.world(), part, true);
    }
    println!("{line}, all again {:.1}", measure(stage));
}

fn show(world: &mut World, part: &str, is_shown: bool) {
    if part == "shadows" {
        for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
            sun.shadow_maps_enabled = is_shown;
        }
        return;
    }
    if part == "fine shadows" {
        world.insert_resource(DirectionalLightShadowMap {
            size: if is_shown { 2048 } else { 1024 },
        });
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

fn measure(stage: &mut Stage) -> f64 {
    stage.play(0.1);
    let mut times = [0; 7].map(|_| {
        let before = worked();
        stage.play(0.25);
        (worked() - before) / 15.0
    });
    // Others use the graphics card as well, so the middle one counts.
    times.sort_by(f64::total_cmp);
    times[3]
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

/// Draws the forest as finely as the game does around this place.
fn draw(world: &mut World, forest: &Forest, eye: Vec3) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<Piece>>().iter(world).collect();
    old.into_iter().for_each(|entity| {
        world.despawn(entity);
    });
    let grid = forest.land.grid;
    let levels = &forest.land.data.levels;
    let mut parts = Parts::default();
    for block in 0..grid.block_count() {
        let distance = grid.block_distance(block, eye.xz());
        let Some(level) = levels.iter().position(|level| distance < level.reach) else {
            continue;
        };
        let center = grid.block_center(block);
        parts.clear(vec3(center.x, 0.0, center.y));
        for cell in grid.cells_of(block) {
            (0..STEPS).for_each(|step| forest.draw(cell, step, level, &mut parts));
        }
        for layer in Layer::ALL {
            let casts = match layer {
                Layer::Ground | Layer::Mud => false,
                Layer::Wood | Layer::Planks => levels[level].wood_casts,
                _ => levels[level].small_casts,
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
            spawn(world, parts.get(layer), parts.get(layer).origin, surface, casts);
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

fn spawn(world: &mut World, geometry: &Geometry, place: Vec3, surface: Surface, casts: bool) {
    if geometry.triangles() == 0 {
        return;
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
}
