use std::any::TypeId;
use std::collections::BTreeMap;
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
use ts_worldgen::WorldData;

use super::*;
use crate::{Map, WorldPlugin};

/// How much is built in a frame is a matter of milliseconds. Tests run beside compilers and other tests, and what they find out must not depend
/// on them: here every byte takes its time. `drawn`: so many bytes has the piece added to what is drawn.
///
/// Measured on 24 December 2026 by the jumps of the test below: while six others worked on the laptop of the game, a million bytes took it
/// about 8.5 ms. Here it takes half as long again. There is no hole at 25 ms either, but then the finest level comes late.
pub(super) fn pay(clock: &Clock, piece: Piece, drawn: usize) {
    /// Milliseconds for every piece, for a million bytes that are drawn, and for a million that become meshes.
    const COSTS: [f32; 3] = [0.01, 12.0, 4.0];
    let [always, draw, send] = COSTS;
    let bytes = match piece {
        Piece::Draw(..) => drawn as f32 * draw,
        Piece::Send(..) => piece.bytes() as f32 * send,
    };
    let Clock::Pretended(passed) = clock;
    passed.set(passed.get() + always + bytes / 1e6);
}

/// Whatever comes before the building takes a little of every frame.
pub(super) fn clock() -> Clock {
    Clock::Pretended(0.2.into())
}

/// Bytes of all that is drawn and not a mesh yet.
pub(super) fn piled(streamer: &Streamer) -> usize {
    (0..PILES).map(|pile| bytes_of(pile, streamer.pile(pile).end())).sum()
}

/// The game without a screen, with the camera and the sun of the experiments: one shadow map that reaches 36 m.
fn game(map: WorldData) -> App {
    let mut app = App::new();
    app.insert_resource(Map(map));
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

/// The meshes that the camera sees, and those that are in the shadow map.
fn seen(world: &mut World) -> [Vec<Entity>; 2] {
    let (eye, seen) = world
        .query::<(Entity, &VisibleEntities)>()
        .iter(world)
        .map(|(eye, seen)| (eye, seen.get(TypeId::of::<Mesh3d>()).to_vec()))
        .next()
        .expect("a camera");
    let shadows = world
        .query::<&CascadesVisibleEntities>()
        .iter(world)
        .filter_map(|cascades| cascades.entities.get(&eye))
        .flatten()
        .flat_map(|cascade| cascade.entities.iter().copied())
        .collect();
    [seen, shadows]
}

/// Draw calls and triangles of the picture and of the shadow map.
fn load(app: &mut App) -> [(usize, usize); 2] {
    let world = app.world_mut();
    seen(world).map(|entities| {
        let meshes = world.resource::<Assets<Mesh>>();
        let mesh = |entity: &Entity| meshes.get(&world.get::<Mesh3d>(*entity)?.0);
        let sizes = entities
            .iter()
            .filter_map(mesh)
            .map(|mesh| mesh.indices().map_or(0, |indices| indices.len() / 3));
        sizes.fold((0, 0), |(draws, triangles), more| (draws + 1, triangles + more))
    })
}

/// What a view is spent on: draw calls and triangles of every surface at every level, in the picture and in the shadow map.
fn census(app: &mut App) -> String {
    let world = app.world_mut();
    let mut levels = BTreeMap::new();
    for block in &world.resource::<Streamer>().blocks {
        for (level, built) in block.built.iter().enumerate() {
            let entities = built.iter().flat_map(|built| built.entities.iter().chain(&built.twins));
            levels.extend(entities.map(|entity| (*entity, level)));
        }
    }
    let [picture, shadow] = seen(world);
    let mut counts = BTreeMap::<String, (usize, usize)>::new();
    let meshes = world.resource::<Assets<Mesh>>();
    for (what, entities) in [("picture", picture), ("shadow", shadow)] {
        for entity in entities {
            let level = levels.get(&entity).map_or("-".to_string(), usize::to_string);
            let surface = world
                .get::<Surface>(entity)
                .map_or("?".to_string(), |surface| format!("{surface:?}"));
            let mesh = world.get::<Mesh3d>(entity).and_then(|mesh| meshes.get(&mesh.0));
            let triangles = mesh.and_then(Mesh::indices).map_or(0, |indices| indices.len() / 3);
            let count = counts.entry(format!("{what} {level} {surface}")).or_default();
            *count = (count.0 + 1, count.1 + triangles);
        }
    }
    let counts = counts
        .iter()
        .map(|(what, (draws, triangles))| format!("\n  {what:<18}{draws:>4}{triangles:>8}"));
    counts.collect()
}

/// Every block that can be in view is drawn, and with meshes that exist.
fn assert_whole(app: &App) {
    let streamer = app.world().resource::<Streamer>();
    for block in 0..streamer.blocks.len() {
        if streamer.suitable(block).is_none() {
            continue;
        }
        let shown = streamer.blocks[block].shown;
        let shown = shown.unwrap_or_else(|| panic!("a hole in the forest {:.0} m away", streamer.distance(block)));
        let built = streamer.blocks[block].built[shown]
            .as_ref()
            .expect("a level that does not exist");
        assert!(!built.entities.is_empty());
        for entity in &built.entities {
            assert_eq!(app.world().get::<Visibility>(*entity), Some(&Visibility::Inherited));
        }
    }
}

/// Draw calls and triangles at all places and at 40 other points. None may cost more than the graphics card can do.
#[test]
fn from_everywhere_the_forest_is_cheap_enough() {
    let map = WorldData::of_the_game();
    let mut rng = Rng::new(2, "viewpoints");
    let half = 0.5 * map.side - 20.0;
    let places: Vec<Vec2> = map
        .places
        .iter()
        .map(|place| place.center() + Vec2::new(3.0, 5.0))
        .collect();
    let mut app = game(map);
    let solids = &app.world().resource::<Realm>().solids;
    let floors: Vec<Vec3> = solids.floors().iter().map(|floor| floor.center).collect();
    let others = (0..40).map(|i| {
        if i % 2 == 0 {
            let (x, z) = (rng.range(-half, half), rng.range(-half, half));
            Vec3::new(x, solids.ground(x, z) + 2.5, z)
        } else {
            floors[rng.below(floors.len())] + rng.heading() * 4.5 + Vec3::Y * 2.8
        }
    });
    let mut views: Vec<Vec3> = others.collect();
    views.extend(
        places
            .iter()
            .map(|at| Vec3::new(at.x, solids.ground(at.x, at.y) + 2.8, at.y)),
    );
    let mut worst = [(0, String::new()), (0, String::new())];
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
        for (worst, cost) in worst.iter_mut().zip([draws, triangles]) {
            if cost > worst.0 {
                *worst = (cost, format!("{eye:.0} {}", census(&mut app)));
            }
        }
    }
    let [(draws, dearest), (triangles, largest)] = worst;
    println!("at most {draws} draws: {dearest}");
    println!("at most {triangles} triangles: {largest}");
    assert!(draws <= 250, "{draws} draw calls");
    assert!(triangles <= 600_000, "{triangles} triangles");
}

