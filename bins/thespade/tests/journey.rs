//! Journeys through the real forest with the rules alone, without pictures: one word where to, and the hero gets there by himself.

use std::collections::VecDeque;
use std::thread;
use std::time::Instant;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_contracts::{
    AppState, Banner, Body, ContractsPlugin, Game, Harm, Hero, Hunted, Intent, Journey, MainAction, Places, Realm,
    SimSet, Strike, Travel, Way, Wound,
};
use ts_core::{Difficulty, HeroId, Progress, Rng};

const SECOND: u32 = 60;
/// Long enough for the longest way through the forest, also on foot.
const PATIENCE: u32 = 6 * 60 * SECOND;
/// The arenas of the lords, and how far a journey keeps away from their edge as long as they live.
const ARENAS: [&str; 3] = ["luogo-radura", "luogo-piazzale", "luogo-trono"];
const APART: f32 = 5.0;

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

/// What an enemy near by would tell in every step, as `ts_enemies` does.
#[derive(Resource, Default)]
struct Scare(Option<f32>);

fn scare(mut hunted: ResMut<Hunted>, scare: Res<Scare>) {
    hunted.0 = scare.0;
}

/// How a journey begins: with a word from the map, the compass or the key, or with a click in the picture. What ends it is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Word,
    Click,
}

struct Play {
    app: App,
    places: Places,
    /// Where he had ground under his feet last, now and in each of the 60 steps before.
    firm: VecDeque<Vec3>,
}

