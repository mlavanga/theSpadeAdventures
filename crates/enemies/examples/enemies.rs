//! Pictures of every enemy: `cargo run -p ts_enemies --example enemies -- [part of a name ...]`.
//!
//! Without a name it takes all of them. They go to `artifacts/enemies`, or where `PICTURES` says. With `CODE=1` the enemies wear what their code
//! makes now, before it is baked.
//!
//! The names that begin with `sign` show what tells a player what to do: the stars, ring and ray, the veil and the way out of the ground, from 4 m
//! and from 12 m. `sign-film` is a fight as the player sees it, and `ambush-film` an ambush with the jaguar as the director sends it. Both also
//! write a list of their pictures, and this makes a film of them:
//! `ffmpeg -f concat -i sign-film.txt -vf fps=30 -pix_fmt yuv420p sign-film.mp4`.
//!
//! `lord-<name>-pictures` shows a lord asleep, awake, with every attack and after his fall, and `lord-<name>-film` a whole fight against him.

use std::fmt::Write;

use bevy::prelude::*;
use ts_collision::STEP_SECONDS;
use ts_contracts::{Act, Deed, Harm, Landmark, Loading, Respawn, SimSet};
use ts_contracts::{AppState, Body, Conditions, Course, Enemy, Game, Hero, Life, MainCamera, Realm, Stage, Strike};
use ts_core::{Difficulty, EnemyKind, Family, HeroId};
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
    for far in [4.0, 12.0] {
        for (what, show) in SIGNS {
            let name = format!("sign-{what}-{far}m");
            if is_wanted(&name) {
                show(far, &name);
            }
        }
    }
    if is_wanted("sign-film") {
        sign_film("sign-film");
    }
    if is_wanted("ambush-film") {
        ambush_film("ambush-film");
    }
    for lord in &LORDS {
        let name = format!("lord-{}-pictures", lord.0.key());
        if is_wanted(&name) {
            lord_pictures(lord, &name);
        }
        let name = format!("lord-{}-film", lord.0.key());
        if is_wanted(&name) {
            lord_film(lord, &name);
        }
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

/// The pictures of one sign: from how far away, and the beginning of their names.
type Show = fn(f32, &str);

const SIGNS: [(&str, Show); 5] = [
    ("stars", stars),
    ("ring", ring),
    ("ray", ray),
    ("veil", veil),
    ("rises", rises),
];

/// A hero who dodges everything, `apart` metres from an enemy that hunts him, and a figure that shows where he stands.
fn duel(kind: EnemyKind, apart: f32) -> (Stage, Entity, Entity) {
    let Set { mut stage, center } = set(apart);
    let world = stage.world();
    if !world.resource::<Ready>().0.contains(&kind) && kind.family() == Family::Mostro {
        // Until it has a body of its own it goes as a spider.
        let model = kinds::model(kind).or_else(|| kinds::model(kind.elder()));
        let model = model.unwrap_or_else(|| panic!("{kind:?} has no code"));
        ts_enemies::try_on(world, kind, &model, move || kinds::motion(kind))
            .unwrap_or_else(|why| panic!("{kind:?}: {why}"));
    }
    let hero = prey(&mut stage);
    let foe = ts_enemies::summon(stage.world(), kind, center + Vec3::Y * 0.05, Vec3::Z);
    (stage, hero, foe)
}

/// The hero, whom nothing can hurt now, with a figure.
fn prey(stage: &mut Stage) -> Entity {
    let world = stage.world();
    let figure = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(Capsule3d::new(0.3, 1.1)));
    let cloth = StandardMaterial {
        base_color: Color::srgb(0.75, 0.72, 0.65),
        perceptual_roughness: 0.9,
        ..default()
    };
    let cloth = MeshMaterial3d(world.resource_mut::<Assets<StandardMaterial>>().add(cloth));
    let mut heroes = world.query_filtered::<(Entity, &mut Conditions), With<Hero>>();
    let Some((hero, mut conditions)) = heroes.iter_mut(world).next() else {
        panic!("nobody to hunt");
    };
    conditions.untouchable = 1e9;
    world.spawn((figure, cloth, Transform::from_xyz(0.0, 0.85, 0.0), ChildOf(hero)));
    hero
}

fn feet(stage: &mut Stage, who: Entity) -> Vec3 {
    let body = stage.world().get::<Body>(who);
    body.map_or(Vec3::ZERO, |body| body.mover.feet)
}

