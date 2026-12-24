//! Pictures of weapons and powers with capsules on the practice course: `cargo run -p ts_combat --example fights [scene ...]`.
//! They are saved in `artifacts/B3/fights/example/`.
//!
//! The powers come from the crate `ts_powers`. An engine crate must not depend on another one, so its source is taken in here.

use std::collections::VecDeque;

use bevy::prelude::*;
use ts_collision::{Nearby, Shape};
use ts_combat::CombatPlugin;
use ts_contracts::{
    Act, Body, Burst, Conditions, Course, Dash, Deed, Effect, Enemy, Energy, Figure, Harm, Hero, Intent, Life, Loading,
    MainCamera, Realm, Recharge, SimSet, Stage, Target, Way, Wound,
};
use ts_core::{EnemyKind, HeroId};

#[path = "../../powers/src/lib.rs"]
mod powers;

const FOLDER: &str = "artifacts/B3/fights/example";
/// The scene in which the hero reaches a new level
const LEVEL: &str = "livello";

/// What the player does, step by step, and what it holds down after that.
#[derive(Resource, Default)]
struct Keys(VecDeque<Intent>, Intent);

struct Scene {
    name: &'static str,
    hero: HeroId,
    held: u8,
    keys: fn(&mut Keys),
    /// Places of the enemies as seen from the hero: to the right, ahead, and which kind.
    enemies: &'static [(f32, f32, EnemyKind)],
    /// Seconds after the first key at which pictures are taken.
    pictures: &'static [f32],
    /// How far the camera is behind the hero.
    back: f32,
}

const SPIDER: EnemyKind = EnemyKind::RagnoTessitore;
const DRONE: EnemyKind = EnemyKind::DroneSegatore;
const TROLL: EnemyKind = EnemyKind::TrollDiFango;

fn press(intent: Intent) -> fn(&mut Keys) {
    // Only what the scenes need.
    match (intent.powers, intent.main) {
        ([true, _], _) => |keys| {
            keys.0.push_back(Intent {
                powers: [true, false],
                ..default()
            })
        },
        ([_, true], _) => |keys| {
            keys.0.push_back(Intent {
                powers: [false, true],
                ..default()
            })
        },
        _ => |keys| {
            keys.1 = Intent {
                main: true,
                ..default()
            }
        },
    }
}

fn scenes() -> Vec<Scene> {
    let first = press(Intent {
        powers: [true, false],
        ..default()
    });
    let second = press(Intent {
        powers: [false, true],
        ..default()
    });
    let again = press(Intent {
        main: true,
        ..default()
    });
    let group: &[_] = &[(-2.2, 8.5, SPIDER), (0.3, 9.5, TROLL), (2.6, 7.5, SPIDER)];
    let near: &[_] = &[(-1.5, 2.4, SPIDER), (0.4, 2.9, TROLL), (2.2, 3.6, SPIDER)];
    let robots: &[_] = &[(-2.4, 4.0, DRONE), (0.8, 5.5, DRONE), (3.2, 3.2, SPIDER)];
    let scene = |name, hero, held, keys, enemies, pictures, back| Scene {
        name,
        hero,
        held,
        keys,
        enemies,
        pictures,
        back,
    };
    use HeroId::{Ambra, Iara, Toro, Zeno};
    vec![
        scene("pioggia", Ambra, 0, first, group, &[0.55, 1.1, 1.6], 6.5),
        scene("balzo", Ambra, 1, second, group, &[0.25, 0.4, 0.75], 6.5),
        scene(
            "balzo-colpo",
            Ambra,
            1,
            |keys| {
                keys.0.push_back(Intent {
                    powers: [false, true],
                    ..default()
                });
                keys.0.extend([Intent::default(); 50]);
                keys.0.push_back(Intent {
                    main: true,
                    ..default()
                });
            },
            &[(0.3, 13.6, TROLL)],
            &[0.98, 1.05],
            6.5,
        ),
        scene("scossa", Toro, 0, first, near, &[0.42, 0.55, 0.75], 6.5),
        scene("corteccia", Toro, 0, second, group, &[0.45, 1.5], 5.0),
        scene("marea", Iara, 0, first, &[], &[0.5, 1.6], 5.0),
        scene("anaconda", Iara, 0, second, group, &[0.5, 0.75, 1.0], 6.5),
        scene("emp", Zeno, 0, first, robots, &[0.33, 0.5, 1.2], 7.0),
        scene("lucciole", Zeno, 0, second, group, &[0.6, 2.0, 4.0], 6.5),
        scene("lame", Ambra, 1, again, near, &[0.13, 0.45, 0.80], 4.5),
        scene("martello", Toro, 0, again, near, &[0.40, 0.46, 0.60], 4.5),
        scene("ascia", Toro, 1, again, near, &[0.25, 0.30], 4.5),
        scene("falce", Iara, 1, again, near, &[0.21, 0.26, 1.44, 1.52], 4.5),
        scene(
            "guanto",
            Zeno,
            0,
            again,
            &[(0.2, 2.0, SPIDER), (2.0, 5.5, SPIDER)],
            &[0.15, 0.20],
            4.5,
        ),
        scene("bastone", Iara, 0, again, group, &[0.40, 0.62], 5.0),
        scene(
            "arco",
            Ambra,
            0,
            |keys| {
                keys.0.push_back(Intent {
                    main: true,
                    is_main_held: true,
                    ..default()
                });
                keys.0.extend(
                    [Intent {
                        is_main_held: true,
                        ..default()
                    }; 70],
                );
            },
            &[(0.2, 11.0, TROLL), (0.4, 15.0, SPIDER)],
            &[1.1, 1.42, 1.62],
            4.5,
        ),
        scene("rampino", Zeno, 1, again, &[(0.4, 11.0, SPIDER)], &[0.45, 0.62], 5.0),
        scene(LEVEL, Ambra, 1, |_| {}, group, &[0.15, 0.5, 1.2], 5.0),
    ]
}