/// What a journey was like.
#[derive(Debug, Default)]
struct Told {
    seconds: f32,
    /// Metres over the ground, and those with ground under the feet.
    metres: f32,
    on_foot: f32,
    /// Vines and ladders in their order, each with the second in which he got hold of it and the metres that he had gone by then.
    vines: Vec<(usize, f32, f32)>,
    /// Seconds in the air for every vine that he swung on, from the leap to the landing.
    swings: Vec<f32>,
    /// Damage by falls.
    fallen: f32,
    banners: Vec<&'static str>,
    /// How near he came to the edge of every arena.
    arenas: Vec<(&'static str, f32)>,
    /// How often he looked for a way, and the steps until the first one was found.
    looks: usize,
    first: u32,
}

impl Told {
    /// Metres per second from the first vine to the last one, with all that lies in between: running over the platforms and waiting.
    fn chain(&self) -> f32 {
        match (self.vines.first(), self.vines.last()) {
            (Some(first), Some(last)) if last.1 > first.1 => (last.2 - first.2) / (last.1 - first.1),
            _ => 0.0,
        }
    }
}

impl Play {
    fn new(difficulty: Difficulty) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        let places = realm.places.clone();
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, ts_player::PlayerPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(Progress::new(HeroId::Ambra, difficulty, 1)))
            .init_resource::<Scare>()
            .add_systems(FixedUpdate, scare.in_set(SimSet::Intent));
        app.finish();
        app.cleanup();
        // So long the player is in the menus.
        (0..10 * SECOND).for_each(|_| app.update());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let firm = VecDeque::new();
        let mut play = Self { app, places, firm };
        play.wait(SECOND + 1);
        play
    }

    fn step(&mut self, intent: Intent) {
        self.app.insert_resource(intent);
        self.app.update();
        self.app.insert_resource(Intent::default());
        self.look_at_game();
    }

    /// Whoever closes the window now goes on where he was at most a second ago.
    fn look_at_game(&mut self) {
        let last = self.firm.back().copied();
        let feet = self.feet();
        let firm = last.filter(|_| !self.is_on_ground()).unwrap_or(feet);
        if self.firm.len() > SECOND as usize {
            self.firm.pop_front();
        }
        self.firm.push_back(firm);
        let kept = self.app.world().resource::<Game>().0.place.map(Vec3::from_array);
        let is_fresh = kept.is_some_and(|kept| self.firm.iter().any(|place| place.distance(kept) < 0.06));
        assert!(
            is_fresh || self.firm.len() <= SECOND as usize,
            "the game thinks that he is at {kept:?}, but he is at {feet}"
        );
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

    fn journey(&self) -> &Journey {
        self.app.world().resource()
    }

    fn is_away(&self) -> bool {
        self.journey().to.is_some()
    }

    fn action(&self) -> MainAction {
        *self.app.world().resource()
    }

    fn messages<M: Message>(&mut self) -> Vec<M> {
        self.app.world_mut().resource_mut::<Messages<M>>().drain().collect()
    }

    fn banners(&mut self) -> Vec<&'static str> {
        self.messages::<Banner>().iter().map(|banner| banner.text).collect()
    }

    fn set_out(&mut self, to: Vec3) {
        self.app.world_mut().write_message(Travel(to));
        self.wait(1);
    }

    fn begin(&mut self, by: By, to: Vec3) {
        match by {
            By::Word => self.set_out(to),
            // From right above, where no trunk hides it
            By::Click => self.step(Intent {
                pointer: Some(Ray3d::new(to + Vec3::Y * 2.5, Dir3::NEG_Y)),
                click: true,
                is_held: true,
                ..default()
            }),
        }
        assert!(self.is_away(), "{by:?} to {to}");
    }

    /// Somebody hits him from where nobody knows of him.
    fn hit(&mut self) {
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<Entity, With<Hero>>();
        let to = heroes.single(world).expect("there is one hero");
        let strike = Strike {
            to,
            by: Some(Entity::PLACEHOLDER),
            damage: 5.0,
            harm: Harm::Arrow,
            at: Vec3::ZERO,
            push: Vec3::ZERO,
            stun: 0.0,
        };
        world.write_message(Wound {
            strike,
            lost: 5.0,
            is_critical: false,
        });
        self.wait(1);
    }

    /// Lets so many steps pass. Returns in how many of them he was on a journey, and what was told.
    fn watch(&mut self, steps: u32) -> (u32, Vec<&'static str>) {
        let (mut away, mut told) = (0, Vec::new());
        for _ in 0..steps {
            self.wait(1);
            away += u32::from(self.is_away());
            told.extend(self.banners());
        }
        (away, told)
    }

    /// Edge and middle of every arena, the room around it included.
    fn arenas(&self) -> Vec<(&'static str, Vec3, f32)> {
        let arena = |name: &str| {
            let mark = self.places.landmarks.iter().find(|mark| mark.name == name);
            let mark = mark.unwrap_or_else(|| panic!("there is no {name}"));
            (mark.name, mark.center, mark.radius + APART)
        };
        ARENAS.iter().map(|name| arena(name)).collect()
    }

    /// Lets him go until the journey is over.
    fn travels(&mut self, to: Vec3) -> Told {
        self.banners();
        self.messages::<Strike>();
        self.set_out(to);
        assert!(self.is_away() || flat(self.feet() - to).length() < 1.0, "sets out");
        let arenas = self.arenas();
        let mut told = Told {
            arenas: arenas.iter().map(|(name, ..)| (*name, f32::MAX)).collect(),
            ..default()
        };
        let (mut last, mut was_looking) = (None, false);
        let (mut in_the_air, mut swings) = (0, false);
        for step in 0..PATIENCE {
            if !self.is_away() {
                return told;
            }
            let is_looking = self.journey().is_looking;
            told.looks += usize::from(is_looking && !was_looking);
            told.first += u32::from(is_looking && told.looks == 1);
            was_looking = is_looking;
            let before = self.feet();
            self.wait(1);
            let (feet, is_firm, way) = (self.feet(), self.is_on_ground(), self.hero::<Way>());
            let gone = flat(feet - before).length();
            told.seconds = step as f32 / 60.0;
            told.metres += gone;
            told.on_foot += if is_firm { gone } else { 0.0 };
            if let Way::Vine(vine) | Way::Climb(vine, _) = way
                && last != Some(vine)
            {
                told.vines.push((vine, told.seconds, told.metres));
                last = Some(vine);
            }
            swings |= matches!(way, Way::Vine(_));
            in_the_air += 1;
            if is_firm {
                if swings {
                    told.swings.push(in_the_air as f32 / 60.0);
                }
                (in_the_air, swings) = (0, false);
            }
            let falls = self.messages::<Strike>();
            let falls = falls.iter().filter(|strike| strike.harm == Harm::Fall);
            told.fallen += falls.map(|strike| strike.damage).sum::<f32>();
            told.banners.extend(self.banners());
            for ((_, middle, radius), (_, least)) in arenas.iter().zip(&mut told.arenas) {
                *least = least.min(flat(feet - *middle).length() - radius);
            }
        }
        panic!("never arrives, at {}", self.feet());
    }
}

