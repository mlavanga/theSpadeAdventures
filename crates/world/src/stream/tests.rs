use std::any::TypeId;
use std::f32::consts::TAU;

use bevy::camera::CameraPlugin;
use bevy::camera::visibility::{CascadesVisibleEntities, VisibleEntities};
use bevy::gizmos::GizmoAsset;
use bevy::light::cluster::GlobalClusterSettings;
use bevy::light::{CascadeShadowConfigBuilder, LightPlugin};
use bevy::mesh::MeshPlugin;
use bevy::state::app::StatesPlugin;
use ts_contracts::{ContractsPlugin, Loading, Realm};
use ts_core::Rng;

use super::*;
use crate::WorldPlugin;

/// The game without a screen, with the camera and the sun of the experiments: one shadow map that reaches 36 m.
fn game() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        TransformPlugin,
        AssetPlugin::default(),
        MeshPlugin,
        CameraPlugin,
        LightPlugin,
        ContractsPlugin,
        WorldPlugin,
    ));
    app.init_asset::<Image>().init_asset::<GizmoAsset>();
    app.insert_resource(GlobalClusterSettings {
        supports_storage_buffers: false,
        clustered_decals_are_usable: false,
        gpu_clustering: None,
        max_uniform_buffer_clusterable_objects: 204,
        view_cluster_bindings_max_indices: 16384,
    });
    app.world_mut().spawn((
        Camera3d::default(),
        MainCamera,
        Projection::Perspective(PerspectiveProjection {
            fov: TAU / 6.0,
            aspect_ratio: 16.0 / 9.0,
            ..default()
        }),
    ));
    app.world_mut().spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 36.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(Vec3::new(0.44, -0.788, 0.43), Vec3::Y),
    ));
    for _ in 0..2000 {
        app.update();
        if app.world().resource::<Loading>().is_done() {
            app.update();
            app.update();
            assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Title);
            return app;
        }
    }
    panic!("the forest is never ready");
}

fn look(app: &mut App, from: Vec3, at: Vec3) {
    let mut cameras = app.world_mut().query_filtered::<&mut Transform, With<MainCamera>>();
    for mut camera in cameras.iter_mut(app.world_mut()) {
        *camera = Transform::from_translation(from).looking_at(at, Vec3::Y);
    }
}

/// Goes on until everything around the camera is as fine as it should be.
fn settle(app: &mut App) {
    for _ in 0..4000 {
        app.update();
        let streamer = app.world().resource::<Streamer>();
        if streamer.job.is_none() && streamer.next_job().is_none() {
            // The last mesh appears after its delivery, and the light follows the camera a frame later.
            (0..DELIVERY + 3).for_each(|_| app.update());
            return;
        }
    }
    panic!("the forest is never complete");
}

/// Draw calls and triangles of the picture and of the shadow map.
fn load(app: &mut App) -> [(usize, usize); 2] {
    let world = app.world_mut();
    let total = |world: &World, entities: &[Entity]| {
        let meshes = world.resource::<Assets<Mesh>>();
        let mesh = |entity: &Entity| meshes.get(&world.get::<Mesh3d>(*entity)?.0);
        let sizes = entities
            .iter()
            .filter_map(mesh)
            .map(|mesh| mesh.indices().map_or(0, |indices| indices.len() / 3));
        sizes.fold((0, 0), |(draws, triangles), more| (draws + 1, triangles + more))
    };
    let (eye, seen) = world
        .query::<(Entity, &VisibleEntities)>()
        .iter(world)
        .map(|(eye, seen)| (eye, seen.get(TypeId::of::<Mesh3d>()).to_vec()))
        .next()
        .expect("a camera");
    let shadows: Vec<Entity> = world
        .query::<&CascadesVisibleEntities>()
        .iter(world)
        .filter_map(|cascades| cascades.entities.get(&eye))
        .flatten()
        .flat_map(|cascade| cascade.entities.iter().copied())
        .collect();
    [total(world, &seen), total(world, &shadows)]
}

/// Every block that can be in view is drawn, and with meshes that exist.
fn assert_whole(app: &App) {
    let streamer = app.world().resource::<Streamer>();
    for block in 0..streamer.blocks.len() {
        if streamer.suitable(block).is_none() {
            continue;
        }
        let shown = streamer.blocks[block].shown.expect("a hole in the forest");
        let built = streamer.blocks[block].built[shown]
            .as_ref()
            .expect("a level that does not exist");
        assert!(!built.entities.is_empty());
        for entity in &built.entities {
            assert_eq!(app.world().get::<Visibility>(*entity), Some(&Visibility::Inherited));
        }
    }
}

