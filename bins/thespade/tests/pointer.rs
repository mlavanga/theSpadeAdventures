//! Plays the real forest with the real camera, without pictures and without enemies: what the pointer means comes from what the
//! camera shows. One click leads over every vine, and nobody ever gets stuck.

use std::f32::consts::TAU;
use std::thread;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Floor, Nearby};
use ts_contracts::{
    AppState, Body, ContractsPlugin, FrameInput, Game, Hero, Intent, MainAction, MainCamera, Realm, Respawn, Vine,
    Vines, Way,
};
use ts_core::{Difficulty, HeroId, Progress, Rng};

const SECOND: u32 = 60;
/// Half of the picture: up and to the right, for the usual angle of view.
const HALF: Vec2 = Vec2::new(0.554 * 16.0 / 9.0, 0.554);

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

struct Play {
    app: App,
    nearby: Nearby,
    vines: Vec<Vine>,
    floors: Vec<Floor>,
}

impl Play {
    fn new(difficulty: Difficulty) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        let (rest, floors) = (vines.0.clone(), realm.solids.floors().to_vec());
        let mut app = App::new();
        app.add_plugins((
            TimePlugin,
            StatesPlugin,
            ContractsPlugin,
            ts_player::PlayerPlugin,
            ts_camera::CameraPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .insert_resource(realm)
        .insert_resource(vines)
        .insert_resource(Game(Progress::new(HeroId::Ambra, difficulty, 1)));
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let mut play = Self {
            app,
            nearby: Nearby::default(),
            vines: rest,
            floors,
        };
        play.wait(20);
        play
    }

    fn step(&mut self, intent: Intent) {
        self.app.insert_resource(intent);
        self.app.update();
        self.app.insert_resource(Intent::default());
        self.app.insert_resource(FrameInput::default());
    }

    fn wait(&mut self, steps: u32) {
        (0..steps).for_each(|_| self.step(Intent::default()));
    }

    fn hero<T: Component + Clone>(&mut self) -> T {
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<&T, With<Hero>>();
        heroes.single(world).expect("there is one hero").clone()
    }

    fn feet(&mut self) -> Vec3 {
        self.hero::<Body>().mover.feet
    }

    fn is_on_ground(&mut self) -> bool {
        self.hero::<Body>().mover.ground.is_some()
    }

    fn holds_vine(&mut self) -> bool {
        matches!(self.hero::<Way>(), Way::Vine(_) | Way::Climb(..))
    }

    /// A new hero without any plans, and vines at rest.
    fn begin(&mut self, feet: Vec3, look: Vec3) {
        self.app.world_mut().resource_mut::<Game>().0.altar = Some(feet.to_array());
        self.app.world_mut().write_message(Respawn);
        self.app.insert_resource(Vines(self.vines.clone()));
        self.wait(3);
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
        heroes.iter_mut(world).for_each(|mut body| body.turn_to(look, 9.0));
        self.wait(100);
    }

    fn eye(&mut self) -> Transform {
        let world = self.app.world_mut();
        let mut cameras = world.query_filtered::<&Transform, With<MainCamera>>();
        *cameras.single(world).expect("there is one camera")
    }

    /// Through a place of the picture, from -1 to 1 to the right and up.
    fn ray(&mut self, at: Vec2) -> Ray3d {
        let eye = self.eye();
        let direction = eye.rotation * (at * HALF).extend(-1.0);
        Ray3d::new(eye.translation, Dir3::new(direction).expect("a direction"))
    }

    fn in_picture(&mut self, place: Vec3) -> Option<Vec2> {
        let eye = self.eye();
        let seen = eye.rotation.inverse() * (place - eye.translation);
        let at = seen.xy() / (-seen.z * HALF);
        (seen.z < -0.1 && at.abs().max_element() < 0.95).then_some(at)
    }

    /// What the ray meets, and whether that is a trunk.
    fn meets(&mut self, ray: Ray3d) -> Option<(Vec3, bool)> {
        const FAR: f32 = 90.0;
        let solids = &self.app.world().resource::<Realm>().solids;
        let hit = solids.cast(&mut self.nearby, ray.origin, ray.direction * FAR, 0.03)?;
        Some((ray.origin + ray.direction * FAR * hit.time, hit.capsule.is_some()))
    }

    /// Whether this beam is between his chest and the camera, and whether something solid is.
    fn hides(&mut self, [from, to]: [Vec3; 2]) -> [bool; 2] {
        /// Half as thick as it is
        const BEAM: f32 = 0.12;
        let (chest, eye) = (self.feet() + Vec3::Y * 1.3, self.eye().translation);
        let is_behind_beam = (0..100).map(|part| chest.lerp(eye, part as f32 / 100.0)).any(|place| {
            let along = (place - from).dot(to - from) / from.distance_squared(to);
            place.distance(from.lerp(to, along.clamp(0.0, 1.0))) < BEAM
        });
        let solids = &self.app.world().resource::<Realm>().solids;
        let hit = solids.cast(&mut self.nearby, chest, eye - chest, 0.0);
        [is_behind_beam, hit.is_some()]
    }

    /// A place of the picture that shows a platform, as close to its middle as possible.
    fn sight(&mut self, floor: Floor) -> Option<Vec2> {
        const RINGS: u32 = 8;
        const SIDES: u32 = 16;
        (0..RINGS * SIDES).find_map(|index| {
            let angle = (index % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU;
            let far = (floor.radius - 0.5) * (index / SIDES + 1) as f32 / RINGS as f32;
            let place = floor.center + Vec3::new(angle.sin(), 0.0, angle.cos()) * far;
            let at = self.in_picture(place)?;
            let ray = self.ray(at);
            let (met, is_trunk) = self.meets(ray)?;
            (!is_trunk && met.distance(place) < 0.3).then_some(at)
        })
    }

    /// Where in the picture a vine or a platform near by can be seen: any one of them.
    fn sights(&mut self, rng: &mut Rng) -> Option<Vec2> {
        let feet = self.feet();
        let grips = self.vines.iter().map(|vine| vine.tip + Vec3::Y * 1.5);
        let rims = self.floors.iter().map(|floor| floor.center + Vec3::X * 2.0);
        let near = grips
            .chain(rims)
            .filter(|place| (3.0..24.0).contains(&flat(*place - feet).length()));
        let near: Vec<Vec3> = near.collect();
        let mut seen = vec![];
        for place in near {
            let Some(at) = self.in_picture(place) else { continue };
            let (ray, eye) = (self.ray(at), self.eye().translation);
            let is_free = self
                .meets(ray)
                .is_none_or(|(met, _)| met.distance(eye) > place.distance(eye) - 0.5);
            seen.extend(is_free.then_some(at));
        }
        (!seen.is_empty()).then(|| seen[rng.below(seen.len())])
    }

    /// On foot to the nearest vine.
    fn walk_to_a_vine(&mut self) -> Vec3 {
        let feet = self.feet();
        let ways = self.vines.iter().map(|vine| flat(vine.tip - feet));
        ways.min_by(|one, other| one.length().total_cmp(&other.length()))
            .map_or(Vec3::ZERO, Vec3::normalize_or_zero)
    }

    fn go(&mut self, x: f32, y: f32) -> Vec3 {
        let ahead = flat(*self.eye().forward()).normalize_or(Vec3::NEG_Z);
        (ahead * y + ahead.cross(Vec3::Y) * x).normalize_or_zero()
    }
}

/// Seconds for which nothing may stand between the camera and the hero who has just come up a ladder: the wood that holds the ladder, and
/// everything that is solid.
const BEHIND_BEAM: f32 = 0.31;
const BEHIND_TRUNK: f32 = 1.3;

/// Whoever has climbed a ladder looks around for the next vine. The beam that holds the ladder is right above his head then, and the trunk of
/// the platform beside him.
#[test]
fn on_top_of_every_ladder_he_is_seen_from_all_sides() {
    let faults: Vec<String> = thread::scope(|scope| {
        let sides = [1.0, -1.0].map(|side| scope.spawn(move || looks_around_on_every_ladder(side)));
        sides
            .into_iter()
            .flat_map(|side| side.join().expect("a thread that ends"))
            .collect()
    });
    assert!(faults.is_empty(), "{} fail: {faults:#?}", faults.len());
}

/// Turns the view once around to one side at the top of every ladder. Returns where the hero was hidden for too long.
fn looks_around_on_every_ladder(side: f32) -> Vec<String> {
    const ROUND: u32 = 3 * SECOND;
    let mut play = Play::new(Difficulty::Facile);
    let ladders: Vec<Vine> = play.vines.iter().copied().filter(|vine| vine.is_ladder).collect();
    assert!(ladders.len() > 90, "only {} ladders", ladders.len());
    let (mut worst, mut faults) = ([0.0_f32; 2], vec![]);
    for ladder in &ladders {
        let beam = ladder.beam.expect("a ladder hangs from a beam");
        let far = |floor: &&Floor| floor.center.distance(ladder.anchor);
        let floor = play.floors.iter().min_by(|one, other| far(one).total_cmp(&far(other)));
        let floor = *floor.expect("a platform");
        let top = ladder.anchor.with_y(floor.center.y + 0.05);
        play.begin(top, flat(floor.center - top));
        let feet = play.feet();
        assert!(
            play.is_on_ground() && feet.distance(top) < 0.6,
            "nobody can stand at {top:.1}: {feet:.1}"
        );
        let mut hidden = [0.0_f32; 2];
        // Then he looks for a while where the view has come to.
        for step in 0..ROUND + 2 * SECOND {
            let turn = if step < ROUND { side * TAU / ROUND as f32 } else { 0.0 };
            play.app.insert_resource(FrameInput {
                orbit: Vec2::new(turn, 0.0),
                ..default()
            });
            play.step(Intent::default());
            for (seconds, is_hidden) in hidden.iter_mut().zip(play.hides(beam)) {
                *seconds = if is_hidden { *seconds + 1.0 / SECOND as f32 } else { 0.0 };
            }
            worst = [0, 1].map(|index| worst[index].max(hidden[index]));
            if hidden[0] > BEHIND_BEAM || hidden[1] > BEHIND_TRUNK {
                faults.push(format!("{top:.1}, side {side}, step {step}: {hidden:.2?} s"));
                break;
            }
        }
    }
    let (count, [beam, solid]) = (ladders.len(), worst);
    println!(
        "{count} ladders, side {side}: at most {beam:.2} s behind the beam and {solid:.2} s behind something solid"
    );
    faults
}

/// Every platform that can be seen from the one on the other side of a vine is reached by one click.
fn one_click_over_every_vine(difficulty: Difficulty) {
    let mut play = Play::new(difficulty);
    let (mut tried, mut lost) = (0, vec![]);
    for vine in play.vines.clone().iter().filter(|vine| !vine.is_ladder) {
        let mut near = play.floors.clone();
        let far = |floor: &Floor| flat(floor.center - vine.tip).length();
        near.sort_by(|one, other| far(one).total_cmp(&far(other)));
        for (from, to) in [(near[0], near[1]), (near[1], near[0])] {
            let ahead = flat(vine.tip - from.center).normalize();
            play.begin(from.center + ahead * (from.radius - 0.8), ahead);
            let Some(at) = play.sight(to) else { continue };
            tried += 1;
            let pointer = Some(play.ray(at));
            play.step(Intent {
                pointer,
                click: true,
                is_held: true,
                ..default()
            });
            let has_arrived = (0..12 * SECOND).any(|_| {
                play.wait(1);
                let feet = play.feet();
                let is_there = (feet.y - to.center.y).abs() < 0.2 && flat(feet - to.center).length() < to.radius;
                is_there && play.is_on_ground()
            });
            if !has_arrived {
                lost.push(format!("{:.0} to {:.0}, at {:.1}", from.center, to.center, play.feet()));
            }
        }
    }
    assert!(tried >= 20, "only {tried} platforms can be seen");
    assert!(lost.is_empty(), "{} of {tried} on {difficulty:?}: {lost:?}", lost.len());
}

/// Five minutes of random but sensible input, and then every key has to have its effect.
fn five_minutes_of_anything(difficulty: Difficulty) {
    let mut play = Play::new(difficulty);
    let mut rng = Rng::new(difficulty as u64 + 1, "five minutes");
    let home = play.floors[rng.below(play.floors.len())];
    play.begin(home.center + Vec3::X * 2.0, Vec3::X);
    let (mut steps, mut vines) = (0, 0);
    while steps < 5 * 60 * SECOND {
        let mut kind = rng.below(10);
        let mut lasts = (rng.range(0.7, 3.0) * SECOND as f32) as u32;
        let mut at = Vec2::new(rng.range(-0.85, 0.85), rng.range(-0.8, 0.75));
        let mut search = None;
        if kind < 4 {
            // A vine or a platform that he sees near by. Without any he looks for one with the keys.
            match play.sights(&mut rng) {
                Some(sight) => (at, lasts) = (sight, lasts + 3 * SECOND),
                None => (kind, search) = (7, Some(play.walk_to_a_vine())),
            }
        }
        let (x, y) = (rng.range(-1.0, 1.0), rng.range(-0.4, 1.0));
        for step in 0..lasts {
            let before = play.holds_vine();
            let intent = match kind {
                0..5 => Intent {
                    pointer: Some(play.ray(at)),
                    click: step == 0,
                    is_held: step < 6,
                    ..default()
                },
                5 => {
                    at.x = (at.x + 0.004 * x).clamp(-0.9, 0.9);
                    Intent {
                        pointer: Some(play.ray(at)),
                        click: step == 0,
                        is_held: true,
                        ..default()
                    }
                }
                6..8 => Intent {
                    go: search.unwrap_or_else(|| play.go(x, y)),
                    ..default()
                },
                8 => Intent {
                    main: step == 0 || *play.app.world().resource::<MainAction>() == MainAction::LetGo,
                    dodge: step == 40,
                    ..default()
                },
                _ => {
                    play.app.insert_resource(FrameInput {
                        orbit: Vec2::new(0.02 * x, 0.004 * y),
                        ..default()
                    });
                    Intent::default()
                }
            };
            play.step(intent);
            vines += u32::from(!before && play.holds_vine());
        }
        steps += lasts;
    }
    println!("{difficulty:?}: {vines} times on a vine");
    assert!(vines > 3, "{difficulty:?}: hardly ever on a vine: {vines}");
    // Enter lets go of a vine, and then he comes to the ground.
    for _ in 0..8 {
        let main = play.holds_vine();
        play.step(Intent { main, ..default() });
        assert!(!main || !play.holds_vine(), "{difficulty:?}: does not let go");
        (0..4 * SECOND).any(|_| {
            play.wait(1);
            play.is_on_ground()
        });
    }
    assert!(play.is_on_ground(), "{difficulty:?}: never lands, at {}", play.feet());
    let moved = [(0.0, 1.0), (0.0, -1.0), (-1.0, 0.0), (1.0, 0.0)].map(|(x, y)| {
        let before = play.feet();
        for _ in 0..SECOND {
            let go = play.go(x, y);
            play.step(Intent { go, ..default() });
        }
        flat(play.feet() - before).length()
    });
    let answers = moved.iter().filter(|way| **way > 1.0).count();
    assert!(
        answers >= 2,
        "{difficulty:?}: the keys move him {moved:?} at {}",
        play.feet()
    );
    play.wait(SECOND);
    play.step(Intent {
        dodge: true,
        ..default()
    });
    assert_eq!(play.hero::<Way>(), Way::Dash, "{difficulty:?}: does not roll");
}

#[test]
fn one_click_leads_over_every_vine_on_facile() {
    one_click_over_every_vine(Difficulty::Facile);
}

#[test]
fn one_click_leads_over_every_vine_on_medio() {
    one_click_over_every_vine(Difficulty::Medio);
}

#[test]
fn one_click_leads_over_every_vine_on_difficile() {
    one_click_over_every_vine(Difficulty::Difficile);
}

#[test]
fn after_five_minutes_the_hero_still_answers_on_facile() {
    five_minutes_of_anything(Difficulty::Facile);
}

#[test]
fn after_five_minutes_the_hero_still_answers_on_medio() {
    five_minutes_of_anything(Difficulty::Medio);
}

#[test]
fn after_five_minutes_the_hero_still_answers_on_difficile() {
    five_minutes_of_anything(Difficulty::Difficile);
}
