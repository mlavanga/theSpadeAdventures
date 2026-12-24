//! What the golden marker stands at. `ts_quests` says what the compass leads to, and here that becomes one thing in the forest and its place,
//! [`GoalAt`]: the same for the compass, for the hints and for the map.
//!
//! The next kind of goal: a value in `ts_quests::Goal` and in [`Goal`], and their lines in [`Goal::next`], [`Goal::name`] and
//! [`Land::place`].

use bevy::prelude::*;
use ts_contracts::{Body, Game, GoalAt, Hero, Person, Places, Realm, Vine, Vines, Way};
use ts_core::{PersonId, Progress, SEEDS};
use ts_i18n::{Key, key, names};
use ts_quests::What;

/// It is remembered: between two seeds at nearly the same distance the nearest one is another one after every few steps, and nobody follows a
/// marker that jumps.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goal {
    /// A game has just begun, or there is no place to go to.
    #[default]
    None,
    Person(PersonId),
    /// The number of a vine that is climbed, and of one to swing on
    Ladder(usize),
    Vine(usize),
    Seed(u8),
    /// The heart of the forest
    Heart,
    /// Numbers in [`Places`]
    Altar(usize),
    Landmark(usize),
}

/// Another one becomes the goal when the hero comes by: when it is nearer than this share of the way to the one that is shown.
const NEARER: f32 = 0.6;
/// A seed also has to be nearer than so many metres: the story leads from one to the next.
const NEAR: f32 = 40.0;

/// The nearest of these goals, each with its distance, unless the one that is shown is still among them and not much farther.
fn nearest(shown: Goal, near: f32, all: impl Iterator<Item = (Goal, f32)> + Clone) -> Option<Goal> {
    let first = all.clone().min_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut same = all.filter(|(goal, _)| *goal == shown);
    let shown = same.next().unwrap_or(first);
    let comes_by = first.1 < near.min(NEARER * shown.1);
    Some(if comes_by { first.0 } else { shown.0 })
}

/// Whether something with this number still has to be done.
fn is_left(done: u32, bit: usize) -> bool {
    done.checked_shr(bit as u32).unwrap_or(0) & 1 == 0
}

/// Everything in the forest that can be a goal.
struct Land<'a> {
    places: &'a Places,
    vines: &'a [Vine],
    /// Where everybody stands who is there, by the number of his name
    people: [Option<Vec3>; PersonId::ALL.len()],
}

/// The hero, as far as it matters for his way.
struct Walker<'a> {
    feet: Vec3,
    /// Horizontal direction in which he looks
    ahead: Vec3,
    /// The vine that he holds
    held: Option<usize>,
    /// Vines that the quest has counted already, or counts in a moment
    done: &'a [usize],
}

/// Where the lower end of a vine is when nobody swings on it.
fn end(vine: &Vine) -> Vec3 {
    vine.anchor - Vec3::Y * vine.length
}

impl Land<'_> {
    fn place(&self, goal: Goal) -> Option<Vec3> {
        let places = self.places;
        match goal {
            Goal::None => None,
            Goal::Person(person) => self.people.get(person as usize).copied().flatten(),
            Goal::Ladder(index) | Goal::Vine(index) => self.vines.get(index).map(end),
            Goal::Seed(seed) => places.seeds.get(usize::from(seed)).copied(),
            Goal::Heart => Some(places.heart),
            Goal::Altar(index) => places.altars.get(index).copied(),
            Goal::Landmark(index) => places.landmarks.get(index).map(|landmark| landmark.center),
        }
    }

    /// Every goal of one kind that still counts, with its distance from here.
    fn ways(
        &self,
        from: Vec3,
        count: usize,
        goal: fn(usize) -> Goal,
        counts: impl Fn(usize) -> bool + Clone,
    ) -> impl Iterator<Item = (Goal, f32)> + Clone {
        (0..count).filter(move |index| counts(*index)).filter_map(move |index| {
            let goal = goal(index);
            Some((goal, self.place(goal)?.distance(from)))
        })
    }

    fn landmark(&self, name: &str) -> Option<usize> {
        self.places.landmarks.iter().position(|landmark| landmark.name == name)
    }
}