#[test]
fn from_everywhere_the_forest_is_cheap_enough() {
    let mut app = game();
    let mut rng = Rng::new(2, "viewpoints");
    let solids = &app.world().resource::<Realm>().solids;
    let floors: Vec<Vec3> = solids.floors().iter().map(|floor| floor.center).collect();
    let views: Vec<Vec3> = (0..40)
        .map(|i| {
            if i % 2 == 0 {
                let (x, z) = (rng.range(-120.0, 120.0), rng.range(-120.0, 120.0));
                Vec3::new(x, solids.ground(x, z) + 2.5, z)
            } else {
                floors[rng.below(floors.len())] + rng.heading() * 4.5 + Vec3::Y * 2.8
            }
        })
        .collect();
    let mut worst = (0, 0);
    for eye in views {
        let at = eye + rng.heading() + Vec3::Y * rng.range(-0.5, 0.2);
        look(&mut app, eye, at);
        settle(&mut app);
        assert_whole(&app);
        let [picture, shadow] = load(&mut app);
        let (draws, triangles) = (picture.0 + shadow.0, picture.1 + shadow.1);
        println!(
            "{eye:.0}: {draws} draws ({} in the shadow), {triangles} triangles ({})",
            shadow.0, shadow.1
        );
        assert!(shadow.0 > 0, "there is a shadow");
        worst = (worst.0.max(draws), worst.1.max(triangles));
    }
    println!("at most {worst:?}");
    assert!(worst.0 <= 250, "{} draw calls", worst.0);
    assert!(worst.1 <= 600_000, "{} triangles", worst.1);
}

#[test]
fn at_full_speed_there_is_never_a_hole() {
    const SPEED: f32 = 15.0;
    let mut app = game();
    // Bends through the whole area, close to the ground.
    let bends = [
        (0.0, 90.0),
        (110.0, 60.0),
        (60.0, 10.0),
        (-110.0, 40.0),
        (-60.0, -50.0),
        (20.0, -20.0),
        (110.0, -100.0),
        (-20.0, -90.0),
    ];
    let bends = bends.map(Vec2::from);
    let (mut most, mut frames, mut fine, mut sent) = (0, 0, 0, 0);
    // The camera comes from far away. Until its new surroundings are there, as much as possible goes out in every frame.
    let mut is_running = false;
    for pair in bends.windows(2) {
        let steps = (pair[0].distance(pair[1]) / SPEED * 60.0) as usize;
        for step in 0..steps {
            let at = pair[0].lerp(pair[1], step as f32 / steps as f32);
            let eye = Vec3::new(at.x, 8.0, at.y);
            let ahead = pair[1] - pair[0];
            look(&mut app, eye, eye + Vec3::new(ahead.x, 0.0, ahead.y));
            app.update();
            assert_whole(&app);
            let streamer = app.world().resource::<Streamer>();
            most = most.max(streamer.bytes());
            if is_running {
                sent = sent.max(streamer.sent);
            }
            is_running |= frames > 0 && !streamer.has_jumped;
            frames += 1;
            fine += usize::from(streamer.blocks[streamer.below()].shown == Some(0));
        }
    }
    println!(
        "{} MB of meshes at most, once in memory and once on the graphics card",
        most / 1_000_000
    );
    println!("{fine} of {frames} frames with full detail under the camera, at most {sent} bytes sent in one of them");
    assert!(2 * most < 500_000_000, "{most} bytes");
    let most = 1000.0 * app.world().resource::<Streamer>().rules.sent;
    assert!(sent as f32 <= most, "{sent} bytes in one frame");
}

/// The graphics card gets everything in small pieces, however much grows in a block.
#[test]
fn no_mesh_is_larger_than_what_may_be_sent_in_a_frame() {
    let mut app = game();
    settle(&mut app);
    let world = app.world_mut();
    let most = 1000.0 * world.resource::<Streamer>().rules.sent;
    let meshes: Vec<_> = world.query::<&Mesh3d>().iter(world).map(|mesh| mesh.id()).collect();
    let assets = world.resource::<Assets<Mesh>>();
    let size =
        |mesh: &Mesh| Geometry::bytes_of((mesh.count_vertices(), mesh.indices().map_or(0, |indices| indices.len())));
    let sizes: Vec<usize> = meshes.iter().filter_map(|mesh| assets.get(*mesh)).map(size).collect();
    let largest = sizes.iter().max().copied().unwrap_or_default();
    println!("{} meshes, the largest one has {largest} bytes", sizes.len());
    assert!(sizes.len() > 500 && largest as f32 <= most, "{largest} bytes");
}

