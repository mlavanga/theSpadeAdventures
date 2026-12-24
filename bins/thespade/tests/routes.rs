//! Plays every way of the real forest with the rules alone, without pictures and without enemies: a forest that can no longer be
//! crossed fails here.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Floor, Nearby};
use ts_contracts::{
    AppState, Body, ContractsPlugin, Game, Hero, Intent, MainAction, Places, Realm, Respawn, Vine, Way,
};
use ts_core::{Difficulty, HeroId, Progress};

const SECOND: u32 = 60;
/// Longest way from one platform to the next, with the run-up.
const PATIENCE: u32 = 25 * SECOND;

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

struct Play {
    app: App,
    nearby: Nearby,
    /// All of them at rest.
    vines: Vec<Vine>,
    floors: Vec<Floor>,
    places: Places,
}

impl Play {
    fn new(difficulty: Difficulty) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        let (rest, floors, places) = (vines.0.clone(), realm.solids.floors().to_vec(), realm.places.clone());
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, ts_player::PlayerPlugin))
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
            places,
        };
        play.wait(20);
        play
    }

    fn step(&mut self, intent: Intent) {
        self.app.insert_resource(intent);
        self.app.update();
        self.app.insert_resource(Intent::default());
    }

    fn wait(&mut self, steps: u32) {
        (0..steps).for_each(|_| self.step(Intent::default()));
    }

    fn walk(&mut self, way: Vec3, main: bool) {
        self.step(Intent {
            go: flat(way).normalize_or_zero(),
            main,
            ..default()
        });
    }

    fn body(&mut self) -> Body {
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<&Body, With<Hero>>();
        heroes.single(world).expect("there is one hero").clone()
    }

    fn feet(&mut self) -> Vec3 {
        self.body().mover.feet
    }

    fn way(&mut self) -> Way {
        let world = self.app.world_mut();
        *world
            .query_filtered::<&Way, With<Hero>>()
            .single(world)
            .expect("there is one hero")
    }

    fn realm(&self) -> &Realm {
        self.app.world().resource()
    }

    fn action(&self) -> MainAction {
        *self.app.world().resource()
    }

    /// A new hero stands there and looks that way.
    fn begin(&mut self, feet: Vec3, look: Vec3) {
        self.app.world_mut().resource_mut::<Game>().0.place = Some(feet.to_array());
        self.app.world_mut().write_message(Respawn);
        self.wait(20);
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
        heroes.iter_mut(world).for_each(|mut body| body.turn_to(look, 9.0));
        self.wait(2);
    }

    fn stands_on(&mut self, floor: Floor) -> bool {
        let body = self.body().mover;
        let aside = flat(body.feet - floor.center).length();
        body.ground.is_some() && (body.feet.y - floor.center.y).abs() < 0.2 && aside < floor.radius + 0.4
    }

    /// Waits until the hero stands on this platform.
    fn arrives_on(&mut self, floor: Floor, patience: u32) -> bool {
        for _ in 0..patience {
            if self.stands_on(floor) {
                return true;
            }
            self.wait(1);
        }
        false
    }

    fn click(&mut self, ray: Ray3d) {
        self.step(Intent {
            pointer: Some(ray),
            click: true,
            is_held: true,
            ..default()
        });
    }

    /// How a player who may turn the camera sees a place on this platform: neither through a trunk nor close to a vine.
    fn sight(&mut self, floor: Floor, ahead: Vec3) -> Option<Ray3d> {
        let target = self.feet() + Vec3::Y * 1.5;
        let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
        for (pitch, yaw) in [17.0_f32, 35.0, 55.0, 5.0, -8.0]
            .into_iter()
            .flat_map(|pitch| [0.0_f32, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5].map(|yaw| (pitch.to_radians(), yaw)))
        {
            let back = Quat::from_rotation_y(yaw) * -ahead;
            let way = (back * pitch.cos() + Vec3::Y * pitch.sin()) * 5.5;
            let solids = &self.app.world().resource::<Realm>().solids;
            if solids.cast(&mut self.nearby, target, way, 0.25).is_some() {
                continue;
            }
            let eye = target + way;
            for (near, side) in [
                (0.7, 0.0),
                (0.5, 0.6),
                (0.5, -0.6),
                (0.0, 0.8),
                (0.0, -0.8),
                (0.85, 0.3),
                (0.85, -0.3),
            ] {
                let place = floor.center + (aside * side - ahead * near) * floor.radius;
                let path = place - eye;
                let hit = solids.cast(&mut self.nearby, eye, path * 1.05, 0.0);
                let is_seen = hit.is_some_and(|hit| (eye + path * 1.05 * hit.time - place).length() < 0.3);
                if is_seen && self.vines.iter().all(|vine| is_clear(vine, eye, path)) {
                    return Some(Ray3d::new(
                        eye,
                        Dir3::new(path).expect("the platform is not in the camera"),
                    ));
                }
            }
        }
        None
    }

    /// Every vine to swing on with the two platforms that it joins: first all of them one way, then all of them back, so that each
    /// one hangs still again before it is used for the second time.
    fn swings(&self) -> Vec<(usize, Floor, Floor)> {
        let (mut there, mut back) = (Vec::new(), Vec::new());
        for (index, vine) in self.vines.iter().enumerate().filter(|(_, vine)| !vine.is_ladder) {
            let gap = |floor: &Floor| flat(vine.tip - floor.center).length() - floor.radius;
            let mut near: Vec<Floor> = self.floors.to_vec();
            near.retain(|floor| (-4.0..7.0).contains(&(vine.tip.y - floor.center.y)) && gap(floor) < 12.0);
            near.sort_by(|a, b| gap(a).total_cmp(&gap(b)));
            let towards = |floor: &Floor| flat(floor.center - vine.tip).normalize_or_zero();
            let pair = near.iter().enumerate().find_map(|(first, a)| {
                let b = near[first + 1..].iter().find(|b| towards(a).dot(towards(b)) < -0.6)?;
                Some((*a, *b))
            });
            let (a, b) = pair.unwrap_or_else(|| panic!("vine {index} at {:.1} joins no platforms", vine.tip));
            there.push((index, a, b));
            back.push((index, b, a));
        }
        there.extend(back);
        there
    }
}