/// Turns the view all the way round where the forest costs most: around the hero on a platform and on a vine, with the lens that opens at full
/// speed, because it is still open when a hero lands. A block keeps its finer level for a few metres longer, so a view costs more if the camera
/// comes from somewhere near, and the test above, which jumps from view to view, does not notice.
///
/// The places come from all platforms and vines of the map, measured in turns of 36 steps on 26 December 2026 (review and repair of W7): those
/// with the most triangles and those with the most draw calls.
#[test]
fn whoever_turns_round_finds_the_forest_cheap_enough_as_well() {
    /// What the camera looks at, half a metre above the head of the hero, and how many degrees it looks down.
    const TURNS: [(Vec3, f32); 10] = [
        (Vec3::new(16.119, 12.86, -223.095), 17.0),
        (Vec3::new(27.723, 13.46, -230.651), 17.0),
        (Vec3::new(-190.5, 13.06, 47.179), 17.0),
        (Vec3::new(-176.385, 12.66, 53.919), 17.0),
        (Vec3::new(-143.09, 13.06, -40.409), 17.0),
        (Vec3::new(-221.6, 12.4, -188.7), 6.0),
        (Vec3::new(-228.5, 12.4, -188.3), 6.0),
        (Vec3::new(15.5, 12.8, -184.8), 6.0),
        (Vec3::new(-144.143, 12.56, -11.454), 6.0),
        (Vec3::new(-235.109, 12.06, 17.035), 6.0),
    ];
    const LENS: f32 = 69.0;
    const STEPS: usize = 36;
    let mut app = game(WorldData::of_the_game());
    let mut lenses = app.world_mut().query::<&mut Projection>();
    for mut projection in lenses.iter_mut(app.world_mut()) {
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.fov = LENS.to_radians();
        }
    }
    let mut dearest = Vec::new();
    for (at, down) in TURNS {
        let mut worst = (0, 0, 0);
        for step in 0..2 * STEPS {
            let around = Quat::from_rotation_y((step as f32 + 0.5) / STEPS as f32 * TAU);
            let ahead = around * Quat::from_rotation_x(-down.to_radians()) * Vec3::NEG_Z;
            look(&mut app, at - 5.5 * ahead, at);
            settle(&mut app);
            assert_whole(&app);
            // The first time round only brings the forest to where it is when somebody has looked around.
            if step >= STEPS {
                let [picture, shadow] = load(&mut app);
                worst.0 = worst.0.max(picture.0 + shadow.0);
                if picture.1 + shadow.1 > worst.1 {
                    (worst.1, worst.2) = (picture.1 + shadow.1, step);
                }
            }
        }
        println!(
            "{at:.0}: at most {} draws, {} triangles (step {})",
            worst.0, worst.1, worst.2
        );
        dearest.push(worst);
    }
    let draws = dearest.iter().map(|worst| worst.0).max().unwrap_or_default();
    let triangles = dearest.iter().map(|worst| worst.1).max().unwrap_or_default();
    assert!(draws <= 250, "{draws} draw calls");
    assert!(triangles <= 600_000, "{triangles} triangles");
}

