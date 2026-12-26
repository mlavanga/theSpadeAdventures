//! Plays the ways of the real forest with the rules alone, without pictures and without enemies: a forest that can no longer be
//! crossed fails here.

use std::thread;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Floor, Nearby};
use ts_contracts::{
    AppState, Body, ContractsPlugin, Game, Hero, Intent, MainAction, Places, Realm, Respawn, Vine, Way,
};
use ts_core::{Difficulty, HeroId, MAP, Progress};

const SECOND: u32 = 60;
/// Longest way from one platform to the next, with the run-up.
const PATIENCE: u32 = 25 * SECOND;
/// There are twelve times as many vines as in the forest of the base game. So many threads share them where each one has to be played, and
/// elsewhere every eighth one has to do.
const PARTS: usize = 8;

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
        Self::go_on(Progress::new(HeroId::Ambra, difficulty, 1))
    }

    fn go_on(progress: Progress) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        let (rest, floors, places) = (vines.0.clone(), realm.solids.floors().to_vec(), realm.places.clone());
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, ts_player::PlayerPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(progress));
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
        self.app.world_mut().resource_mut::<Game>().0.altar = Some(feet.to_array());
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

    /// Clicks on this platform. If it is hidden from here, a player would do so from elsewhere.
    fn click_on(&mut self, floor: Floor, ahead: Vec3) {
        let from_above = Ray3d::new(floor.center - ahead * floor.radius * 0.7 + Vec3::Y * 2.0, Dir3::NEG_Y);
        let ray = self.sight(floor, ahead).unwrap_or(from_above);
        self.click(ray);
    }

    /// The vines to swing on, or those of one of several equal parts of them, each with the two platforms that it joins: first all of them one
    /// way, then all of them back, so that each one hangs still again before it is used for the second time.
    fn swings(&self, part: usize, parts: usize) -> Vec<(usize, Floor, Floor)> {
        let (mut there, mut back) = (Vec::new(), Vec::new());
        let swings = self.vines.iter().enumerate().filter(|(_, vine)| !vine.is_ladder);
        for (index, vine) in swings.skip(part).step_by(parts) {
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

    /// The platform that a ladder leads to.
    fn above(&self, ladder: &Vine) -> Floor {
        let tip = ladder.tip;
        let is_above = |floor: &&Floor| floor.center.y > tip.y + 2.0 && floor.center.y < ladder.anchor.y + 1.0;
        let away = |floor: &&Floor| flat(floor.center - tip).length();
        let floors = self.floors.iter().filter(is_above);
        let floor = floors.min_by(|a, b| away(a).total_cmp(&away(b)));
        *floor.unwrap_or_else(|| panic!("the ladder at {tip:.1} leads nowhere"))
    }

    /// How a player who may turn the camera sees a ladder: past trunks and whatever else stands around.
    fn sight_of(&mut self, ladder: &Vine) -> Option<Ray3d> {
        let head = self.feet() + Vec3::Y * 1.5;
        let ahead = flat(ladder.tip - head).normalize_or(Vec3::X);
        let solids = &self.app.world().resource::<Realm>().solids;
        let mut is_free =
            |from: Vec3, path: Vec3, radius: f32| solids.cast(&mut self.nearby, from, path, radius).is_none();
        let turns = [0.0_f32, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5];
        let views = turns.map(|yaw| [20.0_f32, 40.0].map(|pitch| (yaw, pitch.to_radians())));
        views.into_iter().flatten().find_map(|(yaw, pitch)| {
            let back = Quat::from_rotation_y(yaw) * -ahead;
            let way = (back * pitch.cos() + Vec3::Y * pitch.sin()) * 5.5;
            if !is_free(head, way, 0.25) {
                return None;
            }
            let eye = head + way;
            // Behind the ladder is its trunk.
            let mut rungs = [2.0, 3.5, 1.0]
                .map(|height| ladder.tip + Vec3::Y * height - eye)
                .into_iter();
            let seen = rungs.find(|path| is_free(eye, *path * 0.97, 0.05))?;
            Some(Ray3d::new(eye, Dir3::new(seen).expect("a direction")))
        })
    }

    /// Clicks on a ladder, and says whether the hero climbs up to its platform.
    fn climbs(&mut self, ladder: &Vine) -> bool {
        let floor = self.above(ladder);
        let Some(ray) = self.sight_of(ladder) else {
            return false;
        };
        self.click(ray);
        self.arrives_on(floor, PATIENCE)
    }

    /// Clicks on a place on the ground, and says how many metres before it the hero stops.
    fn walks_to(&mut self, at: Vec3) -> f32 {
        let ground = self.realm().solids.ground(at.x, at.z);
        self.click(Ray3d::new(at.with_y(ground + 2.5), Dir3::NEG_Y));
        let mut still = 0;
        while flat(self.feet() - at).length() > 1.2 && still < 90 {
            let before = self.feet();
            self.wait(1);
            let is_still = self.feet().distance(before) < 0.01;
            still = if is_still { still + 1 } else { 0 };
        }
        flat(self.feet() - at).length()
    }
}

/// Lets several threads play, each with a forest and a hero of its own, and gives back what has gone wrong in any of them.
fn share(play: impl Fn(usize) -> Vec<String> + Sync) -> Vec<String> {
    thread::scope(|scope| {
        let play = &play;
        let threads: Vec<_> = (0..PARTS).map(|part| scope.spawn(move || play(part))).collect();
        let failures = threads
            .into_iter()
            .flat_map(|thread| thread.join().expect("a thread that ends"));
        failures.collect()
    })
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
fn swing_by_click(difficulty: Difficulty, part: usize) -> Vec<String> {
    let mut play = Play::new(difficulty);
    let swings = play.swings(part, PARTS);
    assert!(swings.len() > 60, "only {} ways", swings.len());
    let mut failures = Vec::new();
    for (index, from, to) in swings {
        let ahead = flat(to.center - from.center).normalize();
        play.begin(from.center - ahead * (from.radius - 0.7) + Vec3::Y * 0.05, ahead);
        play.click_on(to, ahead);
        if !play.arrives_on(to, PATIENCE) {
            failures.push(format!(
                "vine {index} from {:.1} to {:.1} by click on {difficulty:?}: ends at {:.1}, {:?}",
                from.center,
                to.center,
                play.feet(),
                play.way()
            ));
        }
    }
    failures
}

/// The arrow keys and Enter, from the near side: catch the vine, swing, let go over the next platform.
fn swing_by_keys(difficulty: Difficulty, part: usize) -> Vec<String> {
    let mut play = Play::new(difficulty);
    let mut failures = Vec::new();
    for (index, from, to) in play.swings(part, PARTS) {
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
            failures.push(format!(
                "vine {index} (offered: {is_offered}) from {:.1} to {:.1} by keys on {difficulty:?}: ends at {:.1}, {:?}",
                from.center,
                to.center,
                play.feet(),
                play.way()
            ));
        }
    }
    failures
}

#[track_caller]
fn assert_none(failures: &[String]) {
    assert!(failures.is_empty(), "{} fail:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_vine_carries_the_hero_both_ways_by_click_on_facile() {
    assert_none(&share(|part| swing_by_click(Difficulty::Facile, part)));
}

// Each of these plays others.

#[test]
fn vines_carry_the_hero_both_ways_by_click_on_medio() {
    assert_none(&swing_by_click(Difficulty::Medio, 1));
}

#[test]
fn vines_carry_the_hero_both_ways_by_keys_on_facile() {
    assert_none(&swing_by_keys(Difficulty::Facile, 3));
}

#[test]
fn vines_carry_the_hero_both_ways_by_keys_on_medio() {
    assert_none(&swing_by_keys(Difficulty::Medio, 5));
}

#[test]
fn vines_carry_the_hero_both_ways_by_click_on_difficile() {
    assert_none(&swing_by_click(Difficulty::Difficile, 7));
}

#[test]
fn vines_carry_the_hero_both_ways_by_keys_on_difficile() {
    assert_none(&swing_by_keys(Difficulty::Difficile, 0));
}

#[test]
fn every_ladder_leads_onto_its_platform() {
    let failures = share(|part| {
        let mut play = Play::new(Difficulty::Facile);
        let ladders: Vec<Vine> = play.vines.iter().copied().filter(|vine| vine.is_ladder).collect();
        assert!(ladders.len() > 90, "only {} ladders", ladders.len());
        let mut failures = Vec::new();
        for ladder in ladders.iter().skip(part).step_by(PARTS) {
            let tip = ladder.tip;
            let out = flat(tip - play.above(ladder).center).normalize_or(Vec3::Z);
            let mut feet = tip + out * 5.0;
            feet.y = play.realm().solids.ground(feet.x, feet.z) + 0.05;
            play.begin(feet, -out);
            if !play.climbs(ladder) {
                let (feet, way) = (play.feet(), play.way());
                failures.push(format!("the ladder at {tip:.1}: ends at {feet:.1}, {way:?}"));
            }
        }
        failures
    });
    assert_none(&failures);
}

/// From every altar he walks to the three nearest goals. Every seed on the ground, every arena and the great tree is also reached from the altar
/// nearest to it.
#[test]
fn from_every_altar_the_next_goals_are_reached_on_foot() {
    let failures = share(|part| {
        let mut play = Play::new(Difficulty::Facile);
        let places = play.places.clone();
        let mut goals = vec![("heart", places.heart)];
        goals.extend(places.seeds.map(|at| ("seed", at)));
        goals.extend(
            places
                .landmarks
                .iter()
                .filter(|mark| !mark.is_zone())
                .map(|mark| (mark.name, mark.center)),
        );
        let must = goals.len();
        goals.extend(places.altars.iter().map(|at| ("altar", *at)));
        let ladders = play.vines.iter().filter(|vine| vine.is_ladder);
        goals.extend(ladders.map(|vine| ("ladder", vine.tip)));
        let away = |goal: usize, altar: usize| flat(goals[goal].1 - places.altars[altar]).length();
        let mut ways = Vec::new();
        for altar in 0..places.altars.len() {
            // What lies closer is the altar itself.
            let mut near: Vec<usize> = (0..goals.len()).filter(|goal| away(*goal, altar) > 3.0).collect();
            near.sort_by(|a, b| away(*a, altar).total_cmp(&away(*b, altar)));
            ways.extend(near[..3].iter().map(|goal| (altar, *goal)));
        }
        for goal in 0..must {
            let nearest = (0..places.altars.len()).min_by(|a, b| away(goal, *a).total_cmp(&away(goal, *b)));
            ways.extend(nearest.map(|altar| (altar, goal)));
        }
        ways.sort_unstable();
        ways.dedup();
        let mut failures = Vec::new();
        for (altar, goal) in ways.into_iter().skip(part).step_by(PARTS) {
            let (from, (name, at)) = (places.altars[altar], goals[goal]);
            let ground = play.realm().solids.ground(at.x, at.z);
            if at.y > ground + 3.0 {
                // On a platform: that is what the vines and ladders are for.
                continue;
            }
            play.begin(from, flat(at - from));
            let left = play.walks_to(at);
            if left > 2.5 {
                let feet = play.feet();
                failures.push(format!(
                    "from the altar at {from:.1} to the {name} at {at:.1}: he stops {left:.1} m before it, at {feet:.1}"
                ));
            }
        }
        failures
    });
    assert_none(&failures);
}

/// Somebody goes on with a game of the base version, whose forest was another one: where he stood there may be a trunk, water or nothing now. He
/// wakes at an altar in the part of this forest that has the name of the one he found last, and from there he can go on.
#[test]
fn a_game_of_the_base_version_wakes_at_an_altar_of_this_forest() {
    for found in ["villaggio", "fangaia", "cantiere", "tana", "ceiba"] {
        let found = format!("luogo-{found}");
        let place = Some([-31.25, 12.5, 88.0]);
        let mut play = Play::go_on(Progress {
            map: 1,
            place,
            altar: place,
            places_found: vec!["luogo-villaggio".into(), found.clone()],
            ..Progress::new(HeroId::Iara, Difficulty::Medio, 1)
        });
        assert_eq!(play.app.world().resource::<Game>().0.map, MAP);
        let zone = play.places.landmarks.iter().find(|mark| mark.name == found);
        let zone = zone.expect("a part of the forest").clone();
        let feet = play.feet();
        let away = |altar: &&Vec3| flat(**altar - feet).length();
        let altars = play.places.altars.iter();
        let altar = *altars.min_by(|a, b| away(a).total_cmp(&away(b))).expect("an altar");
        assert!(
            away(&&altar) < 4.5,
            "{found}: wakes {:.1} m from an altar",
            away(&&altar)
        );
        let aside = flat(altar - zone.center).length();
        assert!(aside < zone.radius, "{found}: wakes {aside:.0} m from its middle");
        play.wait(SECOND);
        assert!(
            play.body().mover.ground.is_some(),
            "{found}: hangs in the air at {feet:.1}"
        );
        let pushed = play.feet().distance(feet);
        assert!(
            pushed < 0.01,
            "{found}: something pushes him {pushed} m aside at {feet:.1}"
        );
        let ladders = play.vines.iter().filter(|vine| vine.is_ladder).map(|vine| vine.tip);
        let next = ladders.min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)));
        let left = play.walks_to(next.expect("a ladder"));
        assert!(left < 2.5, "{found}: stops {left:.1} m before the next ladder");
    }
}