/// Looks at something from `far` metres away, over the shoulder of the hero and a little from the side.
fn behind(stage: &mut Stage, (hero, foe): (Entity, Entity), at: Vec3, far: f32) {
    let back = feet(stage, hero) - feet(stage, foe);
    let back = Quat::from_rotation_y(0.5) * back.with_y(0.0).normalize_or(Vec3::Z);
    let up = 0.4 + 0.36 * far.min(6.5);
    look(
        stage,
        at + back * (far * far - up * up).max(1.0).sqrt() + Vec3::Y * up,
        at + Vec3::Y * 0.5,
    );
}

/// Waits until the enemy does this. What it does and how much of that is over say so.
fn until(stage: &mut Stage, what: &str, is_time: impl Fn(Option<Deed>, f32, &Conditions) -> bool) {
    for _ in 0..60 * 60 {
        play(stage, 1.0 / 60.0);
        let world = stage.world();
        let mut foes = world.query_filtered::<(&Act, &Conditions), With<Enemy>>();
        if foes
            .iter(world)
            .any(|(act, conditions)| is_time(act.deed, act.share(), conditions))
        {
            return;
        }
    }
    panic!("waited in vain for: {what}");
}

/// The yellow star before the eyes, in the last moment before a blow, and the azure one over the head after a miss.
fn stars(far: f32, name: &str) {
    let (mut stage, hero, foe) = duel(EnemyKind::TrollDelleRadici, 8.0);
    until(&mut stage, "a warning", |deed, share, _| {
        deed == Some(Deed::Windup) && share > 0.8
    });
    let at = feet(&mut stage, foe) + Vec3::Y * 0.8;
    behind(&mut stage, (hero, foe), at, far);
    picture(&mut stage, &format!("{name}-1-dodge"));
    until(&mut stage, "an opening", |_, _, conditions| conditions.exposed > 0.0);
    play(&mut stage, 0.35);
    behind(&mut stage, (hero, foe), at, far);
    picture(&mut stage, &format!("{name}-2-strike-now"));
    // Also from its other side, and when it is nearly over.
    until(&mut stage, "the end", |_, _, conditions| conditions.exposed < 0.25);
    let from = feet(&mut stage, foe) * 2.0 - feet(&mut stage, hero);
    look(
        &mut stage,
        at + (from - at).with_y(0.0).normalize_or(Vec3::Z) * far + Vec3::Y * 1.2,
        at + Vec3::Y * 0.4,
    );
    picture(&mut stage, &format!("{name}-3-nearly-over"));
}

/// The ring that follows the hero, the one that stands still, and the roots that break out of it.
fn ring(far: f32, name: &str) {
    let (mut stage, hero, foe) = duel(EnemyKind::TrollDelleRadici, 9.0);
    let at = feet(&mut stage, hero);
    for (what, wanted, from) in [
        ("1-follows", Deed::Windup, 0.4),
        ("2-stands-still", Deed::Windup, 0.86),
        ("3-breaks-out", Deed::Attack(0), 0.4),
        ("4-sinks-back", Deed::Attack(0), 0.8),
    ] {
        until(&mut stage, what, |deed, share, _| deed == Some(wanted) && share > from);
        behind(&mut stage, (hero, foe), at, far);
        picture(&mut stage, &format!("{name}-{what}"));
    }
}

fn ray(far: f32, name: &str) {
    let (mut stage, hero, foe) = duel(EnemyKind::TorrettaLaser, 12.0);
    let at = feet(&mut stage, hero) + Vec3::Y * 0.6;
    for (what, wanted, from) in [
        ("1-aims", Deed::Windup, 0.4),
        ("2-stands-still", Deed::Windup, 0.86),
        ("3-burns", Deed::Attack(0), 0.4),
    ] {
        until(&mut stage, what, |deed, share, _| deed == Some(wanted) && share > from);
        behind(&mut stage, (hero, foe), at, far);
        picture(&mut stage, &format!("{name}-{what}"));
    }
}

/// The jaguar in its veil, and how it comes out of it when it warns.
fn veil(far: f32, name: &str) {
    let (mut stage, hero, foe) = duel(EnemyKind::GiaguaroDOmbra, 16.0);
    let show = |stage: &mut Stage, what: &str| {
        let at = feet(stage, foe);
        behind(stage, (hero, foe), at, far);
        picture(stage, &format!("{name}-{what}"));
    };
    play(&mut stage, 0.7);
    show(&mut stage, "1-prowls");
    until(&mut stage, "a warning", |deed, share, _| {
        deed == Some(Deed::Windup) && share > 0.7
    });
    show(&mut stage, "2-warns");
}

