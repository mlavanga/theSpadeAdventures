//! What the player sees of an ordinary fight: the real forest, hero, enemies, blows and camera in fixed steps, only without pictures. Whoever does
//! nothing but press Enter, as the display tells him, has the enemy whom he fights in the picture most of the time.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use bevy::asset::AssetPlugin;
use bevy::ecs::schedule::{InternedScheduleLabel, ScheduleLabel, SingleThreadedExecutor};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::Nearby;
use ts_contracts::{
    Act, AppState, Body, ContractsPlugin, Deed, Enemy, Game, Hero, Hunted, Intent, Life, Loading, MainAction,
    MainCamera, Realm, Respawn, Target, Way,
};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress, Rng};

const SECOND: u32 = 60;
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
/// Half of a picture of 16 to 9 as tangents (`lens` in assets/data/camera.ron).
const HALF: Vec2 = Vec2::new(0.554_309 * 16.0 / 9.0, 0.554_309);
/// Between two presses of Enter
const RHYTHM: u32 = 21;

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

/// Whether a place lies in the picture.
fn is_shown(eye: &Transform, at: Vec3) -> bool {
    let seen = eye.rotation.inverse() * (at - eye.translation);
    seen.z < -0.1 && (seen.xy() / (-seen.z * HALF)).abs().max_element() < 1.0
}

struct Foe {
    who: Entity,
    feet: Vec3,
    far: f32,
    /// It announces a blow, and the star is about to flare up.
    warns: bool,
    /// Some part of it is in the picture.
    is_shown: bool,
}

/// Steps with an enemy at whom the hero aims, those with this one wholly outside the picture, the most of them in a row, and those in which a trunk
/// hides the hero. Jumps of the camera.
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    fights: u32,
    steps: u32,
    outside: u32,
    longest: u32,
    hidden: u32,
    jumps: u32,
}

impl Told {
    fn add(mut self, other: &Told) -> Self {
        self.fights += other.fights;
        self.steps += other.steps;
        self.outside += other.outside;
        self.longest = self.longest.max(other.longest);
        self.hidden += other.hidden;
        self.jumps += other.jumps;
        self
    }

    fn share(&self, steps: u32) -> f32 {
        100.0 * steps as f32 / self.steps.max(1) as f32
    }

    fn say(&self, whose: &str) {
        println!(
            "{whose}: {} fights, {} s: the enemy outside the picture for {:.1} % of the time and {:.1} s at most, the hero hidden for {:.1} %, {} jumps",
            self.fights,
            self.steps / SECOND,
            self.share(self.outside),
            self.longest as f32 / SECOND as f32,
            self.share(self.hidden),
            self.jumps
        );
    }
}

struct Play {
    app: App,
    nearby: Nearby,
    altars: Vec<Vec3>,
}

impl Play {
    fn new(hero: HeroId, held: u8, seed: u64) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        // Not where a lord waits.
        let lords = ["luogo-radura", "luogo-piazzale", "luogo-trono"];
        let marks = realm.places.landmarks.iter().filter(|mark| lords.contains(&mark.name));
        let arenas: Vec<Vec3> = marks.map(|mark| mark.center).collect();
        let is_quiet = |at: &Vec3| arenas.iter().all(|arena| flat(*arena - *at).length() > 60.0);
        let altars = realm.places.altars.iter().copied().filter(is_quiet).collect();
        let mut progress = Progress::new(hero, Difficulty::Facile, seed);
        (progress.weapon, progress.level) = (held, 3);
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            StatesPlugin,
            AssetPlugin {
                file_path: ASSETS.into(),
                ..default()
            },
            ContractsPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_asset::<SkinnedMeshInverseBindposes>()
        .add_plugins((
            ts_player::PlayerPlugin,
            ts_camera::CameraPlugin,
            ts_combat::CombatPlugin,
            ts_powers::PowersPlugin,
            ts_enemies::EnemiesPlugin,
        ))
        .insert_resource(realm)
        .insert_resource(vines)
        .insert_resource(Game(progress));
        app.finish();
        app.cleanup();
        // Every fight has a thread of its own already.
        let labels: [InternedScheduleLabel; 8] = [
            First.intern(),
            PreUpdate.intern(),
            RunFixedMainLoop.intern(),
            FixedFirst.intern(),
            FixedUpdate.intern(),
            Update.intern(),
            PostUpdate.intern(),
            Last.intern(),
        ];
        for label in labels {
            app.edit_schedule(label, |schedule| {
                schedule.set_executor(SingleThreadedExecutor::new());
            });
        }
        let mut frames = 0;
        while !app.world().resource::<Loading>().is_done() {
            app.update();
            thread::sleep(Duration::from_micros(500));
            frames += 1;
            assert!(frames < 20_000, "loading never ends");
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let mut play = Self {
            app,
            nearby: Nearby::default(),
            altars,
        };
        (0..30).for_each(|_| play.step(Intent::default()));
        play
    }

    fn step(&mut self, intent: Intent) {
        self.app.insert_resource(intent);
        self.app.update();
    }

