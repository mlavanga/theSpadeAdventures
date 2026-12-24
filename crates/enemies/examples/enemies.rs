//! Pictures of every enemy: `cargo run -p ts_enemies --example enemies -- [part of a name ...]`.
//!
//! Without a name it takes all of them. They go to `artifacts/enemies`, or where `PICTURES` says. With `CODE=1` the enemies wear what their code
//! makes now, before it is baked.

use bevy::prelude::*;
use ts_contracts::{Act, Deed, Harm, Loading};
use ts_contracts::{AppState, Body, Conditions, Course, Enemy, Game, Hero, Life, MainCamera, Realm, Stage, Strike};
use ts_core::{Difficulty, EnemyKind, HeroId};
use ts_enemies::EnemiesPlugin;
use ts_enemies::kinds::{self, BODIES, Ready};

#[path = "../src/stand_in.rs"]
mod stand_in;

fn folder() -> String {
    std::env::var("PICTURES").unwrap_or_else(|_| "artifacts/enemies".to_owned())
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let is_wanted = |name: &str| wanted.is_empty() || wanted.iter().any(|part| name.contains(part.as_str()));
    if is_wanted("loading") {
        loading();
    }
    if is_wanted("group") {
        group();
    }
    for kind in &BODIES {
        for far in [4.0, 12.0] {
            let name = format!("{}-{far}m", kind.key());
            if is_wanted(&name) {
                portrait(*kind, far, &name);
            }
        }
        let name = format!("{}-film", kind.key());
        if is_wanted(&name) {
            film(*kind, &name);
        }
        let name = format!("{}-traces", kind.key());
        if is_wanted(&name) {
            traces(*kind, &name);
        }
        let name = format!("{}-shock", kind.key());
        if is_wanted(&name) {
            shock(*kind, &name);
        }
    }
}

/// What the player never sees: the specimens in front of the camera while the game is loading.
fn loading() {
    let mut stage = Stage::new(|app| {
        app.add_plugins(EnemiesPlugin)
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Camera3d::default(), MainCamera, Transform::from_xyz(3.0, 4.0, 5.0)));
                commands.spawn((
                    DirectionalLight::default(),
                    Transform::from_xyz(1.0, 3.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
                ));
            });
    });
    let share = |stage: &mut Stage| stage.world().resource::<Loading>().share();
    let shown = |stage: &mut Stage| stage.world().query::<&Mesh3d>().iter(stage.world()).count();
    let mut frames = 0;
    while shown(&mut stage) == 0 {
        let start = std::time::Instant::now();
        stage.play(1.0 / 60.0);
        frames += 1;
        println!(
            "frame {frames}: {:.2}, {:.0} ms",
            share(&mut stage),
            start.elapsed().as_secs_f32() * 1e3
        );
        assert!(frames < 500, "loading takes too many frames");
    }
    let path = format!("{}/loading.png", folder());
    stage.picture(&path);
    stage.play_until("the title", |world| {
        *world.resource::<State<AppState>>().get() == AppState::Title
    });
    stage.play(0.1);
    println!("{path}, {} meshes are left at the title", shown(&mut stage));
}

/// A fight with all three at once.
fn group() {
    let Set { mut stage, center } = set(9.0);
    for (i, kind) in BODIES.iter().enumerate() {
        let at = center + Vec3::new(4.0 * i as f32 - 4.0, 0.3, -2.0);
        ts_enemies::summon(stage.world(), *kind, at, Vec3::Z);
    }
    let hero = center + Vec3::Z * 9.0;
    look(
        &mut stage,
        hero + Vec3::new(2.0, 2.6, 5.5),
        hero + Vec3::new(0.0, 1.2, -3.0),
    );
    for shot in 0..8 {
        play(&mut stage, 0.9);
        picture(&mut stage, &format!("group-{shot}"));
    }
}

/// How it comes nearer, warns and strikes: one picture every eighth of a second, from the side.
fn film(kind: EnemyKind, name: &str) {
    let Set { mut stage, center } = set(11.0);
    let foe = ts_enemies::summon(stage.world(), kind, center + Vec3::Y * 0.3, Vec3::Z);
    play(&mut stage, 0.4);
    for shot in 0..24 {
        play(&mut stage, 0.125);
        let at = stage
            .world()
            .get::<Body>(foe)
            .map_or(center, |body| body.mover.center());
        look(&mut stage, at + Vec3::new(4.2, 0.5, 1.6), at);
        picture(&mut stage, &format!("{name}-{shot:02}"));
    }
}