/// While loading, one of each shape is drawn before this part says that it is ready.
fn loading() {
    let mut stage = Stage::new(|app| {
        app.add_plugins(CombatPlugin).add_systems(Startup, camera);
    });
    stage.play(0.05);
    stage.picture(format!("{FOLDER}/caricamento.png"));
    stage.play_until("the effects", |world| world.resource::<Loading>().is_done());
    println!("caricamento");
}

/// The bursts that only other parts ask for, side by side.
fn others() {
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), CombatPlugin))
            .add_systems(Startup, camera);
    });
    stage.play(0.1);
    let world = stage.world();
    gloom(world);
    for mut eye in world
        .query_filtered::<&mut Transform, With<MainCamera>>()
        .iter_mut(world)
    {
        *eye = Transform::from_xyz(5.0, 3.5, 14.0).looking_at(Vec3::new(5.0, 1.0, 4.0), Vec3::Y);
    }
    let hits = [
        Harm::Blade,
        Harm::Blunt,
        Harm::Venom,
        Harm::Mud,
        Harm::Fall,
        Harm::Thorn,
    ]
    .map(Effect::Hit);
    let calm = [
        Effect::Dust,
        Effect::Leaves,
        Effect::Vanish,
        Effect::Seed,
        Effect::LevelUp,
    ];
    for (z, effects) in [(3.0, &calm[..]), (7.5, &hits[..])] {
        for (i, effect) in effects.iter().enumerate() {
            let x = 5.0 + 2.6 * (i as f32 - 0.5 * (effects.len() - 1) as f32);
            let ground = world.resource::<Realm>().solids.ground(x, z);
            let up = match effect {
                Effect::Leaves => 2.5,
                Effect::Seed | Effect::Hit(_) => 1.0,
                _ => 0.0,
            };
            let at = Vec3::new(x, ground + up, z);
            world.write_message(Burst {
                effect: *effect,
                at,
                toward: Vec3::Y,
            });
        }
    }
    for (i, seconds) in [0.1, 0.25, 0.5].into_iter().enumerate() {
        stage.play(seconds);
        stage.picture(format!("{FOLDER}/altri-{}.png", i + 1));
    }
    println!("altri");
}