/// The way of the story, close to the ground and faster than any hero: from the pond of the village to Fangaia, Cantiere, Tana, and back to
/// the great tree.
#[test]
fn at_full_speed_there_is_never_a_hole() {
    const SPEED: f32 = 15.0;
    let mut app = game(WorldData::of_the_game());
    let bends = [
        (-86.0, 278.0),
        (-222.0, 40.0),
        (222.0, 30.0),
        (14.0, -224.0),
        (0.0, 0.0),
    ]
    .map(Vec2::from);
    let (mut most, mut frames, mut fine, mut sent) = (0, 0, 0, 0);
    // The camera comes from far away, and the game shows nothing before the new surroundings are there. Then it sets out at once.
    let first = Vec3::new(bends[0].x, 8.0, bends[0].y);
    look(&mut app, first, first + Vec3::X);
    app.update();
    while app.world().resource::<Streamer>().has_jumped {
        app.update();
    }
    for pair in bends.windows(2) {
        let steps = (pair[0].distance(pair[1]) / SPEED * 60.0) as usize;
        for step in 0..steps {
            let at = pair[0].lerp(pair[1], step as f32 / steps as f32);
            let eye = Vec3::new(at.x, 8.0, at.y);
            let ahead = pair[1] - pair[0];
            look(&mut app, eye, eye + Vec3::new(ahead.x, 0.0, ahead.y));
            app.update();
            assert_whole(&app);
            if frames % 60 == 0 {
                assert_only_near(&mut app);
            }
            let streamer = app.world().resource::<Streamer>();
            most = most.max(streamer.bytes());
            sent = sent.max(streamer.sent);
            frames += 1;
            fine += usize::from(streamer.blocks[streamer.below()].shown == Some(0));
        }
    }
    println!(
        "{} MB of meshes at most, once in memory and once on the graphics card",
        most / 1_000_000
    );
    println!("{fine} of {frames} frames with full detail under the camera, at most {sent} bytes sent in one of them");
    assert!(100 * fine >= 95 * frames, "{fine} of {frames} frames with full detail");
    assert!(2 * most < 500_000_000, "{most} bytes");
    let most = 1000.0 * app.world().resource::<Streamer>().rules.sent;
    assert!(sent as f32 <= most, "{sent} bytes in one frame");
}

/// Nothing far away has a mesh, and what was near once has given its meshes back.
fn assert_only_near(app: &mut App) {
    let world = app.world_mut();
    let streamer = world.resource::<Streamer>();
    let (window, eye) = (streamer.window, streamer.eye);
    for (index, block) in streamer.blocks.iter().enumerate() {
        let is_bare = block.built.iter().all(Option::is_none) && block.shown.is_none();
        assert!(
            window.holds(index) || is_bare,
            "block {index} is far away and has a mesh"
        );
        let distance = streamer.distance(index);
        assert!(distance > 150.0 || window.holds(index), "block {index} at {distance} m");
    }
    // What the streamer knows is all there is: every mesh belongs to one of its blocks, to the one that is being built, or to a vine.
    let kept = streamer.blocks.iter().flat_map(|block| &block.built).flatten();
    let kept = kept.chain(streamer.job.iter().map(|job| &job.built));
    let kept: usize = kept.map(|built| built.entities.len() + built.twins.len()).sum();
    let pieces = world.query_filtered::<(), Or<(With<Chunk>, With<Shade>)>>();
    assert_eq!(
        { pieces }.iter(world).count(),
        kept,
        "a mesh that nobody will ever remove"
    );
    for (place, surface) in world.query::<(&Transform, &Surface)>().iter(world) {
        let away = place.translation.xz().distance(eye);
        assert!(
            *surface != Surface::GrabVine || away <= 121.0,
            "a vine {away} m away has a mesh"
        );
    }
}