#[test]
fn a_piece_that_does_not_fit_waits_for_the_next_frame() {
    let mut pace = Pace::default();
    let (draw, other) = (Piece::Draw(3, 1), Piece::Draw(4, 1));
    let send = |vertices: usize| Piece::Send(1, (vertices, 0), true);
    // One slow cell is enough to be careful with the next ones, and careful for some time.
    [0.2, 1.1, 0.1]
        .into_iter()
        .for_each(|took| pace.learn(0, draw, took, 2.0));
    assert!((0.9..=1.1).contains(&pace.expected(0, draw)));
    assert_eq!(
        (pace.expected(1, draw), pace.expected(0, other)),
        (0.0, 0.0),
        "every kind for itself"
    );
    (0..60).for_each(|_| pace.learn(0, draw, 0.1, 2.0));
    assert!(pace.expected(0, draw) < 0.12, "but not for ever");
    // Another program had the processor.
    pace.learn(0, other, 40.0, 2.0);
    assert_eq!(pace.expected(0, other), 2.0);
    // What is not there takes no time and says nothing about the next one. Three things take three times as long as one.
    (0..60).for_each(|_| pace.learn(1, Piece::Draw(5, 0), 0.0, 2.0));
    pace.learn(1, Piece::Draw(5, 2), 0.8, 2.0);
    (0..60).for_each(|_| pace.learn(1, Piece::Draw(5, 0), 0.0, 2.0));
    assert_eq!(pace.expected(1, Piece::Draw(5, 0)), 0.0);
    assert!((pace.expected(1, Piece::Draw(5, 3)) - 1.2).abs() < 1e-4);
    // Twice the bytes take twice the time.
    pace.learn(0, send(5000), 0.5, 2.0);
    assert!((pace.expected(2, send(10_000)) - 1.0).abs() < 1e-4);

    let mut app = game();
    let mut streamer = app.world_mut().resource_mut::<Streamer>();
    streamer.pace = pace;
    streamer.sent = 0;
    // It also has to fit if it takes half as long again.
    assert!(streamer.fits(other, 0, 3.0, 250.0) && !streamer.fits(other, 0, 2.9, 250.0));
    assert!(streamer.fits(send(6000), 0, 2.0, 250.0) && !streamer.fits(send(6000), 0, 0.8, 250.0));
    streamer.sent = 100_000;
    assert!(!streamer.fits(send(6000), 0, 2.0, 250.0), "316 kB in one frame");
}

/// Creating and removing meshes once came on top of the two milliseconds, in every frame that the work had filled up to there.
#[test]
fn nothing_is_left_for_later_when_the_clock_stops() {
    let mut system = IntoSystem::into_system(stream);
    system.initialize(&mut World::new());
    assert!(!system.has_deferred());
}

#[test]
fn after_a_jump_the_surroundings_are_there_within_two_seconds() {
    let mut app = game();
    let surroundings = |app: &App| app.world().resource::<Surroundings>().0;
    settle(&mut app);
    assert_eq!(surroundings(&app), 1.0);
    let altars = app.world().resource::<Realm>().places.altars.clone();
    for altar in altars.iter().skip(1) {
        let eye = *altar + Vec3::Y * 3.0;
        look(&mut app, eye, eye + Vec3::X);
        app.update();
        assert!(surroundings(&app) < 1.0, "what is missing is known at once");
        let mut frames = 1;
        while surroundings(&app) < 1.0 {
            app.update();
            frames += 1;
            assert!(frames < 120, "{} after two seconds", surroundings(&app));
        }
        println!("complete after {frames} frames");
        (0..DELIVERY).for_each(|_| app.update());
        assert_whole(&app);
        let streamer = app.world().resource::<Streamer>();
        assert_eq!(streamer.blocks[streamer.below()].shown, Some(0));
        assert!(!streamer.has_jumped, "from now on it takes its time");
    }
}

#[test]
fn weak_and_strong_machines_get_less_and_more() {
    let mut app = game();
    let eye = Vec3::new(30.0, 6.0, 40.0);
    look(&mut app, eye, Vec3::ZERO);
    let [weak, normal, strong] = [0.5, 1.0, 3.0].map(|reach| {
        app.world_mut().resource_mut::<Detail>().reach = reach;
        settle(&mut app);
        assert_whole(&app);
        let streamer = app.world().resource::<Streamer>();
        println!("{} MB, {} m saved", streamer.bytes() / 1_000_000, streamer.saved);
        assert!(2 * streamer.bytes() < 500_000_000, "the memory is limited");
        assert_eq!(
            streamer.blocks[streamer.below()].shown,
            Some(0),
            "what is near goes first"
        );
        let [picture, shadow] = load(&mut app);
        (picture.0 + shadow.0, picture.1 + shadow.1)
    });
    println!("{weak:?} {normal:?} {strong:?}");
    assert!(weak.0 < normal.0 && normal.0 < strong.0);
    assert!(weak.1 < normal.1 && normal.1 < strong.1);
}