/// As dark as it is under a roof of leaves.
fn gloom(world: &mut World) {
    for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
        sun.illuminance = 2500.0;
    }
    world.resource_mut::<GlobalAmbientLight>().brightness = 260.0;
    world.resource_mut::<ClearColor>().0 = Color::srgb(0.22, 0.31, 0.30);
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.is_empty() || wanted.iter().any(|name| name == "caricamento") {
        loading();
    }
    if wanted.is_empty() || wanted.iter().any(|name| name == "altri") {
        others();
    }
    for scene in scenes() {
        if !wanted.is_empty() && !wanted.iter().any(|name| name == scene.name) {
            continue;
        }
        let mut stage = Stage::new(|app| {
            app.add_plugins((Course(scene.hero), CombatPlugin, powers::PowersPlugin))
                .init_resource::<Keys>()
                .add_systems(Startup, camera)
                .add_systems(FixedPreUpdate, play)
                .add_systems(FixedUpdate, (move_hero, move_enemies).in_set(SimSet::Movement))
                .add_systems(Update, follow.in_set(ts_contracts::ShowSet::Camera));
        });
        stage.play(0.1);
        people(stage.world(), &scene);
        stage.play(0.4);
        (scene.keys)(&mut stage.world().resource_mut::<Keys>());
        if scene.name == LEVEL {
            praise(stage.world());
        }
        let begin = now(stage.world());
        for (i, seconds) in scene.pictures.iter().enumerate() {
            while now(stage.world()) - begin < *seconds {
                stage.play(1.0 / 60.0);
            }
            stage.picture(format!("{FOLDER}/{}-{}.png", scene.name, i + 1));
        }
        println!("{}", scene.name);
    }
}

/// Stands in for `ts_story`.
fn praise(world: &mut World) {
    let mut heroes = world.query_filtered::<&Transform, With<Hero>>();
    let places: Vec<Vec3> = heroes.iter(world).map(|place| place.translation).collect();
    for at in places {
        world.write_message(Burst {
            effect: Effect::LevelUp,
            at,
            toward: Vec3::Y,
        });
    }
}

fn now(world: &World) -> f32 {
    world.resource::<Time<Virtual>>().elapsed_secs()
}

#[derive(Component)]
struct Behind(f32);

fn camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Behind(6.0),
        Transform::from_xyz(0.0, 4.0, 14.0),
    ));
}

/// Behind the hero, a little to the right.
fn follow(
    heroes: Query<&Transform, With<Hero>>,
    mut cameras: Query<(&Behind, &mut Transform), Without<Hero>>,
    mut eye: Local<Option<Vec3>>,
) {
    let Ok(hero) = heroes.single() else { return };
    for (&Behind(back), mut camera) in &mut cameras {
        // It looks at where the hero began, so that a leap goes away from it.
        let middle = *eye.get_or_insert(hero.translation);
        let middle = middle.lerp(hero.translation, 0.6);
        *camera = Transform::from_translation(middle + Vec3::new(0.32 * back, 0.55 * back, back))
            .looking_at(middle + Vec3::new(0.0, 0.9, -0.55 * back), Vec3::Y);
    }
}