/// From one end of the forest to the other, again and again: the meshes stay as many as the place needs, and all vines nearby are there.
#[test]
fn nothing_is_left_behind() {
    let mut app = game(WorldData::of_the_game());
    let blocks = app.world().resource::<Streamer>().blocks.len();
    let mut first = None;
    for (x, z) in [
        (0.0, 232.0),
        (222.0, 30.0),
        (-222.0, 40.0),
        (14.0, -224.0),
        (0.0, 232.0),
    ] {
        let eye = Vec3::new(x, 8.0, z);
        look(&mut app, eye, eye + Vec3::X);
        app.update();
        settle(&mut app);
        assert_whole(&app);
        assert_only_near(&mut app);
        let world = app.world_mut();
        let entities = world.query::<&Mesh3d>().iter(world).count();
        let meshes = world.resource::<Assets<Mesh>>().len();
        assert_eq!(meshes, entities, "a mesh that nothing shows");
        let streamer = world.resource::<Streamer>();
        let (looked_at, bytes) = (streamer.window.blocks().count(), streamer.bytes());
        println!(
            "at {x}, {z}: {looked_at} of {blocks} blocks, {meshes} meshes, {} MB",
            bytes / 1_000_000
        );
        assert!(looked_at <= 169, "{looked_at} blocks are looked at");
        // Every vine within sight has its mesh.
        let near = |place: Vec3| place.xz().distance(eye.xz());
        let vines = world.resource::<ts_contracts::Vines>().0.iter();
        let wanted = vines.filter(|vine| near(vine.anchor) < 95.0).count();
        let ropes = world.query::<(&Transform, &Surface, &Visibility)>();
        let ropes: Vec<(f32, Visibility)> = { ropes }
            .iter(world)
            .filter(|(_, surface, _)| **surface == Surface::GrabVine)
            .map(|(place, _, visibility)| (near(place.translation), *visibility))
            .collect();
        assert!(
            ropes.iter().filter(|(away, _)| *away < 95.0).count() == wanted && wanted > 3,
            "{wanted} vines are near"
        );
        for (away, visibility) in ropes {
            assert_eq!(visibility == Visibility::Inherited, away < 81.9, "a vine {away} m away");
        }
        // Only the nearest ones are drawn with all their leaves and knots.
        let world = app.world();
        let vines = &world.resource::<ts_contracts::Vines>().0;
        for (vine, far) in vines.iter().zip(world.resource::<crate::ropes::Ropes>().versions()) {
            let away = near(vine.anchor);
            assert!(away > 45.0 || far == Some(0), "a coarse vine {away} m away");
            assert!(away < 49.2 || far != Some(0), "a fine vine {away} m away");
        }
        if x == 0.0 {
            let before = *first.get_or_insert((meshes, bytes));
            assert_eq!(before.0, meshes, "as many as the first time");
        }
    }
}

/// Near the camera floods have a surface of their own, for the material of real water. Pools of mud stay mud, and beyond the second level
/// both are wet ground: draw calls are rare.
#[test]
fn water_is_water_near_the_camera_and_wet_ground_in_the_distance() {
    let mut app = game(WorldData::of_the_game());
    let eye = Vec3::new(-225.0, 8.0, 70.0);
    look(&mut app, eye, eye + Vec3::X);
    app.update();
    settle(&mut app);
    let mut counts = [[0; 2]; LEVELS];
    let streamer = app.world().resource::<Streamer>();
    for built in streamer.window.blocks().map(|block| &streamer.blocks[block].built) {
        for (level, entity) in built.iter().enumerate().flat_map(|(level, built)| {
            let entities = built.iter().flat_map(|built| &built.entities);
            entities.map(move |entity| (level, *entity))
        }) {
            let surface = *app.world().get::<Surface>(entity).expect("a surface");
            assert!(app.world().get::<NotShadowCaster>(entity).is_some());
            counts[level][0] += usize::from(surface == Surface::Water);
            counts[level][1] += usize::from(!matches!(
                surface,
                Surface::Ground | Surface::Bark | Surface::Leaves | Surface::Stone
            ));
        }
    }
    println!("water, and everything that is not ground, bark, leaves or stone, at each level: {counts:?}");
    assert!(counts[0][0] > 3 && counts[1][0] > 3, "{counts:?}");
    assert_eq!(counts[FAR], [0, 0], "four layers are enough for the distance");
}