    fn hero(&mut self) -> (Body, Way) {
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<(&Body, &Way, &mut Life), With<Hero>>();
        let (body, way, mut life) = heroes.single_mut(world).expect("there is one hero");
        // Nobody falls: this is about what is seen.
        life.now = life.full;
        (body.clone(), *way)
    }

    fn eye(&mut self) -> Transform {
        let world = self.app.world_mut();
        let mut cameras = world.query_filtered::<&Transform, With<MainCamera>>();
        *cameras.single(world).expect("there is one camera")
    }

    fn foes(&mut self, eye: &Transform, feet: Vec3) -> Vec<Foe> {
        let world = self.app.world_mut();
        let mut enemies = world.query_filtered::<(Entity, &Body, &Life, &Act), With<Enemy>>();
        let living = enemies.iter(world).filter(|(_, _, life, _)| life.now > 0.0);
        let mut foes: Vec<Foe> = living
            .map(|(who, body, _, act)| {
                let (at, shape) = (body.mover.feet, body.mover.shape);
                // Its middle, its head and both of its sides
                let parts = [(0.5, 0.0), (0.95, 0.0), (0.6, 0.8), (0.6, -0.8)];
                let part =
                    |(high, aside): (f32, f32)| at + Vec3::Y * high * shape.height + eye.right() * aside * shape.radius;
                Foe {
                    who,
                    feet: at,
                    far: at.distance(feet),
                    warns: act.deed == Some(Deed::Windup) && act.share() > 0.75,
                    is_shown: parts.into_iter().any(|place| is_shown(eye, part(place))),
                }
            })
            .collect();
        foes.sort_by(|a, b| a.far.total_cmp(&b.far));
        foes
    }

    /// One or two enemies, 17 to 30 metres away and where the player does not see them, as `ts_ai::Hiding` sends them. Whether one of them has found
    /// room.
    fn ambush(&mut self, eye: &Transform, feet: Vec3, rng: &mut Rng) -> bool {
        const KINDS: [EnemyKind; 5] = [
            EnemyKind::RagnoTessitore,
            EnemyKind::DroneSegatore,
            EnemyKind::TrollDiFango,
            EnemyKind::GiaguaroDOmbra,
            EnemyKind::SentinellaTrivella,
        ];
        let mut has_come = false;
        for _ in 0..=rng.below(2) {
            let kind = KINDS[rng.below(KINDS.len())];
            let (solids, nearby) = (&self.app.world().resource::<Realm>().solids, &mut self.nearby);
            let place = (0..60).find_map(|_| {
                let at = feet + rng.heading() * rng.range(17.0, 30.0);
                let at = at.with_y(solids.ground(at.x, at.z));
                let middle = at + Vec3::Y * 1.3;
                let is_open = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].iter().all(|way| {
                    let beside = at + *way;
                    solids.cast(nearby, middle, *way * 1.4, 0.3).is_none()
                        && (solids.ground(beside.x, beside.z) - at.y).abs() < 0.8
                });
                let way = middle - eye.translation;
                let is_seen = way.normalize_or_zero().dot(*eye.forward()) > 0.5
                    && solids.cast(nearby, eye.translation, way, 0.05).is_none();
                (is_open && !is_seen).then_some(at)
            });
            let Some(at) = place else { continue };
            let rise = if kind == EnemyKind::DroneSegatore { 1.4 } else { 0.05 };
            let look = flat(feet - at).normalize_or(Vec3::X);
            ts_enemies::summon(self.app.world_mut(), kind, at + Vec3::Y * rise, look);
            has_come = true;
        }
        has_come
    }

    fn is_on_the_ground(&self, feet: Vec3) -> bool {
        feet.y - self.app.world().resource::<Realm>().solids.ground(feet.x, feet.z) < 1.5
    }

    /// From an altar into the forest until somebody comes, and then twenty seconds at most.
    fn fight(&mut self, rng: &mut Rng, reach: f32) -> Told {
        let altar = self.altars[rng.below(self.altars.len())];
        self.app.world_mut().resource_mut::<Game>().0.altar = Some(altar.to_array());
        self.app.world_mut().write_message(Respawn);
        (0..10).for_each(|_| self.step(Intent::default()));
        let (mut heading, mut slow, mut has_come) = (rng.heading(), 0, false);
        for ran in 0..14 * SECOND {
            let (body, way) = self.hero();
            let feet = body.mover.feet;
            let is_slow = flat(body.mover.velocity).length() < 2.0;
            slow = if is_slow { slow + 1 } else { 0 };
            if slow > 30 {
                (heading, slow) = (rng.heading(), 0);
            }
            let is_at_an_altar = self.altars.iter().any(|altar| flat(*altar - feet).length() < 25.0);
            if ran > 3 * SECOND && way == Way::Free && self.is_on_the_ground(feet) && !is_at_an_altar {
                let eye = self.eye();
                has_come =
                    self.foes(&eye, feet).first().is_none_or(|foe| foe.far > 60.0) && self.ambush(&eye, feet, rng);
                if has_come {
                    break;
                }
            }
            self.go(heading);
        }
        let mut told = Told::default();
        if has_come {
            self.watch(rng, reach, heading, &mut told);
        }
        told
    }

    fn go(&mut self, way: Vec3) {
        self.step(Intent { go: way, ..default() });
    }

    fn watch(&mut self, rng: &mut Rng, reach: f32, heading: Vec3, told: &mut Told) {
        let (mut spell, mut left, mut calm, mut rolled) = (0, 20 * SECOND, 0, None);
        let mut last = self.eye();
        for step in 0..32 * SECOND {
            let (body, _) = self.hero();
            let (eye, feet) = (self.eye(), body.mover.feet);
            let foes = self.foes(&eye, feet);
            let world = self.app.world();
            let target = world.resource::<Target>().0;
            let is_hunted = world.resource::<Hunted>().0.is_some_and(|far| far < 20.0);
            let action = *world.resource::<MainAction>();
            let aimed = foes.iter().find(|foe| Some(foe.who) == target);
            let has_begun = left < 20 * SECOND;
            if aimed.is_none() && !is_hunted {
                calm += 1;
                if has_begun && calm > 100 {
                    break;
                }
                // Until somebody is there he runs on.
                self.go(if has_begun { Vec3::ZERO } else { heading });
                continue;
            }
            told.fights += u32::from(!has_begun);
            (calm, left) = (0, left - 1);
            if left == 0 {
                break;
            }
            // Both stand on the ground: nobody sees through a platform.
            let is_level = |foe: &Foe| (foe.feet.y - feet.y).abs() < 3.0 && self.is_on_the_ground(feet);
            if let Some(foe) = aimed.filter(|foe| foe.far < 25.0 && is_level(foe)) {
                told.steps += 1;
                spell = if foe.is_shown { 0 } else { spell + 1 };
                told.outside += u32::from(!foe.is_shown);
                told.longest = told.longest.max(spell);
                let chest = feet + Vec3::Y * 1.3;
                let solids = &self.app.world().resource::<Realm>().solids;
                let hit = solids.cast(&mut self.nearby, chest, eye.translation - chest, 0.0);
                told.hidden += u32::from(hit.is_some());
                told.jumps += u32::from(eye.translation.distance(last.translation) > 0.8);
            } else {
                spell = 0;
            }
            last = eye;
            let mut intent = Intent::default();
            // He sees the star flare up, and every second time he rolls aside.
            let warns = foes.iter().find(|foe| foe.warns && foe.is_shown && foe.far < 7.0);
            if let Some(foe) = warns.filter(|foe| rolled != Some(foe.who)) {
                rolled = Some(foe.who);
                let aside = flat(foe.feet - feet).normalize_or(Vec3::X).cross(Vec3::Y);
                (intent.go, intent.dodge) = (if rng.below(2) == 0 { aside } else { -aside }, rng.below(2) == 0);
            } else if let Some(foe) = aimed {
                rolled = warns.and(rolled);
                if foe.far > reach {
                    intent.go = flat(foe.feet - feet).normalize_or_zero();
                }
                intent.main = step % RHYTHM == 0 && action == MainAction::Attack;
            }
            self.step(intent);
        }
    }
}