/// Whether a click along this path would not mean the vine.
fn is_clear(vine: &Vine, eye: Vec3, path: Vec3) -> bool {
    (1..=60).all(|index| {
        let at = eye + path * (index as f32 / 60.0);
        let height = at.y.clamp(vine.anchor.y - vine.length, vine.anchor.y);
        let gap = (at - vine.anchor.with_y(height)).length();
        gap / (at - eye).length().max(1.0) > 0.07
    })
}

/// One click on the next platform, from the far side of this one.
fn swing_by_click(difficulty: Difficulty) {
    let mut play = Play::new(difficulty);
    let swings = play.swings();
    assert!(swings.len() > 40, "only {} ways", swings.len());
    let mut failures = Vec::new();
    for (index, from, to) in swings {
        let ahead = flat(to.center - from.center).normalize();
        play.begin(from.center - ahead * (from.radius - 0.7) + Vec3::Y * 0.05, ahead);
        // If the platform is hidden from here, a player would click on it from elsewhere.
        let from_above = Ray3d::new(to.center - ahead * to.radius * 0.7 + Vec3::Y * 2.0, Dir3::NEG_Y);
        let ray = play.sight(to, ahead).unwrap_or(from_above);
        play.click(ray);
        if !play.arrives_on(to, PATIENCE) {
            failures.push(format!(
                "vine {index} to {:.1}: ends at {:.1}, {:?}",
                to.center,
                play.feet(),
                play.way()
            ));
        }
    }
    assert!(failures.is_empty(), "{difficulty:?}:\n{}", failures.join("\n"));
}