fn people(world: &mut World, scene: &Scene) {
    gloom(world);
    // Beside the row of trunks
    let mut start = world.resource::<Realm>().places.start + Vec3::new(5.0, 0.0, 5.0);
    start.y = world.resource::<Realm>().solids.ground(start.x, start.z);
    for mut behind in world.query::<&mut Behind>().iter_mut(world) {
        behind.0 = scene.back;
    }
    let mut paint = |color| world.resource_mut::<Assets<StandardMaterial>>().add(color);
    let colors = [
        paint(Color::srgb(0.75, 0.32, 0.12)),
        paint(Color::srgb(0.22, 0.16, 0.24)),
        paint(Color::srgb(0.62, 0.64, 0.60)),
        paint(Color::srgb(0.32, 0.30, 0.18)),
    ];
    let mut spawn = |shape: Shape, at: Vec3, yaw: f32, color: usize| {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let radius = shape.radius.min(0.5 * shape.height - 0.01);
        let mesh = meshes.add(Capsule3d::new(radius, shape.height - 2.0 * radius));
        let nose = meshes.add(Cuboid::new(0.12, 0.12, 0.3));
        let color = MeshMaterial3d(colors[color].clone());
        let middle = Transform::from_xyz(0.0, 0.5 * shape.height, 0.0);
        let front = Transform::from_xyz(0.0, 0.8 * shape.height, -radius);
        world
            .spawn((
                Body::new(shape, at, yaw),
                children![(Mesh3d(mesh), color.clone(), middle), (Mesh3d(nose), color, front)],
            ))
            .id()
    };
    let hero = spawn(Shape::HERO, start, 0.0, 0);
    let enemies: Vec<_> = scene
        .enemies
        .iter()
        .map(|(right, ahead, kind)| {
            let (radius, height, color, up) = match kind {
                EnemyKind::DroneSegatore => (0.42, 0.9, 2, 1.1),
                EnemyKind::TrollDiFango => (0.65, 2.4, 3, 0.0),
                _ => (0.6, 1.25, 1, 0.0),
            };
            let shape = Shape {
                radius,
                height,
                ..Shape::HERO
            };
            let at = start + Vec3::new(*right, up, -ahead);
            (spawn(shape, at, std::f32::consts::PI, color), *kind)
        })
        .collect();
    for (enemy, kind) in enemies {
        world
            .entity_mut(enemy)
            .insert((Enemy { kind }, Life { now: 80.0, full: 80.0 }));
    }
    let life = ts_rules::full_life(scene.hero, 1);
    let energy = ts_rules::full_energy(scene.hero, 1);
    world.entity_mut(hero).insert((
        Hero {
            id: scene.hero,
            held: scene.held,
        },
        Figure {
            hero: scene.hero,
            held: scene.held,
        },
        Life {
            now: 0.5 * life,
            full: life,
        },
        Energy {
            now: energy,
            full: energy,
        },
        Recharge::default(),
        Way::Free,
    ));
}

fn play(mut keys: ResMut<Keys>, mut intent: ResMut<Intent>) {
    *intent = keys.0.pop_front().unwrap_or(keys.1);
}

/// Stands in for `ts_player`.
fn move_hero(
    time: Res<Time>,
    realm: Res<Realm>,
    target: Res<Target>,
    mut dashes: MessageReader<Dash>,
    mut rest: Local<(Vec3, f32)>,
    mut heroes: Query<(&mut Body, &Act), With<Hero>>,
    enemies: Query<&Body, Without<Hero>>,
) {
    if let Some(dash) = dashes.read().last() {
        *rest = (dash.way / dash.seconds, dash.seconds);
    }
    let step = time.delta_secs().min(rest.1.max(0.0));
    rest.1 -= time.delta_secs();
    for (mut body, act) in &mut heroes {
        let velocity = if step > 0.0 { rest.0 } else { Vec3::ZERO };
        body.mover.velocity = velocity;
        body.mover.feet += rest.0 * step;
        let feet = body.mover.feet;
        body.mover.feet.y = realm.solids.ground(feet.x, feet.z);
        body.mover.ground = Some(ts_collision::Ground {
            normal: Vec3::Y,
            capsule: None,
        });
        if velocity.length() > 5.0 {
            body.turn_to(velocity, 0.6);
        } else if matches!(act.deed, Some(Deed::Attack(_) | Deed::Cast(_) | Deed::Windup))
            && let Some(enemy) = target.0.and_then(|target| enemies.get(target).ok())
        {
            let to = enemy.mover.feet - feet;
            body.turn_to(to, 0.3);
        }
    }
}

/// Stands in for `ts_enemies`: whoever is pushed flies and falls.
fn move_enemies(
    time: Res<Time>,
    realm: Res<Realm>,
    mut wounds: MessageReader<Wound>,
    mut nearby: Local<Nearby>,
    mut enemies: Query<(&mut Body, &Enemy, &Conditions, &Life)>,
) {
    for wound in wounds.read() {
        if let Ok((mut body, ..)) = enemies.get_mut(wound.strike.to) {
            body.mover.velocity += wound.strike.push;
        }
    }
    for (mut body, enemy, conditions, life) in &mut enemies {
        let flies = enemy.kind == DRONE && conditions.stunned <= 0.0 && life.now > 0.0;
        if flies {
            let slower = body.mover.velocity * 0.92;
            body.mover.velocity = slower;
            body.mover.feet += slower * time.delta_secs();
        } else {
            body.mover.walk(&realm.solids, &mut nearby, Vec3::ZERO);
        }
    }
}