/// So many fights with a weapon, always the same ones.
fn fights(hero: HeroId, held: u8, reach: f32, seed: u64) -> Told {
    const FIGHTS: u64 = 7;
    let mut play = Play::new(hero, held, seed);
    let all = (0..FIGHTS).map(|fight| play.fight(&mut Rng::new(seed * 1000 + fight, "view"), reach));
    all.fold(Told::default(), |sum, told| sum.add(&told))
}

/// An ambush comes from where the player does not look. Before the view turned after the enemy he stood outside the picture for 44 % of these fights
/// with bow and staff and for up to 5.5 seconds on end, and for 17 % of those with blades and hammer.
#[test]
fn whoever_only_presses_enter_sees_the_enemy_whom_he_fights() {
    let jobs = [
        (HeroId::Ambra, 0, 100.0),
        (HeroId::Iara, 0, 100.0),
        (HeroId::Ambra, 1, 3.0),
        (HeroId::Toro, 0, 3.0),
    ];
    let told = Mutex::new([Told::default(); 2]);
    thread::scope(|scope| {
        for (seed, (hero, held, reach)) in (41..).zip(jobs) {
            let told = &told;
            scope.spawn(move || {
                let some = fights(hero, held, reach, seed);
                some.say(hero.weapons()[usize::from(held)].key());
                let mut told = told.lock().expect("nobody failed");
                let kind = &mut told[usize::from(reach < 10.0)];
                *kind = kind.add(&some);
            });
        }
    });
    let [afar, near] = told.into_inner().expect("nobody failed");
    afar.say("from afar");
    near.say("hand to hand");
    for (told, most) in [(afar, 25.0), (near, 20.0)] {
        assert!(told.fights >= 10, "{told:?}");
        assert!(told.share(told.outside) < most, "{told:?}");
        assert!(told.longest < 5 * SECOND, "{told:?}");
        assert!(told.share(told.hidden) < 3.0 && told.jumps < 8, "{told:?}");
    }
}