/// The hero runs, the camera follows him, and blocks change their level around him all the time. From lit places in view the way to the
/// sun must meet the same leaves in every frame.
#[test]
fn the_shade_of_the_leaves_stays_the_same_on_a_run() {
    const SPEED: f32 = 6.0;
    let mut app = game();
    let mut rng = Rng::new(7, "rays");
    let to_sun = Vec3::new(-0.44, 0.788, -0.43).normalize();
    let (from, to) = (Vec2::new(-10.0, 88.0), Vec2::new(42.0, -66.0));
    let steps = (from.distance(to) / SPEED * 60.0) as usize;
    // The camera has come from far away, so the surroundings have to be there first.
    look(&mut app, Vec3::new(from.x, 2.0, from.y), Vec3::new(to.x, 2.0, to.y));
    settle(&mut app);
    let (mut met, mut changes, mut before) = (0, 0, Vec::<bool>::new());
    for step in 0..steps {
        let at = from.lerp(to, step as f32 / steps as f32);
        // He looks around while he runs.
        let way = Vec2::from_angle(0.004 * step as f32);
        let ground = app.world().resource::<Realm>().solids.ground(at.x, at.y);
        let eye = Vec3::new(at.x, ground + 2.8, at.y);
        let ahead = Vec3::new(way.x, -0.15, way.y).normalize();
        look(&mut app, eye, eye + ahead);
        app.update();
        let streamer = app.world().resource::<Streamer>();
        // Which blocks are drawn at the finest level.
        let near: Vec<bool> = streamer.blocks.iter().map(|block| block.shown == Some(0)).collect();
        changes += near.iter().zip(&before).filter(|(now, before)| now != before).count();
        before = near;
        if step % 6 > 0 {
            continue;
        }
        let forest = &app.world().resource::<Woods>().0;
        let throws = |entity: &Entity| app.world().get::<Visibility>(*entity) == Some(&Visibility::Inherited);
        for _ in 0..80 {
            // A place on the ground, in view and near enough for shadows.
            let aside = ahead.cross(Vec3::Y) * rng.range(-0.95, 0.95) * 36.0;
            let place = eye + (ahead.with_y(0.0).normalize() * 35.0 + aside) * rng.range(0.05, 0.98);
            let place = place.with_y(app.world().resource::<Realm>().solids.ground(place.x, place.z));
            for block in 0..streamer.blocks.len() {
                let trees = streamer.grid.cells_of(block).flat_map(|cell| &forest.cells[cell].trees);
                let is_shaded = trees.flat_map(|tree| &tree.twigs).any(|twig| {
                    let way = twig.from + 0.5 * twig.way - place;
                    way.dot(to_sun) > 0.0 && way.cross(to_sun).length() < 0.2 * twig.way.length()
                });
                if !is_shaded {
                    continue;
                }
                met += 1;
                assert_eq!(streamer.caster(block, Layer::Foliage), Some(1), "always the same level");
                let built = streamer.blocks[block].built[1].as_ref().expect("its shade is built");
                let bounds = |twin: &Entity| {
                    let bounds = app.world().get::<bevy::camera::primitives::Aabb>(*twin);
                    *bounds.expect("bounds")
                };
                let covers = built.twins.iter().filter(|twin| {
                    let shade = app.world().get::<Shade>(**twin).expect("a twin");
                    // The plants on the ground are flat, except where the ridge begins.
                    shade.layer == Layer::Foliage && bounds(twin).half_extents.y > 8.0
                });
                // There the crowns are higher than the plants.
                let top = |twin: &Entity| bounds(twin).center.y + bounds(twin).half_extents.y;
                let crowns = covers.max_by(|a, b| top(a).total_cmp(&top(b)));
                assert!(
                    crowns.is_some_and(throws),
                    "at {eye:.1} the leaves over {place:.1} throw their shade"
                );
            }
        }
    }
    println!("{met} times leaves between a place in view and the sun, {changes} changes of the picture close by");
    assert!(met > 5_000 && changes > 20, "{met} times leaves, {changes} changes");
}

/// Whatever is drawn throws no shade itself, and a block throws each kind of shade from one level only.
#[test]
fn the_sun_sees_every_block_once() {
    let mut app = game();
    look(&mut app, Vec3::new(20.0, 6.0, 50.0), Vec3::ZERO);
    settle(&mut app);
    let world = app.world_mut();
    let drawn = world.query_filtered::<Entity, (With<Chunk>, Without<NotShadowCaster>)>();
    assert_eq!({ drawn }.iter(world).count(), 0);
    let mut levels = std::collections::BTreeMap::new();
    for (shade, visibility) in world.query::<(&Shade, &Visibility)>().iter(world) {
        if *visibility == Visibility::Inherited {
            let level = *levels.entry((shade.block, shade.layer as usize)).or_insert(shade.level);
            assert_eq!(level, shade.level, "{shade:?} is not alone");
        }
    }
    let [near, far] = [0, 1].map(|wanted| levels.values().filter(|level| **level == wanted).count());
    assert!(near > 0 && far > 0, "{near} near and {far} far shadows");
}