impl Goal {
    /// What it is now for somebody at this place. Nothing if there is no such thing in this forest.
    fn next(self, wanted: ts_quests::Goal, game: &Progress, land: &Land, hero: &Walker) -> Self {
        let (places, vines, from) = (land.places, land.vines, hero.feet);
        let next = match wanted {
            ts_quests::Goal::None => None,
            ts_quests::Goal::Person(person) => Some(Self::Person(person)),
            ts_quests::Goal::Heart => Some(Self::Heart),
            ts_quests::Goal::Ladder => {
                let ways = land.ways(from, vines.len(), Self::Ladder, |index| vines[index].is_ladder);
                nearest(self, f32::INFINITY, ways)
            }
            ts_quests::Goal::Vine => {
                let is_new =
                    |index: usize| !vines[index].is_ladder && hero.held != Some(index) && !hero.done.contains(&index);
                let ways = land.ways(from, vines.len(), Self::Vine, is_new);
                // Whoever flies from vine to vine does not turn back for one that hangs a little nearer behind him.
                let ways = ways.filter_map(|(vine, metres)| {
                    let way = (land.place(vine)? - from).with_y(0.0).normalize_or_zero();
                    Some((vine, metres * (2.0 - way.dot(hero.ahead))))
                });
                nearest(self, f32::INFINITY, ways)
            }
            ts_quests::Goal::Seed => {
                let shown = match self {
                    // The guards of the first one are made for whoever is new here (assets/data/encounters.ron). Whoever goes on with his
                    // game sees the same as before.
                    Self::Seed(_) => self,
                    _ if game.seeds_found == 0 => Self::Seed(0),
                    _ => Self::None,
                };
                let is_missing = |seed: usize| !game.has_seed(seed as u8);
                let ways = land.ways(from, SEEDS.into(), |seed| Self::Seed(seed as u8), is_missing);
                nearest(shown, NEAR, ways)
            }
            ts_quests::Goal::Altars(rested) => {
                let ways = land.ways(from, places.altars.len(), Self::Altar, |altar| is_left(rested, altar));
                nearest(self, f32::INFINITY, ways)
            }
            ts_quests::Goal::Place(name) => land.landmark(name).map(Self::Landmark),
            ts_quests::Goal::Places(names, done) => {
                let names = names.iter().enumerate().filter(|(bit, _)| is_left(done, *bit));
                let ways = names.filter_map(|(_, name)| {
                    let goal = Self::Landmark(land.landmark(name)?);
                    Some((goal, land.place(goal)?.distance(from)))
                });
                nearest(self, f32::INFINITY, ways)
            }
        };
        // Nobody is sent to somebody who is not there.
        next.filter(|next| land.place(*next).is_some()).unwrap_or_default()
    }

    pub fn name(self, places: &Places) -> Option<Key> {
        match self {
            Self::None => None,
            Self::Person(person) => Some(names::person(person)),
            Self::Ladder(_) => Some(key!("meta-scala")),
            Self::Vine(_) => Some(key!("meta-liana")),
            Self::Seed(_) => Some(key!("meta-seme")),
            Self::Heart => Some(key!("meta-cuore")),
            Self::Altar(_) => Some(key!("meta-altare")),
            Self::Landmark(index) => places.landmarks.get(index).and_then(|place| Key::find(place.name)),
        }
    }
}

/// The vines that the hero has left, each of them once and the latest one at the end. If a quest has counted three vines of a chain, it was the
/// last three of these.
#[derive(Debug, Default)]
pub struct Flown {
    held: Option<usize>,
    vines: Vec<usize>,
}

/// More than any chain asks for.
const KEPT: usize = 16;

impl Flown {
    fn follow(&mut self, way: Way) {
        let now = if let Way::Vine(vine) = way { Some(vine) } else { None };
        let before = std::mem::replace(&mut self.held, now);
        let Some(left) = before.filter(|_| before != now) else {
            return;
        };
        self.vines.retain(|vine| *vine != left);
        if self.vines.len() == KEPT {
            self.vines.remove(0);
        }
        self.vines.push(left);
    }

    fn last(&self, count: u32) -> &[usize] {
        let all = self.vines.len();
        &self.vines[all - all.min(count as usize)..]
    }
}

/// Another game begins or goes on.
pub fn forget(mut goal: ResMut<Goal>, mut at: ResMut<GoalAt>) {
    *goal = Goal::None;
    *at = GoalAt(None);
}

/// Also during a pause: the player chooses a quest on one page and opens the map on the next one.
pub fn choose(
    game: Option<Res<Game>>,
    realm: Option<Res<Realm>>,
    vines: Res<Vines>,
    heroes: Query<(&Body, &Way), With<Hero>>,
    people: Query<(&Person, &Transform)>,
    mut flown: Local<Flown>,
    mut goal: ResMut<Goal>,
    mut at: ResMut<GoalAt>,
) {
    let (Some(game), Some(realm), Some((body, way))) = (game, realm, heroes.iter().next()) else {
        return;
    };
    let game = &game.0;
    flown.follow(*way);
    let mut land = Land {
        places: &realm.places,
        vines: &vines.0,
        people: [None; PersonId::ALL.len()],
    };
    for (person, place) in &people {
        land.people[person.id as usize] = Some(place.translation);
    }
    let counted = match ts_quests::followed(game) {
        Some(open) if matches!(open.what(), What::Chain(_)) => open.count,
        _ => 0,
    };
    // The one that he has just left is still the nearest, and the quest counts it a little later.
    let is_flying = *way == Way::Free && body.mover.ground.is_none();
    let hero = Walker {
        feet: body.mover.feet,
        ahead: body.forward(),
        held: flown.held,
        done: flown.last(counted.max(is_flying.into())),
    };
    let next = goal.next(ts_quests::goal(game), game, &land, &hero);
    goal.set_if_neq(next);
    at.set_if_neq(GoalAt(land.place(next)));
}

