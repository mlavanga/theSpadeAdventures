//! Pictures of the display during the game: `cargo run -p ts_hud --example display -- [folder]`, by default `artifacts/B/ui`.
//!
//! The forest is the practice course, and capsules stand in for the hero and an enemy.

use std::path::Path;

use bevy::prelude::*;
use ts_collision::Shape;
use ts_contracts::{
    AppState, Banner, Body, Course, Defeat, Enemy, Energy, Game, Harm, Hero, Life, MainAction, MainCamera, Realm,
    Recharge, Saving, Stage, Strike, Target, Wound,
};
use ts_core::{EnemyKind, HeroId};
use ts_hud::HudPlugin;

fn main() {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/B/ui".into());
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), HudPlugin))
            .add_systems(OnEnter(AppState::InGame), people);
    });
    let picture = |stage: &mut Stage, name: &str| {
        let path = Path::new(&folder).join(format!("{name}.png"));
        stage.picture(&path);
        println!("{}", path.display());
    };
    stage.play(1.0);
    picture(&mut stage, "30-hud-start");
    stage.play(4.0);

    let world = stage.world();
    *world.resource_mut::<MainAction>() = MainAction::Grab(0);
    let mut game = world.resource_mut::<Game>();
    game.0.level = 3;
    game.0.experience = 90;
    game.0.seeds_found = 0b10;
    *world.resource_mut::<Saving>() = Saving::Busy;
    world.write_message(Banner {
        text: "storia-secondo-seme",
    });
    let (hero, enemy) = find(world);
    *world.resource_mut::<Target>() = Target(Some(enemy));
    world.entity_mut(enemy).insert(Life { now: 41.0, full: 60.0 });
    world.entity_mut(hero).insert((
        Life { now: 58.0, full: 100.0 },
        Energy { now: 24.0, full: 100.0 },
        Recharge {
            left: [7.4, 0.0],
            whole: [12.0, 8.0],
        },
        Hero {
            id: HeroId::Ambra,
            held: 1,
        },
    ));
    stage.play(0.5);
    picture(&mut stage, "31-hud-fight");

    let world = stage.world();
    *world.resource_mut::<Saving>() = Saving::Idle;
    *world.resource_mut::<MainAction>() = MainAction::Rekindle;
    world.resource_mut::<Game>().0.seeds_found = 0b111;
    world.entity_mut(hero).insert(Life { now: 21.0, full: 100.0 });
    world.write_message(Wound {
        strike: Strike {
            to: hero,
            by: Some(enemy),
            damage: 20.0,
            harm: Harm::Mud,
            at: Vec3::ZERO,
            push: Vec3::ZERO,
            stun: 0.0,
        },
        lost: 20.0,
        is_critical: false,
    });
    world.write_message(Defeat {
        who: enemy,
        enemy: Some(EnemyKind::TrollDiFango),
        at: Vec3::ZERO,
    });
    world.write_message(Banner {
        text: "storia-terzo-seme",
    });
    stage.play(0.2);
    picture(&mut stage, "32-hud-hurt");

    // A long fall: the camera is late, and the hero is low on the screen.
    let world = stage.world();
    *world.resource_mut::<MainAction>() = MainAction::Attack;
    world.entity_mut(hero).insert(Life { now: 64.0, full: 100.0 });
    let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
    for mut camera in cameras.iter_mut(world) {
        camera.rotate_local_x(0.24);
    }
    stage.play(1.0);
    picture(&mut stage, "33-hud-low");
}

fn find(world: &mut World) -> (Entity, Entity) {
    let hero = world.query_filtered::<Entity, With<Hero>>().single(world);
    let enemy = world.query_filtered::<Entity, With<Enemy>>().single(world);
    (hero.expect("there is a hero"), enemy.expect("there is an enemy"))
}

fn people(
    mut commands: Commands,
    realm: Res<Realm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let start = realm.places.start;
    let eye = Transform::from_translation(start + Vec3::new(1.2, 2.6, 5.5)).looking_at(start + Vec3::Y * 1.7, Vec3::Y);
    commands.spawn((MainCamera, Camera3d::default(), eye));
    let mut capsule = |color: Color, radius: f32, length: f32| {
        (
            Mesh3d(meshes.add(Capsule3d::new(radius, length))),
            MeshMaterial3d(materials.add(color)),
            Transform::from_xyz(0.0, 0.5 * length + radius, 0.0),
        )
    };
    let life = Life {
        now: 100.0,
        full: 100.0,
    };
    let troll = Shape {
        radius: 0.6,
        height: 2.8,
        ..Shape::HERO
    };
    commands.spawn((
        Hero {
            id: HeroId::Ambra,
            held: 0,
        },
        life,
        Energy {
            now: 100.0,
            full: 100.0,
        },
        Recharge::default(),
        Body::new(Shape::HERO, start, 0.0),
        children![capsule(Color::srgb(0.8, 0.4, 0.1), 0.35, 1.1)],
    ));
    commands.spawn((
        Enemy {
            kind: EnemyKind::TrollDiFango,
        },
        life,
        Body::new(troll, start + Vec3::new(2.0, 0.0, -5.0), 0.0),
        children![capsule(Color::srgb(0.25, 0.2, 0.1), 0.6, 1.6)],
    ));
}
