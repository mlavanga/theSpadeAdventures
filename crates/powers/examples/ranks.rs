//! Pictures of every power at every rank, with capsules on the practice course: `cargo run -p ts_powers --example ranks [power ...]`.
//! They are saved in `artifacts/full/E3/ranks/`: `scossa_tellurica-2-1.png` is the first picture of its second rank.
//!
//! An engine crate must not depend on another one, so the source of `ts_combat`, which draws the powers, is taken in here.

use std::f32::consts::PI;

use bevy::prelude::*;
use ts_arsenal::ranks;
use ts_collision::Shape;
use ts_contracts::{
    Body, Conditions, Course, Dash, Enemy, Energy, Figure, Game, Hero, Intent, Life, MainCamera, Realm, Recharge,
    ShowSet, SimSet, Stage, Way, Wound,
};
use ts_core::{EnemyKind, HeroId, PowerId};
use ts_powers::PowersPlugin;

#[allow(dead_code, reason = "the powers do not need all of it")]
#[path = "../../combat/src/lib.rs"]
mod combat;

const FOLDER: &str = "artifacts/full/E3/ranks";
const SPIDER: EnemyKind = EnemyKind::RagnoTessitore;
const DRONE: EnemyKind = EnemyKind::DroneSegatore;
const TROLL: EnemyKind = EnemyKind::TrollDiFango;

/// Places of the enemies as seen from the hero, to the right and ahead, and seconds after the key at which pictures are taken.
fn scene(id: PowerId) -> (&'static [(f32, f32, EnemyKind)], [f32; 3]) {
    match id {
        PowerId::PioggiaDiSpine => (
            &[(-2.2, 8.5, SPIDER), (0.3, 9.5, TROLL), (4.6, 7.5, SPIDER)],
            [0.6, 1.1, 1.6],
        ),
        PowerId::BalzoDelGiaguaro => (&[(-2.2, 8.5, SPIDER), (0.3, 18.0, TROLL)], [0.25, 0.4, 0.6]),
        PowerId::ScossaTellurica => (
            &[(-1.5, 2.4, SPIDER), (0.4, 7.6, TROLL), (3.0, 8.6, SPIDER)],
            [0.35, 0.55, 0.75],
        ),
        PowerId::CortecciaDiFerro => (&[(-2.2, 8.5, SPIDER), (2.6, 11.5, SPIDER)], [0.35, 0.55, 0.8]),
        PowerId::MareaCurativa => (&[], [0.4, 0.7, 1.1]),
        PowerId::SpiritoDellAnaconda => (
            &[(-0.4, 8.5, SPIDER), (1.9, 12.0, TROLL), (0.0, 17.5, SPIDER)],
            [0.5, 0.75, 1.0],
        ),
        PowerId::ImpulsoEmp => (
            &[(-2.4, 4.0, DRONE), (0.8, 8.8, DRONE), (3.2, 9.0, SPIDER)],
            [0.35, 0.5, 0.65],
        ),
        PowerId::SciameDiLucciole => (
            &[
                (-2.8, 7.5, SPIDER),
                (0.3, 9.5, TROLL),
                (3.0, 6.5, SPIDER),
                (5.0, 10.0, DRONE),
            ],
            [1.0, 2.0, 4.0],
        ),
    }
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), combat::CombatPlugin, PowersPlugin))
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((MainCamera, Camera3d::default(), Transform::from_xyz(0.0, 4.0, 14.0)));
            })
            .add_systems(FixedUpdate, (rush, push).in_set(SimSet::Movement))
            .add_systems(Update, follow.in_set(ShowSet::Camera));
    });
    stage.play(0.1);
    gloom(stage.world());
    for (hero, id) in HeroId::ALL.iter().flat_map(|hero| hero.powers().map(|id| (*hero, id))) {
        if !wanted.is_empty() && !wanted.iter().any(|name| name == id.key()) {
            continue;
        }
        let (enemies, pictures) = scene(id);
        for (index, rank) in ranks(id).iter().enumerate() {
            let mut game = stage.world().resource_mut::<Game>();
            (game.0.hero, game.0.level) = (hero, rank.from);
            let everybody = people(stage.world(), hero, enemies);
            stage.play(0.5);
            stage.world().resource_mut::<Intent>().powers = hero.powers().map(|power| power == id);
            stage.play(1.0 / 60.0);
            stage.world().resource_mut::<Intent>().powers = [false; 2];
            let mut before = 0.0;
            for (i, seconds) in pictures.into_iter().enumerate() {
                stage.play(seconds - before);
                before = seconds;
                stage.picture(format!("{FOLDER}/{}-{}-{}.png", id.key(), index + 1, i + 1));
            }
            for who in everybody {
                stage.world().despawn(who);
            }
            // Until nothing glows any more
            stage.play(2.0);
        }
        println!("{}", id.key());
    }
}