/// What it throws and what is left of that around the hero: one picture every third of a second.
fn traces(kind: EnemyKind, name: &str) {
    let Set { mut stage, center } = set(9.0);
    ts_enemies::summon(stage.world(), kind, center + Vec3::Y * 0.3, Vec3::Z);
    let hero = center + Vec3::Z * 9.0;
    look(&mut stage, hero + Vec3::new(2.4, 2.0, 3.2), hero + Vec3::Y * 0.5);
    for shot in 0..24 {
        play(&mut stage, 0.33);
        picture(&mut stage, &format!("{name}-{shot:02}"));
    }
}

/// A short shock in the middle of a strike, as the glove of Zeno gives it: about one picture every tenth of a second, as the world also
/// goes on while a picture is taken.
fn shock(kind: EnemyKind, name: &str) {
    let Set { mut stage, center } = set(3.0);
    let foe = ts_enemies::summon(stage.world(), kind, center + Vec3::Y * 0.3, Vec3::Z);
    for _ in 0..60 * 20 {
        play(&mut stage, 1.0 / 60.0);
        if matches!(enemy(&mut stage), Some((_, Some(Deed::Attack(_)), _))) {
            break;
        }
    }
    for shot in 0..15 {
        play(&mut stage, 1.0 / 30.0);
        if shot == 1
            && let Some(mut conditions) = stage.world().get_mut::<Conditions>(foe)
        {
            conditions.stunned = 0.18;
        }
        let at = stage
            .world()
            .get::<Body>(foe)
            .map_or(center, |body| body.mover.center());
        look(&mut stage, at + Vec3::new(4.2, 0.5, 1.6), at);
        picture(&mut stage, &format!("{name}-{shot:02}"));
        let left = stage.world().get::<Conditions>(foe).map_or(0.0, |now| now.stunned);
        println!(
            "{:?}, stunned for {left:.2} s more",
            enemy(&mut stage).map(|(_, deed, share)| (deed, share))
        );
    }
}

/// Goes on without drawing, which is much faster.
fn play(stage: &mut Stage, seconds: f32) {
    let draw = |stage: &mut Stage, is_active: bool| {
        let world = stage.world();
        world
            .query::<&mut Camera>()
            .iter_mut(world)
            .for_each(|mut camera| camera.is_active = is_active);
    };
    draw(stage, false);
    stage.play(seconds);
    draw(stage, true);
}

fn picture(stage: &mut Stage, name: &str) {
    let path = format!("{}/{name}.png", folder());
    stage.picture(&path);
    println!("{path}");
}

struct Set {
    stage: Stage,
    center: Vec3,
}

/// A clearing with sun, a camera and a hero who can take a lot.
fn set(far: f32) -> Set {
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), EnemiesPlugin, stand_in::build))
            .add_systems(OnEnter(AppState::InGame), |mut commands: Commands| {
                commands.spawn((Camera3d::default(), MainCamera, Transform::default()));
            });
    });
    stage.play(0.1);
    stage.play_until("all bodies", |world| world.resource::<Ready>().0.len() == BODIES.len());
    if std::env::var_os("CODE").is_some() {
        for kind in BODIES {
            let model = kinds::model(kind).unwrap_or_else(|| panic!("{kind:?} has no code"));
            ts_enemies::try_on(stage.world(), kind, &model, move || kinds::motion(kind))
                .unwrap_or_else(|why| panic!("{kind:?}: {why}"));
        }
    }
    let ground =
        |stage: &mut Stage, x: f32, z: f32| Vec3::new(x, stage.world().resource::<Realm>().solids.ground(x, z), z);
    let center = ground(&mut stage, 6.0, 20.0);
    let hero = ground(&mut stage, 6.0, 20.0 + far);
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    stage.world().resource_mut::<Game>().0.difficulty = Difficulty::Medio;
    look(
        &mut stage,
        center + Vec3::new(0.55 * far, 0.42 * far.min(6.0), 0.83 * far),
        center + Vec3::Y,
    );
    Set { stage, center }
}

fn look(stage: &mut Stage, from: Vec3, to: Vec3) {
    let world = stage.world();
    for mut camera in world
        .query_filtered::<&mut Transform, With<MainCamera>>()
        .iter_mut(world)
    {
        *camera = Transform::from_translation(from).looking_at(to, Vec3::Y);
    }
}