#[cfg(test)]
mod tests {
    use ts_contracts::Landmark;
    use ts_core::{Difficulty, HeroId};
    use ts_quests::Goal as Wanted;

    use super::*;

    fn land<'a>(places: &'a Places, vines: &'a [Vine]) -> Land<'a> {
        Land {
            places,
            vines,
            people: [None; PersonId::ALL.len()],
        }
    }

    fn at(feet: Vec3) -> Walker<'static> {
        Walker {
            feet,
            ahead: Vec3::NEG_Z,
            held: None,
            done: &[],
        }
    }

    fn game() -> Progress {
        Progress::new(HeroId::Toro, Difficulty::Facile, 1)
    }

    #[test]
    fn it_is_a_seed_until_it_is_taken_and_at_last_the_heart() {
        // As in the first forest: two seeds are 102 and 106 metres away from the start.
        let places = Places {
            seeds: [
                Vec3::new(-71.5, 1.1, 17.3),
                Vec3::new(70.2, 10.7, 10.8),
                Vec3::new(-2.3, -0.8, -83.3),
            ],
            ..default()
        };
        let start = Vec3::new(0.0, -1.2, 90.0);
        let mut game = game();
        let next = |goal: Goal, game: &Progress, places: &Places, from: Vec3| {
            goal.next(ts_quests::goal(game), game, &land(places, &[]), &at(from))
        };
        let first = Goal::Seed(0);
        assert_eq!(next(Goal::None, &game, &places, start), first);
        // Somebody has sent him elsewhere meanwhile.
        assert_eq!(next(Goal::Altar(3), &game, &places, start), first);
        // 60 metres from the second one and 82 from the first one, then 39 and 103: on the way, but not there yet, and then there.
        assert_eq!(next(first, &game, &places, Vec3::new(10.2, 10.7, 10.8)), first);
        assert_eq!(next(first, &game, &places, Vec3::new(31.2, 10.7, 10.8)), Goal::Seed(1));
        // Somebody who has gone on with his game right between two of them, 35 and 40 metres away: nearer, but not by much.
        let close = Places {
            seeds: [Vec3::X * -40.0, Vec3::X * 35.0, Vec3::Z * 300.0],
            ..default()
        };
        assert_eq!(next(first, &game, &close, Vec3::ZERO), first);
        // It has been taken, and the way leads to the nearest one from here.
        game.seeds_found = 0b001;
        assert_eq!(next(first, &game, &places, places.seeds[0]), Goal::Seed(2));
        assert_eq!(next(first, &game, &places, start), Goal::Seed(1));
        assert_eq!(next(Goal::None, &game, &places, start), Goal::Seed(1));
        // The second one was the first that he took. The way leads to the third one, and does so when he goes on another day.
        game.seeds_found = 0b010;
        assert_eq!(next(Goal::Seed(1), &game, &places, places.seeds[1]), Goal::Seed(2));
        assert_eq!(next(Goal::None, &game, &places, places.seeds[1]), Goal::Seed(2));
        game.seeds_found = 0b111;
        assert_eq!(next(Goal::Seed(1), &game, &places, start), Goal::Heart);
        game.is_won = true;
        assert_eq!(next(Goal::Heart, &game, &places, start), Goal::None);
    }

    #[test]
    fn it_is_the_nearest_thing_that_still_counts_and_stays_with_it() {
        let landmark = |name: &'static str, x: f32| Landmark {
            name,
            center: Vec3::X * x,
            radius: 20.0,
        };
        let places = Places {
            altars: [10.0, -30.0, 100.0].map(|x| Vec3::X * x).into(),
            landmarks: vec![
                landmark("luogo-tana", 50.0),
                landmark("luogo-radura", 20.0),
                landmark("luogo-piazzale", -40.0),
                landmark("luogo-trono", 90.0),
            ],
            ..default()
        };
        let (game, land) = (game(), land(&places, &[]));
        let next = |goal: Goal, wanted: Wanted, x: f32| goal.next(wanted, &game, &land, &at(Vec3::X * x));
        assert_eq!(next(Goal::None, Wanted::Altars(0), 0.0), Goal::Altar(0));
        assert_eq!(next(Goal::None, Wanted::Altars(0b001), 0.0), Goal::Altar(1));
        // In the middle between two altars it does not jump, and near another one it does.
        assert_eq!(next(Goal::Altar(1), Wanted::Altars(0b001), 36.0), Goal::Altar(1));
        assert_eq!(next(Goal::Altar(1), Wanted::Altars(0b001), 70.0), Goal::Altar(2));
        assert_eq!(next(Goal::Altar(1), Wanted::Altars(0b011), 0.0), Goal::Altar(2));
        assert_eq!(next(Goal::None, Wanted::Altars(0b111), 0.0), Goal::None);
        assert_eq!(next(Goal::None, Wanted::Altars(u32::MAX), 0.0), Goal::None);

        assert_eq!(next(Goal::None, Wanted::Place("luogo-tana"), 0.0), Goal::Landmark(0));
        assert_eq!(next(Goal::None, Wanted::Place("luogo-funghi"), 0.0), Goal::None);
        // The arenas of the lords, in the order of their bits: the first one has been beaten.
        let arenas = &["luogo-radura", "luogo-piazzale", "luogo-trono"];
        assert_eq!(next(Goal::None, Wanted::Places(arenas, 0b000), 0.0), Goal::Landmark(1));
        assert_eq!(next(Goal::None, Wanted::Places(arenas, 0b001), 0.0), Goal::Landmark(2));
        assert_eq!(next(Goal::None, Wanted::Places(arenas, 0b011), 0.0), Goal::Landmark(3));
        assert_eq!(next(Goal::None, Wanted::Places(arenas, 0b111), 0.0), Goal::None);
        for goal in [Goal::Landmark(3), Goal::Altar(2)] {
            assert!(land.place(goal).is_some() && goal.name(&places).is_some());
        }
        // Mirta is not here.
        assert_eq!(next(Goal::None, Wanted::Person(PersonId::Mirta), 0.0), Goal::None);
    }

    #[test]
    fn a_chain_leads_ahead_to_a_vine_that_was_not_used_yet() {
        // Three vines of a way, a ladder, and a vine of another way close behind the first one.
        let vine = |x: f32, z: f32| Vine::new(Vec3::new(x, 23.0, z), 12.0);
        let vines = [
            vine(0.0, -9.0),
            vine(0.0, -30.0),
            vine(0.0, -51.0),
            Vine::ladder(Vec3::new(0.0, 12.0, 1.0), 11.0),
            vine(9.0, 1.0),
        ];
        let (places, game) = (Places::default(), game());
        let land = land(&places, &vines);
        let next = |goal: Goal, feet: Vec3, held: Option<usize>, done: &[usize]| {
            let hero = Walker { held, done, ..at(feet) };
            goal.next(Wanted::Vine, &game, &land, &hero)
        };
        let platform = Vec3::Y * 10.0;
        assert_eq!(next(Goal::None, platform, None, &[]), Goal::Vine(0));
        // While he hangs on it, he sees where he has to fly next. The other one would be nearer.
        let hands = Vec3::new(0.0, 9.0, -9.0);
        assert_eq!(next(Goal::Vine(0), hands, Some(0), &[]), Goal::Vine(1));
        assert_eq!(next(Goal::Vine(1), hands, None, &[0]), Goal::Vine(1));
        assert_eq!(
            next(Goal::Vine(1), Vec3::new(0.0, 9.0, -30.0), Some(1), &[0]),
            Goal::Vine(2)
        );
        assert_eq!(next(Goal::None, platform, None, &[0, 1, 2]), Goal::Vine(4));
        assert_eq!(
            Goal::None.next(Wanted::Ladder, &game, &land, &at(Vec3::Z * 9.0)),
            Goal::Ladder(3)
        );
        assert_eq!(
            land.place(Goal::Ladder(3)),
            Some(Vec3::new(0.0, 1.0, 1.0)),
            "at its foot"
        );
    }

    #[test]
    fn the_last_vines_are_those_that_a_chain_has_counted() {
        let mut flown = Flown::default();
        let mut fly = |vine: usize| {
            flown.follow(Way::Vine(vine));
            flown.follow(Way::Vine(vine));
            assert_eq!(flown.held, Some(vine));
            flown.follow(Way::Free);
            flown.vines.clone()
        };
        fly(7);
        fly(8);
        // On the ground, and then the first one once more.
        assert_eq!(fly(7), [8, 7]);
        assert_eq!(fly(9), [8, 7, 9]);
        for vine in 20..60 {
            fly(vine);
        }
        assert_eq!(flown.vines.len(), KEPT);
        assert_eq!((flown.last(2), flown.last(0)), (&[58, 59][..], &[][..]));
        assert_eq!(flown.last(100).len(), KEPT);
    }
}