/// Up the first ladder, and then over the vines to the three seeds and to the great tree, each time from where the last vine has left the hero.
#[test]
fn a_whole_way_leads_through_the_trees_to_every_seed_and_to_the_heart() {
    let mut play = Play::new(Difficulty::Facile);
    let places = play.places.clone();
    let swings = play.swings(0, 1);
    let nearest = |floors: &[Floor], at: Vec3| {
        let away = |floor: &&Floor| flat(floor.center - at).length();
        *floors
            .iter()
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .expect("a platform")
    };
    let away = |vine: &&Vine| flat(vine.tip - places.start).length();
    let ladders = play.vines.iter().filter(|vine| vine.is_ladder);
    let ladder = *ladders.min_by(|a, b| away(a).total_cmp(&away(b))).expect("a ladder");
    assert!(
        play.climbs(&ladder),
        "the first ladder: ends at {:.1}, {:?}",
        play.feet(),
        play.way()
    );
    let mut here = play.above(&ladder);
    let mut count = 0;
    for goal in places.seeds.into_iter().chain([places.heart]) {
        let end = nearest(&play.floors, goal);
        for to in trail(&swings, here, end) {
            play.click_on(to, flat(to.center - here.center).normalize());
            assert!(
                play.arrives_on(to, PATIENCE),
                "vine {count} of the way, from {:.1} to {:.1}: ends at {:.1}, {:?}",
                here.center,
                to.center,
                play.feet(),
                play.way()
            );
            (here, count) = (to, count + 1);
        }
        assert_eq!(here, end, "no vines lead to {goal:.1}");
    }
    println!("{count} vines, one after the other");
    assert!(count > 40, "only {count} vines");
}

/// The fewest vines from one platform to another: all the platforms on the way, without the first one.
fn trail(swings: &[(usize, Floor, Floor)], from: Floor, to: Floor) -> Vec<Floor> {
    let mut reached = vec![(from, 0)];
    let mut next = 0;
    while let Some((here, _)) = reached.get(next).copied() {
        if here == to {
            break;
        }
        for (_, _, beyond) in swings.iter().filter(|(_, from, _)| *from == here) {
            if reached.iter().all(|(floor, _)| floor != beyond) {
                reached.push((*beyond, next));
            }
        }
        next += 1;
    }
    let mut way = Vec::new();
    while next > 0 && next < reached.len() {
        way.push(reached[next].0);
        next = reached[next].1;
    }
    way.reverse();
    way
}