fn enemy(stage: &mut Stage) -> Option<(Entity, Option<Deed>, f32)> {
    let world = stage.world();
    let found = world.query_filtered::<(Entity, &Act), With<Enemy>>().iter(world).next();
    found.map(|(entity, act)| (entity, act.deed, act.share()))
}

fn portrait(kind: EnemyKind, far: f32, name: &str) {
    let Set { mut stage, center } = set(far);
    let height = if kind == EnemyKind::DroneSegatore { 1.4 } else { 0.05 };
    let foe = ts_enemies::summon(stage.world(), kind, center + Vec3::Y * height, Vec3::Z);
    let picture = |stage: &mut Stage, what: &str| picture(stage, &format!("{name}-{what}"));
    // Stunned enemies stand still, so the first picture shows it at rest.
    play(&mut stage, 0.6);
    let middle = |stage: &mut Stage| {
        let place = stage.world().get::<Body>(foe).map(|body| body.mover.center());
        place.unwrap_or(center + Vec3::Y)
    };
    // From the side of the hero, but not over his shoulder.
    let around = |stage: &mut Stage, turn: f32, lift: f32| {
        let at = middle(stage);
        let world = stage.world();
        let hero = world
            .query_filtered::<&Body, With<Hero>>()
            .iter(world)
            .next()
            .map(|body| body.mover.feet);
        let toward = hero.map_or(Vec3::Z, |hero| (hero - at).with_y(0.0).normalize_or(Vec3::Z));
        let out = Quat::from_rotation_y(turn) * toward * far;
        look(stage, at + out + Vec3::Y * (0.22 * far.min(6.0) + lift), at);
    };
    let follow = |stage: &mut Stage, lift: f32| around(stage, 0.65, lift);
    follow(&mut stage, 0.0);
    picture(&mut stage, "1-stands");
    // The warning and the strike of every attack that it uses.
    let (mut seen, mut is_seen_from_behind) = (Vec::new(), false);
    for _ in 0..60 * 40 {
        play(&mut stage, 1.0 / 60.0);
        let Some((_, deed, share)) = enemy(&mut stage) else {
            break;
        };
        match deed {
            // It stands between the camera and the hero.
            Some(Deed::Windup) if (0.4..0.7).contains(&share) && !is_seen_from_behind => {
                around(&mut stage, 3.0, 0.4);
                picture(&mut stage, "2-warns-behind");
                is_seen_from_behind = true;
            }
            Some(Deed::Windup) if share > 0.85 && !seen.contains(&u8::MAX) => {
                follow(&mut stage, 0.0);
                picture(&mut stage, "2-warns");
                seen.push(u8::MAX);
            }
            Some(Deed::Attack(index)) if share > 0.33 && !seen.contains(&index) => {
                follow(&mut stage, 0.0);
                picture(&mut stage, &format!("3-strikes-{index}"));
                seen.push(index);
                seen.retain(|seen| *seen != u8::MAX);
            }
            _ => {}
        }
        if seen.len() >= 3 && !seen.contains(&u8::MAX) {
            break;
        }
    }
    play(&mut stage, 0.8);
    let strike = |stage: &mut Stage, damage: f32, push: Vec3| {
        let at = middle(stage);
        stage.world().write_message(Strike {
            to: foe,
            by: None,
            damage,
            harm: Harm::Blade,
            at,
            push,
            stun: 0.0,
        });
    };
    strike(&mut stage, 12.0, Vec3::new(0.0, 0.0, -4.0));
    play(&mut stage, 0.07);
    follow(&mut stage, 0.0);
    picture(&mut stage, "4-hurt");
    if let Some(mut conditions) = stage.world().get_mut::<Conditions>(foe) {
        conditions.stunned = 1.5;
    }
    play(&mut stage, 0.9);
    follow(&mut stage, 0.0);
    picture(&mut stage, "5-stunned");
    strike(&mut stage, 1000.0, Vec3::new(0.0, 0.0, -3.0));
    play(&mut stage, 1.8);
    follow(&mut stage, 0.4);
    picture(&mut stage, "6-defeated");
    play(&mut stage, 0.6);
    follow(&mut stage, 0.4);
    picture(&mut stage, "7-dissolves");
    play(&mut stage, 1.0);
    assert!(stage.world().get_entity(foe).is_err(), "it is still there");
    let world = stage.world();
    let life = world
        .query_filtered::<&Life, With<Hero>>()
        .iter(world)
        .next()
        .map(|life| life.now);
    println!("{name}: the hero has {life:?} left");
}