/// The graphics card gets everything in small pieces, however much grows in a block.
#[test]
fn no_mesh_is_larger_than_what_may_be_sent_in_a_frame() {
    let mut app = game(WorldData::of_the_game());
    settle(&mut app);
    let world = app.world_mut();
    let most = 1000.0 * world.resource::<Streamer>().rules.sent;
    let meshes: Vec<_> = world.query::<&Mesh3d>().iter(world).map(|mesh| mesh.id()).collect();
    let assets = world.resource::<Assets<Mesh>>();
    // What only throws shade has nothing but places.
    let size = |mesh: &Mesh| {
        let indices = Geometry::bytes_of((mesh.count_vertices(), mesh.indices().map_or(0, |indices| indices.len())));
        indices - Geometry::bytes_of((mesh.count_vertices(), 0))
            + mesh.count_vertices() * mesh.get_vertex_size() as usize
    };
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

    let mut app = game(WorldData::small());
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
    let mut app = game(WorldData::of_the_game());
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
    let mut app = game(WorldData::of_the_game());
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
    let mut app = game(WorldData::of_the_game());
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
            // Every tree that can stand in the way has its foot near the line below it.
            let above = to_sun.xz() / to_sun.y * (streamer.highest - streamer.lowest);
            let is_near = |block: &usize| {
                let on_the_way = (0..=8).map(|step| place.xz() + above * (step as f32 / 8.0));
                let away = on_the_way.map(|at| streamer.grid.block_distance(*block, at));
                away.fold(f32::MAX, f32::min) < 20.0
            };
            for block in (0..streamer.blocks.len()).filter(is_near) {
                let trees = streamer.grid.cells_of(block).flat_map(|cell| &forest.cells[cell].trees);
                let is_shaded = trees.flat_map(|tree| &tree.twigs).any(|twig| {
                    let way = twig.from + 0.5 * twig.way - place;
                    way.dot(to_sun) > 0.0 && way.cross(to_sun).length() < 0.2 * twig.way.length()
                });
                if !is_shaded {
                    continue;
                }
                met += 1;
                assert_eq!(
                    streamer.level_of_shade(block, Caster::Leaves),
                    Some(1),
                    "always the same level"
                );
                let built = streamer.blocks[block].built[1].as_ref().expect("its shade is built");
                let bounds = |twin: &Entity| {
                    let bounds = app.world().get::<bevy::camera::primitives::Aabb>(*twin);
                    *bounds.expect("bounds")
                };
                let covers = built.twins.iter().filter(|twin| {
                    let shade = app.world().get::<Shade>(**twin).expect("a twin");
                    // The plants on the ground are flat, except where the ridge begins.
                    shade.caster == Caster::Leaves && bounds(twin).half_extents.y > 8.0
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
    let mut app = game(WorldData::of_the_game());
    look(&mut app, Vec3::new(20.0, 6.0, 50.0), Vec3::ZERO);
    settle(&mut app);
    let world = app.world_mut();
    let drawn = world.query_filtered::<Entity, (With<Chunk>, Without<NotShadowCaster>)>();
    assert_eq!({ drawn }.iter(world).count(), 0);
    let mut levels = BTreeMap::new();
    for (shade, visibility) in world.query::<(&Shade, &Visibility)>().iter(world) {
        if *visibility == Visibility::Inherited {
            let level = *levels.entry((shade.block, shade.caster)).or_insert(shade.level);
            assert_eq!(level, shade.level, "{shade:?} is not alone");
        }
    }
    // Also where the first level is drawn: shade that changed there would jump around the hero.
    let second = levels.values().filter(|level| **level == 1).count();
    assert!(
        second > 20 && second == levels.len(),
        "{second} of {} shadows are of the second level",
        levels.len()
    );
}