/// Out of the ground: the soil trembles, it pushes itself up, and there it stands.
fn rises(far: f32, name: &str) {
    let (mut stage, hero, foe) = duel(EnemyKind::TrollDelleRadici, 8.0);
    let at = feet(&mut stage, foe) + Vec3::Y * 0.5;
    let mut passed = 0.0;
    for (what, seconds) in [("1", 0.38), ("2", 0.55), ("3", 0.75), ("4", 1.3)] {
        play(&mut stage, seconds - passed);
        behind(&mut stage, (hero, foe), at, far);
        picture(&mut stage, &format!("{name}-{what}"));
        // The world went on for some frames while the picture was taken.
        passed = seconds + 0.04;
    }
}

/// As the player sees it, from behind the hero: one comes out of the ground, the ring appears, he steps aside, the roots miss him, and he strikes
/// while the star shines. The same with the ray of a turret, and with the jaguar.
fn sign_film(name: &str) {
    let mut film = Film::new(name);
    for (kind, apart, seconds) in [
        (EnemyKind::TrollDelleRadici, 8.0, 7.5),
        (EnemyKind::TorrettaLaser, 12.0, 4.5),
        (EnemyKind::GiaguaroDOmbra, 13.0, 6.0),
    ] {
        let (mut stage, hero, foe) = duel(kind, apart);
        film.last = clock(&mut stage);
        let start = film.last;
        let mut eye: Option<(Vec3, Vec3)> = None;
        let mut struck = 0.0;
        while film.last - start < seconds {
            let (his, its) = (feet(&mut stage, hero), feet(&mut stage, foe));
            let back = (his - its).with_y(0.0).normalize_or(Vec3::Z);
            let aside = is_time_to_flee(&mut stage, foe).then(|| Vec3::Y.cross(back) * 5.5);
            stage.world().resource_mut::<stand_in::Errand>().go = aside.unwrap_or_default();
            if is_open(&mut stage, foe) && film.last - struck > 0.45 {
                struck = film.last;
                hit(&mut stage, (hero, foe), 12.0);
            }
            // The camera follows softly.
            let wanted = (his + back * 4.4 + Vec3::Y * 2.3, his.lerp(its, 0.45) + Vec3::Y * 1.0);
            let eye = eye.get_or_insert(wanted);
            *eye = (eye.0.lerp(wanted.0, 0.18), eye.1.lerp(wanted.1, 0.18));
            let (from, to) = *eye;
            look(&mut stage, from, to);
            film.shoot(&mut stage);
        }
    }
    film.write();
}

/// Pictures one after the other, and the list that says how long each of them is seen.
struct Film {
    name: String,
    list: String,
    count: usize,
    last: f32,
}

impl Film {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            list: String::from("ffconcat version 1.0\n"),
            count: 0,
            last: 0.0,
        }
    }

    fn shoot(&mut self, stage: &mut Stage) {
        let file = format!("{}-{:03}", self.name, self.count);
        stage.play(1.0 / 60.0);
        picture(stage, &file);
        let now = clock(stage);
        let _ = writeln!(self.list, "file {file}.png\nduration {:.4}", now - self.last);
        self.last = now;
        self.count += 1;
    }

    fn write(&self) {
        let path = format!("{}/{}.txt", folder(), self.name);
        std::fs::write(&path, &self.list).unwrap_or_else(|why| panic!("{path}: {why}"));
    }
}

/// Seconds for which the world has been going on.
fn clock(stage: &mut Stage) -> f32 {
    stage.world().resource::<Time<Virtual>>().elapsed_secs()
}

fn act(stage: &mut Stage, foe: Entity) -> Act {
    stage.world().get::<Act>(foe).copied().unwrap_or_default()
}

/// The mark of the blow stands still now, or the blow is on its way.
fn is_time_to_flee(stage: &mut Stage, foe: Entity) -> bool {
    let act = act(stage, foe);
    match act.deed {
        Some(Deed::Windup) => act.share() > 0.82,
        Some(Deed::Attack(_)) => act.share() < 0.4,
        _ => false,
    }
}

fn is_open(stage: &mut Stage, foe: Entity) -> bool {
    let conditions = stage.world().get::<Conditions>(foe);
    conditions.is_some_and(|conditions| conditions.exposed > 0.0)
}