/// The arrow keys and Enter, from the near side: catch the vine, swing, let go over the next platform.
fn swing_by_keys(difficulty: Difficulty) {
    let mut play = Play::new(difficulty);
    let mut failures = Vec::new();
    for (index, from, to) in play.swings() {
        let ahead = flat(to.center - from.center).normalize();
        let tip = play.vines[index].tip;
        play.begin(from.center + ahead * (from.radius - 0.8) + Vec3::Y * 0.05, ahead);
        for _ in 0..2 * SECOND {
            if play.action() == MainAction::Grab(index) {
                break;
            }
            let way = flat(tip - play.feet());
            play.walk(if way.length() > 0.3 { way } else { Vec3::ZERO }, false);
        }
        let is_offered = play.action() == MainAction::Grab(index);
        play.walk(Vec3::ZERO, true);
        for _ in 0..PATIENCE {
            play.walk(ahead, false);
            let body = play.body().mover;
            let gap = flat(to.center - body.feet).length() - to.radius;
            if gap < 1.6 && body.velocity.dot(ahead) > 0.0 && body.feet.y > to.center.y - 0.3 {
                break;
            }
        }
        play.walk(ahead, true);
        if !play.arrives_on(to, 4 * SECOND) {
            let end = play.feet();
            failures.push(format!(
                "vine {index} (offered: {is_offered}) to {:.1}: ends at {end:.1}, {:?}",
                to.center,
                play.way()
            ));
        }
    }
    assert!(failures.is_empty(), "{difficulty:?}:\n{}", failures.join("\n"));
}

#[test]
fn every_vine_carries_the_hero_both_ways_by_click_on_facile() {
    swing_by_click(Difficulty::Facile);
}

#[test]
fn every_vine_carries_the_hero_both_ways_by_click_on_medio() {
    swing_by_click(Difficulty::Medio);
}

#[test]
fn every_vine_carries_the_hero_both_ways_by_keys_on_facile() {
    swing_by_keys(Difficulty::Facile);
}

#[test]
fn every_vine_carries_the_hero_both_ways_by_keys_on_medio() {
    swing_by_keys(Difficulty::Medio);
}

#[test]
fn every_ladder_leads_onto_its_platform() {
    let mut play = Play::new(Difficulty::Facile);
    let ladders: Vec<Vine> = play.vines.iter().copied().filter(|vine| vine.is_ladder).collect();
    assert!(!ladders.is_empty());
    for ladder in ladders {
        let tip = ladder.tip;
        let above = |floor: &&Floor| floor.center.y > tip.y + 2.0 && floor.center.y < ladder.anchor.y + 1.0;
        let away = |floor: &Floor| flat(floor.center - tip).length();
        let floor = play
            .floors
            .iter()
            .filter(above)
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .copied();
        let floor = floor.unwrap_or_else(|| panic!("the ladder at {tip:.1} leads nowhere"));
        let out = flat(tip - floor.center).normalize_or(Vec3::Z);
        let mut feet = tip + out * 5.0;
        feet.y = play.realm().solids.ground(feet.x, feet.z) + 0.05;
        play.begin(feet, -out);
        let eye = play.feet() + out * 5.0 + Vec3::Y * 3.0;
        play.click(Ray3d::new(
            eye,
            Dir3::new(tip + Vec3::Y * 2.0 - eye).expect("a direction"),
        ));
        assert!(
            play.arrives_on(floor, PATIENCE),
            "the ladder at {tip:.1}: ends at {:.1}, {:?}",
            play.feet(),
            play.way()
        );
    }
}

#[test]
fn everything_on_the_ground_is_reached_on_foot_from_the_start() {
    let mut play = Play::new(Difficulty::Facile);
    let places = play.places.clone();
    let ladders = play
        .vines
        .iter()
        .filter(|vine| vine.is_ladder)
        .map(|vine| ("ladder", vine.tip));
    let mut goals: Vec<(&str, Vec3)> = ladders.collect();
    goals.extend(places.seeds.map(|at| ("seed", at)));
    goals.extend(places.altars.iter().map(|at| ("altar", *at)));
    goals.push(("heart", places.heart));
    for (name, at) in goals {
        let ground = play.realm().solids.ground(at.x, at.z);
        if at.y > ground + 3.0 {
            // On a platform: that is what the vines and ladders are for.
            continue;
        }
        play.begin(places.start, flat(at - places.start));
        play.click(Ray3d::new(at.with_y(ground + 2.5), Dir3::NEG_Y));
        let mut still = 0;
        while flat(play.feet() - at).length() > 1.2 && still < 90 {
            let before = play.feet();
            play.wait(1);
            still = if play.feet().distance(before) < 0.01 {
                still + 1
            } else {
                0
            };
        }
        let left = flat(play.feet() - at).length();
        assert!(
            left < 2.5,
            "the {name} at {at:.1}: the hero stops {left:.1} m before it, at {:.1}",
            play.feet()
        );
    }
}