#[test]
fn one_word_leads_from_the_start_to_every_seed() {
    let journeys = [Difficulty::Facile, Difficulty::Medio, Difficulty::Difficile]
        .into_iter()
        .flat_map(|difficulty| (0..3).map(move |seed| (difficulty, seed)));
    let faults: Vec<String> = thread::scope(|scope| {
        let journeys: Vec<_> = journeys
            .map(|(difficulty, seed)| {
                scope.spawn(move || {
                    let mut play = Play::new(difficulty);
                    let to = play.places.seeds[seed];
                    let straight = flat(to - play.feet()).length();
                    let told = play.travels(to);
                    let gap = play.feet().distance(to);
                    play.wait(30);
                    let mut faults = Vec::new();
                    if gap > 2.5 || play.action() != MainAction::TakeSeed(seed as u8) {
                        faults.push(format!("ends {gap:.1} m before it, where Enter means {:?}", play.action()));
                    }
                    if told.fallen > 0.0 {
                        faults.push(format!("falls and loses {:.0}", told.fallen));
                    }
                    if !told.banners.is_empty() {
                        faults.push(format!("reads {:?}", told.banners));
                    }
                    let arenas = told.arenas.iter().filter(|(_, gap)| *gap < -1.0);
                    faults.extend(arenas.map(|(name, gap)| format!("comes {:.1} m too close to {name}", -gap)));
                    println!(
                        "{difficulty:?}, seed {seed}: {straight:.0} m as the crow flies, {:.0} m gone in {:.0} s, {:.0} m of them on foot; \
                         {} vines, from the first to the last {:.1} m/s; the way was known after {} steps",
                        told.metres,
                        told.seconds,
                        told.on_foot,
                        told.vines.len(),
                        told.chain(),
                        told.first
                    );
                    if told.vines.len() < 8 || told.chain() < 4.4 {
                        faults.push("the vines are too slow for him, or he does not take them".to_owned());
                    }
                    faults.into_iter().map(move |fault| format!("{difficulty:?}, seed {seed}: {fault}"))
                })
            })
            .collect();
        let journeys = journeys.into_iter();
        journeys
            .flat_map(|journey| journey.join().expect("a journey that ends"))
            .collect()
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// On the ground, on a ladder, on a platform and on a vine: control comes back in the step in which somebody is near who knows of him, or hits
/// him from afar.
#[test]
fn an_enemy_ends_the_journey_in_the_same_step() {
    let ends: [(By, fn(&mut Play)); 3] = [
        (By::Word, |play| {
            play.app.insert_resource(Scare(Some(19.0)));
            play.wait(1);
        }),
        (By::Word, Play::hit),
        (By::Click, Play::hit),
    ];
    thread::scope(|scope| {
        for (number, (by, end)) in ends.into_iter().enumerate() {
            scope.spawn(move || is_ended_everywhere(&format!("{by:?}, {number}"), by, end));
        }
    });
}

fn is_ended_everywhere(title: &str, by: By, end: fn(&mut Play)) {
    let mut play = Play::new(Difficulty::Medio);
    let to = play.places.seeds[2];
    let moments: [fn(&mut Play) -> bool; 4] = [
        |play| play.is_on_ground() && play.feet().y < 5.0,
        |play| matches!(play.hero::<Way>(), Way::Climb(..)),
        |play| play.is_on_ground() && play.feet().y > 5.0,
        |play| matches!(play.hero::<Way>(), Way::Vine(_)),
    ];
    for (number, is_there) in moments.into_iter().enumerate() {
        let title = format!("{title}, moment {number}");
        play.begin(by, to);
        let patience = (0..60 * SECOND).find(|_| {
            play.wait(1);
            is_there(&mut play)
        });
        assert!(patience.is_some() && play.is_away(), "{title}");
        play.wait(10);
        play.banners();
        end(&mut play);
        assert!(!play.is_away(), "{title}");
        assert_eq!(play.banners(), ["viaggio-interrotto"], "{title}");
        let is_up = play.feet().y > 5.0;
        for _ in 0..8 * SECOND {
            assert_eq!(play.watch(1), (0, vec![]), "{title}");
            assert!(
                play.messages::<Strike>().is_empty(),
                "{title}: falls at {}",
                play.feet()
            );
        }
        assert!(play.is_on_ground(), "{title}: left hanging at {}", play.feet());
        assert!(!is_up || play.feet().y > 5.0, "{title}: fell to {}", play.feet());
        let feet = play.feet();
        play.wait(SECOND);
        assert!(play.feet().distance(feet) < 0.05, "{title}: goes on from {feet}");
        play.app.insert_resource(Scare(None));
    }
}

#[test]
fn every_own_key_and_every_click_takes_over_at_once() {
    thread::scope(|scope| {
        for by in [By::Word, By::Click] {
            scope.spawn(move || is_taken_over_by_everything(by));
        }
    });
}

fn is_taken_over_by_everything(by: By) {
    let mut play = Play::new(Difficulty::Medio);
    let to = play.places.seeds[1];
    let ray = |play: &mut Play| {
        let eye = play.feet() + Vec3::new(3.0, 5.0, 3.0);
        Some(Ray3d::new(eye, Dir3::NEG_Y))
    };
    let wishes: [(&str, fn(&mut Intent)); 7] = [
        ("a key", |intent| intent.go = Vec3::X),
        ("a click", |intent| (intent.click, intent.is_held) = (true, true)),
        ("Enter", |intent| intent.main = true),
        ("a roll", |intent| intent.dodge = true),
        ("a power", |intent| intent.powers[0] = true),
        ("the other power", |intent| intent.powers[1] = true),
        ("the key for it", |intent| intent.travel = true),
    ];
    for (name, wish) in wishes {
        play.begin(by, to);
        play.wait(4 * SECOND);
        assert!(play.is_away(), "{by:?}, before {name}");
        let mut intent = Intent {
            pointer: ray(&mut play),
            ..default()
        };
        wish(&mut intent);
        play.step(intent);
        assert!(!play.is_away(), "{by:?}, {name}");
        // Whatever has begun is over by then, and he goes nowhere any longer. On a vine he swings to where the click was.
        assert_eq!(play.watch(8 * SECOND), (0, vec![]), "{by:?}, {name}: sets out again");
        let (feet, way) = (play.feet(), play.hero::<Way>());
        play.wait(2 * SECOND);
        let is_same = match way {
            Way::Free => play.feet().distance(feet) < 0.05,
            way => play.hero::<Way>() == way,
        };
        assert!(
            !play.is_away() && is_same,
            "{by:?}, {name}: goes on from {feet}, {way:?}"
        );
    }
}

/// The straight way leads right through every arena. He goes around it, and whoever is sent there stops at its edge.
#[test]
fn a_journey_leads_around_the_living_lords() {
    let mut play = Play::new(Difficulty::Medio);
    let half = 0.5 * play.app.world().resource::<Realm>().solids.terrain().scale().x;
    for (name, middle, radius) in play.arenas() {
        // Across it: from the side of the heart to wherever there still is forest behind.
        let ahead = flat(middle - play.places.heart).normalize();
        let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
        let [here, there] = [1.0, -1.0].map(|side| {
            let place = middle + aside * side * (radius + 22.0);
            assert!(
                place.abs().max_element() < half - 20.0,
                "{name}: {place} is outside of the forest"
            );
            place.with_y(play.app.world().resource::<Realm>().solids.ground(place.x, place.z))
        });
        for to in [here, there, middle] {
            let told = play.travels(to);
            let (_, least) = told
                .arenas
                .iter()
                .find(|arena| arena.0 == name)
                .copied()
                .expect("it is one of them");
            assert!(least > -1.0, "{name}: {least:.1} m from its edge on the way to {to:.0}");
            let gap = flat(play.feet() - to).length();
            let is_right = if to == middle { gap < radius + 3.0 } else { gap < 6.0 };
            assert!(is_right, "{name}: ends {gap:.1} m before {to:.0}");
            println!(
                "{name}: {:.0} m to {to:.0}, never nearer than {least:.1} m to the edge",
                told.metres
            );
        }
    }
}

/// From one place to the next, all over the forest: `COUNT` journeys for each of six heroes, by the dice of `SEED`.
#[test]
#[ignore = "a minute and more: for whoever changes the ways, the vines or the far map"]
fn every_place_leads_to_every_other_one() {
    let number = |name: &str, usual: usize| std::env::var(name).map_or(usual, |value| value.parse().expect("a number"));
    let (count, seed) = (number("COUNT", 12), number("SEED", 1) as u64);
    let faults: Vec<String> = thread::scope(|scope| {
        let heroes: Vec<_> = (0..6)
            .map(|part| scope.spawn(move || wander(part, count, seed)))
            .collect();
        heroes
            .into_iter()
            .flat_map(|hero| hero.join().expect("a thread that ends"))
            .collect()
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Everything that went wrong on `count` journeys to places by the dice.
fn wander(part: usize, count: usize, seed: u64) -> Vec<String> {
    let mut rng = Rng::new(seed, &format!("journeys {part}"));
    let mut play = Play::new(Difficulty::ALL[part % 3]);
    let floors = play.app.world().resource::<Realm>().solids.floors().to_vec();
    let mut faults = Vec::new();
    for number in 0..count {
        let marks = &play.places.landmarks;
        // A great tree may stand in the middle of a place with a name.
        let (name, to, most) = match rng.below(4) {
            0 => {
                let mark = &marks[rng.below(marks.len())];
                (mark.name.to_owned(), mark.center, 9.0)
            }
            1 => {
                let altars = &play.places.altars;
                ("an altar".to_owned(), altars[rng.below(altars.len())], 4.0)
            }
            2 => {
                let index = rng.below(floors.len());
                let floor = floors[index];
                let place = floor.center + rng.heading() * (floor.radius - 0.8);
                (format!("platform {index}"), place, 2.0)
            }
            _ => {
                let place = rng.heading() * rng.range(20.0, 300.0);
                let ground = play.app.world().resource::<Realm>().solids.ground(place.x, place.z);
                ("the ground".to_owned(), place.with_y(ground), 4.0)
            }
        };
        let from = play.feet();
        let told = play.travels(to);
        let feet = play.feet();
        let arenas = play.arenas();
        let arena = arenas
            .iter()
            .find(|(_, middle, radius)| flat(to - *middle).length() < *radius);
        let (gap, most) = match arena {
            Some((_, middle, radius)) => (flat(feet - *middle).length() - radius, 3.0),
            None => (flat(feet - to).length(), most),
        };
        let title = format!(
            "hero {part}, {number}: from {from:.0} to {name} {to:.0}: {:.0} m, {:.0} on foot, {} vines, {:.0} s, {} looks, the first one {} \
             steps, at most {:.1} s in the air",
            told.metres,
            told.on_foot,
            told.vines.len(),
            told.seconds,
            told.looks,
            told.first,
            told.swings.iter().copied().fold(0.0, f32::max)
        );
        println!("{title}");
        if gap > most || told.fallen > 0.0 || !told.banners.is_empty() {
            faults.push(format!(
                "{title}: ends {gap:.1} m before it at {feet:.1}, loses {:.0} by falling, reads {:?}",
                told.fallen, told.banners
            ));
        }
    }
    faults
}

/// Microseconds for one step of the whole app, which is hardly more than the hero here. Only to compare: others work on this machine, too.
#[test]
#[ignore = "timing: for whoever changes what the hero does in every step"]
fn what_a_step_costs() {
    let mut play = Play::new(Difficulty::Medio);
    let to = play.places.seeds[2];
    let time = |play: &mut Play, steps: usize, mut intent: Box<dyn FnMut(usize) -> Intent>| {
        let mut times: Vec<f32> = (0..steps)
            .map(|step| {
                play.app.insert_resource(intent(step));
                let begin = Instant::now();
                play.app.update();
                begin.elapsed().as_secs_f32() * 1e6
            })
            .collect();
        times.sort_by(f32::total_cmp);
        format!(
            "half below {:.0}, 95 % below {:.0}, at most {:.0}",
            times[steps / 2],
            times[steps * 95 / 100],
            times[steps - 1]
        )
    };
    println!("stands: {}", time(&mut play, 1200, Box::new(|_| Intent::default())));
    let keys = |step: usize| Intent {
        go: Vec3::new((step as f32 * 0.01).sin(), 0.0, (step as f32 * 0.01).cos()),
        ..default()
    };
    println!("runs by the keys: {}", time(&mut play, 1200, Box::new(keys)));
    play.app.world_mut().write_message(Travel(to));
    println!(
        "a question waits: {}",
        time(&mut play, 40, Box::new(|_| Intent::default()))
    );
    println!("travels: {}", time(&mut play, 3000, Box::new(|_| Intent::default())));
}