/// A blow of the hero.
fn hit(stage: &mut Stage, (hero, foe): (Entity, Entity), damage: f32) {
    let (his, its) = (feet(stage, hero), feet(stage, foe));
    stage.world().write_message(Strike {
        to: foe,
        by: Some(hero),
        damage,
        harm: Harm::Blade,
        at: its + Vec3::Y,
        push: (its - his).with_y(0.0).normalize_or(Vec3::Z) * 2.0,
        stun: 0.0,
    });
}

/// A hero of level 3 strolls through the forest, and the director sends a group with the jaguar. He does not know it. When it warns he turns
/// around, as a player does who hears it, steps aside, and strikes while the star shines.
fn ambush_film(name: &str) {
    let Set { mut stage, center } = set(14.0);
    let hero = prey(&mut stage);
    stage.world().resource_mut::<Game>().0.level = 3;
    // In a wide circle.
    let stroll = |stage: &mut Stage| {
        let out = (feet(stage, hero) - center - Vec3::Z * 6.0).with_y(0.0);
        let far = out.length().max(0.1);
        (Vec3::Y.cross(out) / far - out * (0.12 * (far - 9.0) / far)).normalize_or(Vec3::Z)
    };
    let go = |stage: &mut Stage, way: Vec3| stage.world().resource_mut::<stand_in::Errand>().go = way;
    let watch = |stage: &mut Stage, view: Vec3, ahead: f32| {
        let his = feet(stage, hero);
        let from = his - view * 4.6 + Vec3::Y * 2.4;
        look(stage, from, his + view * ahead + Vec3::Y * 1.1);
    };
    // Every beginning brings another group.
    let foe = (1..40).find_map(|seed| {
        stage.world().resource_mut::<Game>().0.seed = seed;
        stage.world().write_message(Respawn);
        play(&mut stage, 0.1);
        for second in 0..200 {
            for _ in 0..15 {
                let way = stroll(&mut stage);
                go(&mut stage, way * 3.0);
                watch(&mut stage, way, 3.0);
                play(&mut stage, 1.0 / 15.0);
            }
            let world = stage.world();
            let mut foes = world.query::<(Entity, &Enemy)>();
            let group: Vec<_> = foes.iter(world).map(|(foe, enemy)| (foe, enemy.kind)).collect();
            if !group.is_empty() {
                println!("beginning {seed}: after {second} s come {group:?}");
                let jaguar = group.iter().find(|(_, kind)| *kind == EnemyKind::GiaguaroDOmbra);
                return jaguar.map(|(foe, _)| *foe);
            }
        }
        None
    });
    let foe = foe.unwrap_or_else(|| panic!("the jaguar never comes"));
    let mut film = Film::new(name);
    film.last = clock(&mut stage);
    let (start, mut struck, mut fallen) = (film.last, 0.0, None);
    let mut view = stroll(&mut stage);
    while film.last - start < 24.0 && fallen.is_none_or(|fallen| film.last - fallen < 3.2) {
        let toward = (feet(&mut stage, foe) - feet(&mut stage, hero)).with_y(0.0);
        let (far, toward) = (toward.length(), toward.normalize_or(Vec3::Z));
        let act = act(&mut stage, foe);
        if act.deed == Some(Deed::Down) && fallen.is_none() {
            fallen = Some(film.last);
        }
        let is_open = is_open(&mut stage, foe) && fallen.is_none();
        let is_noticed = act.deed.is_some() || is_open;
        let way = if is_time_to_flee(&mut stage, foe) {
            Vec3::Y.cross(toward) * 5.5
        } else if is_open && far > 1.8 {
            toward * 6.0
        } else if is_noticed {
            Vec3::ZERO
        } else {
            stroll(&mut stage) * 3.0
        };
        go(&mut stage, way);
        if is_open && far < 3.2 && film.last - struck > 0.4 {
            struck = film.last;
            hit(&mut stage, (hero, foe), 40.0);
        }
        let wanted = if is_noticed { toward } else { stroll(&mut stage) };
        let turned = view.lerp(wanted, if is_noticed { 0.30 } else { 0.10 });
        view = turned.with_y(0.0).normalize_or(wanted);
        watch(&mut stage, view, if is_noticed { 0.5 * far } else { 3.0 });
        let (frame, time, share) = (film.count, film.last - start, act.share());
        println!(
            "{frame:03} {time:5.2} s {far:5.1} m, open: {is_open}, {:?} {share:.2}",
            act.deed
        );
        film.shoot(&mut stage);
    }
    film.write();
}