/// As dark as it is under a roof of leaves.
fn gloom(world: &mut World) {
    for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
        sun.illuminance = 2500.0;
    }
    world.resource_mut::<GlobalAmbientLight>().brightness = 260.0;
    world.resource_mut::<ClearColor>().0 = Color::srgb(0.22, 0.31, 0.30);
}

fn people(world: &mut World, id: HeroId, enemies: &[(f32, f32, EnemyKind)]) -> Vec<Entity> {
    // Beside the row of trunks
    let mut start = world.resource::<Realm>().places.start + Vec3::new(5.0, 0.0, 5.0);
    start.y = world.resource::<Realm>().solids.ground(start.x, start.z);
    let mut spawn = |shape: Shape, at: Vec3, yaw: f32, color: Color| {
        let radius = shape.radius.min(0.5 * shape.height - 0.01);
        let mesh = Capsule3d::new(radius, shape.height - 2.0 * radius);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let color = world.resource_mut::<Assets<StandardMaterial>>().add(color);
        let middle = Transform::from_xyz(0.0, 0.5 * shape.height, 0.0);
        let looks = children![(Mesh3d(mesh), MeshMaterial3d(color), middle)];
        world.spawn((Body::new(shape, at, yaw), looks)).id()
    };
    let hero = spawn(Shape::HERO, start, 0.0, Color::srgb(0.75, 0.32, 0.12));
    let enemies = enemies.iter().map(|(right, ahead, kind)| {
        let (radius, height, up, color) = match *kind {
            DRONE => (0.42, 0.9, 1.1, Color::srgb(0.62, 0.64, 0.60)),
            TROLL => (0.65, 2.4, 0.0, Color::srgb(0.32, 0.30, 0.18)),
            _ => (0.6, 1.25, 0.0, Color::srgb(0.22, 0.16, 0.24)),
        };
        let shape = Shape {
            radius,
            height,
            ..Shape::HERO
        };
        (spawn(shape, start + Vec3::new(*right, up, -ahead), PI, color), *kind)
    });
    let mut everybody = vec![hero];
    for (enemy, kind) in enemies.collect::<Vec<_>>() {
        let life = Life {
            now: 500.0,
            full: 500.0,
        };
        world.entity_mut(enemy).insert((Enemy { kind }, life));
        everybody.push(enemy);
    }
    let life = ts_rules::full_life(id, 1);
    let energy = ts_rules::full_energy(id, 1);
    world.entity_mut(hero).insert((
        Hero { id, held: 0 },
        Figure { hero: id, held: 0 },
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
    everybody
}

/// Behind the hero, a little to the right, and half on the way with it when it leaps.
fn follow(
    heroes: Query<&Transform, With<Hero>>,
    mut cameras: Query<&mut Transform, (With<MainCamera>, Without<Hero>)>,
    mut begin: Local<Option<Vec3>>,
) {
    const BACK: f32 = 6.5;
    let (Ok(hero), Ok(mut camera)) = (heroes.single(), cameras.single_mut()) else {
        return;
    };
    let middle = begin.get_or_insert(hero.translation).lerp(hero.translation, 0.6);
    *camera = Transform::from_translation(middle + BACK * Vec3::new(0.32, 0.55, 1.0))
        .looking_at(middle + Vec3::new(0.0, 0.9, -0.55 * BACK), Vec3::Y);
}

/// Stands in for `ts_player`.
fn rush(
    time: Res<Time>,
    realm: Res<Realm>,
    mut dashes: MessageReader<Dash>,
    mut rest: Local<(Vec3, f32)>,
    mut heroes: Query<&mut Body, With<Hero>>,
) {
    if let Some(dash) = dashes.read().last() {
        *rest = (dash.way / dash.seconds, dash.seconds);
    }
    let step = time.delta_secs().min(rest.1.max(0.0));
    rest.1 -= time.delta_secs();
    for mut body in &mut heroes {
        body.mover.feet += rest.0 * step;
        let feet = body.mover.feet;
        body.mover.feet.y = realm.solids.ground(feet.x, feet.z);
    }
}

/// Stands in for `ts_enemies`: whoever is pushed slides away.
fn push(
    time: Res<Time>,
    mut wounds: MessageReader<Wound>,
    mut enemies: Query<&mut Body, (With<Enemy>, With<Conditions>)>,
) {
    for wound in wounds.read() {
        if let Ok(mut body) = enemies.get_mut(wound.strike.to) {
            body.mover.velocity += wound.strike.push.with_y(0.0);
        }
    }
    for mut body in &mut enemies {
        let velocity = 0.92 * body.mover.velocity;
        body.mover.velocity = velocity;
        body.mover.feet += velocity * time.delta_secs();
    }
}