/// The lords, and the landmarks in which they reign.
const LORDS: [(EnemyKind, &str); 3] = [
    (EnemyKind::Mapinguari, "luogo-radura"),
    (EnemyKind::ColossoDisboscatore, "luogo-piazzale"),
    (EnemyKind::ReDellaFangaia, "luogo-trono"),
];

/// An arena on the meadow behind the course whose lord is asleep, and the hero, whom nothing can hurt, on its rim.
fn arena((lord, name): &(EnemyKind, &'static str)) -> (Stage, Entity, Entity, Vec3) {
    let Set { mut stage, .. } = set(12.0);
    let hero = prey(&mut stage);
    let world = stage.world();
    let mut realm = world.resource_mut::<Realm>();
    let center = Vec3::new(0.0, realm.solids.ground(0.0, 58.0), 58.0);
    realm.places.altars.clear();
    realm.places.landmarks = vec![Landmark {
        name,
        center,
        radius: 18.0,
    }];
    put(&mut stage, hero, center + Vec3::new(-19.0, 0.05, 4.0));
    play(&mut stage, 0.3);
    let world = stage.world();
    let mut foes = world.query::<(Entity, &Enemy)>();
    let own = foes
        .iter(world)
        .find(|(_, enemy)| enemy.kind == *lord)
        .map(|(own, _)| own);
    (
        stage,
        hero,
        own.unwrap_or_else(|| panic!("{lord:?} is not there")),
        center,
    )
}

fn put(stage: &mut Stage, who: Entity, at: Vec3) {
    let height = stage.world().resource::<Realm>().solids.ground(at.x, at.z);
    if let Some(mut body) = stage.world().get_mut::<Body>(who) {
        body.mover.feet = at.with_y(height + 0.02);
    }
}

/// From the side of the hero, so far away and so much around him to the side.
fn around(stage: &mut Stage, (hero, foe): (Entity, Entity), (far, turn, up): (f32, f32, f32)) {
    let (his, its) = (feet(stage, hero), feet(stage, foe));
    let toward = (his - its).with_y(0.0).normalize_or(Vec3::Z);
    let out = Quat::from_rotation_y(turn) * toward * far;
    look(stage, its + out + Vec3::Y * up, its + Vec3::Y * 2.3);
}

/// Asleep, roaring, every warning and every strike from 9 m away, and how he lies there.
fn lord_pictures(lord: &(EnemyKind, &'static str), name: &str) {
    let (mut stage, hero, foe, center) = arena(lord);
    let both = (hero, foe);
    let near = (8.5, 0.55, 1.7);
    let show = |stage: &mut Stage, view: (f32, f32, f32), what: &str| {
        around(stage, both, view);
        picture(stage, &format!("{name}-{what}"));
    };
    play(&mut stage, 3.0);
    show(&mut stage, near, "0-sleeps");
    put(&mut stage, hero, center + Vec3::X * -12.0);
    hit(&mut stage, both, 1.0);
    play(&mut stage, 1.1);
    show(&mut stage, near, "1-roars");
    show(&mut stage, (8.5, 3.6, 3.0), "1-roars-behind");
    show(&mut stage, (17.0, 0.1, 2.2), "1-roars-far");
    let attacks = ts_ai::species(lord.0).attacks.len();
    let mut seen: Vec<(u8, bool)> = Vec::new();
    for step in 0..60 * 150 {
        if step % 200 == 0 {
            let far = [3.0, 8.0, 15.0, 6.5][step / 200 % 4];
            let away = Quat::from_rotation_y(step as f32 * 0.013) * Vec3::Z * far;
            let at = feet(&mut stage, foe) + away;
            put(&mut stage, hero, center + (at - center).clamp_length_max(15.0));
        }
        if step == 200 * 8 {
            // Now he also uses what he keeps for later.
            let full = stage.world().get::<Life>(foe).map_or(0.0, |life| life.full);
            hit(&mut stage, both, 0.4 * full);
        }
        play(&mut stage, 1.0 / 60.0);
        let act = act(&mut stage, foe);
        let index = mood(&mut stage, foe);
        let Some(index) = index else { continue };
        let is_strike = matches!(act.deed, Some(Deed::Attack(_)));
        let is_time = if is_strike {
            act.share() > 0.36
        } else {
            act.share() > 0.8
        };
        if is_time && !seen.contains(&(index, is_strike)) {
            seen.push((index, is_strike));
            show(&mut stage, near, &format!("2-attack-{index}-{}", u8::from(is_strike)));
        }
        if seen.len() == 2 * attacks {
            break;
        }
    }
    println!("{name}: {seen:?}");
    for _ in 0..200 {
        hit(&mut stage, both, 60.0);
        play(&mut stage, 1.0 / 60.0);
    }
    show(&mut stage, near, "3-lies");
    play(&mut stage, 1.0);
    show(&mut stage, near, "4-dissolves");
}

/// The attack that he announces or carries out.
fn mood(stage: &mut Stage, foe: Entity) -> Option<u8> {
    ts_enemies::attack_of(stage.world(), foe)
}

/// The whole fight as the player sees it: the hero comes in, the lord wakes up and calls for help, the hero gets out of the way of every blow and
/// strikes when the star shines, and at last the lord falls.
fn lord_film(lord: &(EnemyKind, &'static str), name: &str) {
    let (mut stage, hero, foe, center) = arena(lord);
    let both = (hero, foe);
    let mut film = Film::new(name);
    film.last = clock(&mut stage);
    let (start, mut struck, mut fallen) = (film.last, 0.0, None);
    let mut eye: Option<(Vec3, Vec3)> = None;
    let full = stage.world().get::<Life>(foe).map_or(0.0, |life| life.full);
    while film.last - start < 46.0 && fallen.is_none_or(|fallen| film.last - fallen < 5.5) {
        let (his, its) = (feet(&mut stage, hero), feet(&mut stage, foe));
        let toward = (its - his).with_y(0.0);
        let (far, toward) = (toward.length(), toward.normalize_or(Vec3::Z));
        let act = act(&mut stage, foe);
        if act.deed == Some(Deed::Down) && fallen.is_none() {
            fallen = Some(film.last);
        }
        let is_open = is_open(&mut stage, foe) && fallen.is_none();
        let seconds = film.last - start;
        let way = if fallen.is_some() {
            Vec3::ZERO
        } else if is_time_to_flee(&mut stage, foe) {
            Vec3::Y.cross(toward) * 6.0 - toward * 1.5
        } else if is_open && far > 3.0 {
            toward * 6.0
        } else if far > 9.0 {
            toward * if seconds < 4.0 { 3.0 } else { 5.0 }
        } else if far < 4.5 && !is_open {
            Vec3::Y.cross(toward) * 3.0 - toward * 2.0
        } else {
            Vec3::Y.cross(toward) * 2.5
        };
        // Not out of the arena.
        let out = (his - center).with_y(0.0);
        let way = if out.length() > 15.0 && way.dot(out) > 0.0 && seconds > 4.0 {
            way - 1.3 * out.normalize() * way.length()
        } else {
            way
        };
        stage.world().resource_mut::<stand_in::Errand>().go = way;
        let pause = if is_open { 0.45 } else { 0.8 };
        if far < 4.2 && film.last - struck > pause && fallen.is_none() && seconds > 5.0 {
            struck = film.last;
            // A lord whose openings are rarer falls in the same time.
            let hard = if lord.0 == EnemyKind::Mapinguari { 1.0 } else { 1.9 };
            hit(&mut stage, both, hard * if is_open { 0.055 } else { 0.022 } * full);
        }
        let wanted = (his - toward * 6.2 + Vec3::Y * 2.9, his.lerp(its, 0.5) + Vec3::Y * 1.7);
        let eye = eye.get_or_insert(wanted);
        *eye = (eye.0.lerp(wanted.0, 0.14), eye.1.lerp(wanted.1, 0.18));
        let (from, to) = *eye;
        look(&mut stage, from, to);
        film.shoot(&mut stage);
    }
    println!("{name}: he has fallen: {fallen:?}");
    film.write();
}

/// The stand-in lets only what it knows run out.
fn run_out(mut all: Query<&mut Conditions>) {
    for mut conditions in &mut all {
        conditions.exposed = (conditions.exposed - STEP_SECONDS).max(0.0);
        conditions.guarded = (conditions.guarded - STEP_SECONDS).max(0.0);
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
            .add_systems(FixedUpdate, run_out.in_set(SimSet::Damage))
            .add_systems(OnEnter(AppState::InGame), |mut commands: Commands| {
                commands.spawn((Camera3d::default(), MainCamera, Transform::default()));
            });
    });
    stage.play(0.1);
    let start = std::time::Instant::now();
    stage.play_until("all bodies", |world| {
        world.resource::<Ready>().0.len() == BODIES.len() + LORDS.len()
    });
    println!(
        "everybody is dressed after {:.0} ms",
        start.elapsed().as_secs_f32() * 1e3
    );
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
