//! When enemies come, who comes and where they hide: `assets/data/encounters.ron`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use glam::{Vec3, vec3};
use serde::Deserialize;
use ts_collision::{Nearby, Solids};
use ts_core::{Difficulty, EnemyKind, Family, Rng};
use ts_rules::Trial;

use crate::field::Field;
use crate::flat;
use crate::species::species;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encounters {
    /// No ambush comes before so many seconds and closer to an altar than so many metres.
    pub first_quiet: f32,
    pub altar_quiet: f32,
    /// How far the peace of an altar reaches: see [`is_at_altar`].
    pub altar_peace: f32,
    /// Shortest and longest time to an ambush, as factors of the mean time of the difficulty.
    pub spread: (f32, f32),
    /// Most enemies at the same time.
    pub most: usize,
    /// Distance from the hero at which an ambush hides.
    pub hidden: (f32, f32),
    /// When he is higher above the ground than this, at least one of an ambush flies.
    pub high: f32,
    /// An ambush gives up at this distance after so many seconds.
    pub lost: (f32, f32),
    /// The landmark in which each family lives, and how far around it is still home.
    pub homes: BTreeMap<Family, String>,
    pub home_reach: f32,
    pub ambushes: Vec<Attacker>,
    /// Guards appear when the hero is closer than this to their seed, and are taken away beyond `leave`.
    pub arrive: f32,
    pub leave: f32,
    /// Farther away than this, guards may also appear in sight of the player.
    pub unnoticed: f32,
    pub guards: Vec<Guard>,
}

/// How often a kind takes part in an ambush.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attacker {
    pub kind: EnemyKind,
    pub weight: f32,
    /// Its weight where its family lives.
    pub at_home: f32,
    /// Most of this kind in one ambush.
    pub most: usize,
    /// It does not come before the hero has this level.
    #[serde(default = "first_level")]
    pub from_level: u32,
    /// Whether it also comes without anybody else.
    #[serde(default = "yes")]
    pub alone: bool,
}

fn first_level() -> u32 {
    1
}

fn yes() -> bool {
    true
}

/// Who guards an ancient seed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub seed: usize,
    pub kind: EnemyKind,
    /// Distance from the seed.
    pub ring: (f32, f32),
    /// Fewest and most on each difficulty.
    facile: (u32, u32),
    medio: (u32, u32),
    difficile: (u32, u32),
}

static ENCOUNTERS: LazyLock<Encounters> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/encounters.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/encounters.ron: {error}"))
});

pub fn encounters() -> &'static Encounters {
    &ENCOUNTERS
}

impl Guard {
    /// How many there are, at least and at most.
    pub fn count(&self, difficulty: Difficulty) -> (u32, u32) {
        match difficulty {
            Difficulty::Facile => self.facile,
            Difficulty::Medio => self.medio,
            Difficulty::Difficile => self.difficile,
        }
    }

    pub fn draw(&self, difficulty: Difficulty, rng: &mut Rng) -> u32 {
        let (fewest, most) = self.count(difficulty);
        fewest + rng.below((most - fewest + 1) as usize) as u32
    }
}

/// Whether somebody at this place is at an altar. There the hero has peace until he leaves it or strikes: whoever does not know of
/// him yet does not notice him ([`Scene::is_at_altar`](crate::Scene)), and no guard is posted.
pub fn is_at_altar(place: Vec3, altars: &[Vec3]) -> bool {
    let reach = encounters().altar_peace;
    altars.iter().any(|altar| altar.distance_squared(place) < reach * reach)
}

/// What the director knows in this step.
pub struct Moment<'a> {
    pub trial: &'a Trial,
    pub hero: Vec3,
    /// Level of the hero.
    pub level: u32,
    pub altars: &'a [Vec3],
    /// Middle and radius of the home of each family, in the order of [`Family::ALL`].
    pub homes: [Option<(Vec3, f32)>; 3],
    /// The kinds that can be shown. All others stay at home.
    pub ready: &'a [EnemyKind],
    /// The family that a quest asks for.
    pub wanted: Option<Family>,
    /// Enemies that are there, guards included.
    pub enemies: usize,
    /// Somebody fights with the hero or hunts him. The time to the next ambush counts from the end of the fight.
    pub is_fighting: bool,
}

/// Decides when the hero is ambushed. A pure function of its seed and of the moments it has seen.
#[derive(Clone, Debug)]
pub struct Director {
    rng: Rng,
    seconds: f32,
    /// Until the next ambush. Drawn anew after every fight.
    left: Option<f32>,
}

impl Director {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed, "encounters"),
            seconds: 0.0,
            left: None,
        }
    }

    /// Goes on by some seconds. Returns who attacks now.
    pub fn step(&mut self, seconds: f32, moment: &Moment) -> Option<Vec<EnemyKind>> {
        let data = encounters();
        self.seconds += seconds;
        if moment.is_fighting {
            self.left = None;
            return None;
        }
        let trial = moment.trial;
        let left = match &mut self.left {
            Some(left) => left,
            none => none.insert(trial.calm * self.rng.range(data.spread.0, data.spread.1)),
        };
        *left -= seconds;
        if self.is_quiet(moment) {
            let left = self.left.get_or_insert(0.0);
            // Not in the moment in which the hero leaves the altar.
            *left = left.max(4.0);
            return None;
        }
        let room = data.most.saturating_sub(moment.enemies);
        if self.left > Some(0.0) || room == 0 {
            return None;
        }
        self.left = None;
        let (fewest, most) = trial.group;
        let count = (fewest as usize + self.rng.below((most - fewest + 1) as usize)).min(room);
        let mut group: Vec<EnemyKind> = Vec::with_capacity(count);
        for _ in 0..count {
            group.extend(self.draw(moment, &group));
        }
        Some(group)
    }

    /// No ambush comes here and now: neither in the first seconds nor near an altar.
    pub fn is_quiet(&self, moment: &Moment) -> bool {
        let data = encounters();
        let is_safe = |altar: &Vec3| flat(moment.hero - altar).length() < data.altar_quiet;
        self.seconds < data.first_quiet || moment.altars.iter().any(is_safe)
    }

    /// One more for the group.
    fn draw(&mut self, moment: &Moment, group: &[EnemyKind]) -> Option<EnemyKind> {
        let data = encounters();
        let mut sum = 0.0;
        let mut chosen = None;
        for attacker in &data.ambushes {
            let is_here = moment.ready.contains(&attacker.kind) && moment.level >= attacker.from_level;
            let is_full = group.iter().filter(|kind| **kind == attacker.kind).count() >= attacker.most;
            if !is_here || is_full || (group.is_empty() && !attacker.alone) {
                continue;
            }
            let home = moment.homes[attacker.kind.family() as usize];
            let is_home =
                home.is_some_and(|(middle, radius)| flat(moment.hero - middle).length() < radius + data.home_reach);
            let weight = if is_home { attacker.at_home } else { attacker.weight };
            sum += weight;
            if self.rng.unit() * sum < weight {
                chosen = Some(attacker.kind);
            }
        }
        chosen
    }

    /// Makes sure that an ambush gets to a hero who is `height` metres above the ground: at least one of it flies then. Ask right
    /// before it comes out of hiding, because until then he goes on climbing.
    pub fn reach(&mut self, group: &mut [EnemyKind], height: f32) {
        let data = encounters();
        let flies = |kind: &EnemyKind| species(*kind).flies();
        if height <= data.high || group.iter().any(flies) {
            return;
        }
        let mut sum = 0.0;
        for attacker in data.ambushes.iter().filter(|attacker| flies(&attacker.kind)) {
            sum += attacker.weight;
            if self.rng.unit() * sum < attacker.weight
                && let Some(last) = group.last_mut()
            {
                *last = attacker.kind;
            }
        }
    }

    pub fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }
}

/// Where the hero is and what the player sees, for those who have to come from out of sight.
#[derive(Clone, Copy, Debug)]
pub struct Hiding {
    pub hero: Vec3,
    pub eye: Vec3,
    /// Direction of the view.
    pub view: Vec3,
}

impl Hiding {
    /// Whether the player could see the left or the right side of a body with this radius and height at a place.
    pub fn sees(&self, solids: &Solids, nearby: &mut Nearby, place: Vec3, (radius, height): (f32, f32)) -> bool {
        /// Cosine of the widest angle at which something is on the screen, with some reserve.
        const EDGE: f32 = 0.5;
        let way = place + Vec3::Y * (0.8 * height) - self.eye;
        let aside = way.cross(Vec3::Y).normalize_or_zero() * radius;
        way.normalize_or_zero().dot(self.view) > EDGE
            && [way + aside, way - aside]
                .iter()
                .any(|way| solids.cast(nearby, self.eye, *way, 0.05).is_none())
    }

    /// A place on the ground at the right distance where a body with this radius can stand unseen, and whether it can walk to
    /// the hero from there. Looks for at most one way, so that no step takes long: ask again in a later step for a better place.
    pub fn place(
        &self,
        solids: &Solids,
        field: &mut Field,
        nearby: &mut Nearby,
        rng: &mut Rng,
        (radius, height): (f32, f32),
    ) -> Option<(Vec3, bool)> {
        const TRIES: usize = 24;
        let (near, far) = encounters().hidden;
        let place = (0..TRIES).find_map(|_| {
            let place = self.hero + rng.heading() * rng.range(near, far);
            let place = vec3(place.x, solids.ground(place.x, place.z), place.z);
            let is_good =
                field.is_free(solids, place, radius + 0.2) && !self.sees(solids, nearby, place, (radius, height));
            is_good.then_some(place)
        })?;
        let can_walk = field.is_open(solids, place, self.hero, radius)
            || field.find(solids, place, self.hero, radius, &mut Vec::new()) == Some(true);
        Some((place, can_walk))
    }
}

/// A free place on the ground around another one. `is_good` says what else is asked of it.
pub fn beside(
    solids: &Solids,
    field: &mut Field,
    rng: &mut Rng,
    center: Vec3,
    ring: (f32, f32),
    radius: f32,
    mut is_good: impl FnMut(Vec3) -> bool,
) -> Option<Vec3> {
    (0..40).find_map(|try_| {
        // The ring grows when it is full of trunks.
        let place = center + rng.heading() * rng.range(ring.0, ring.1 + 0.15 * try_ as f32);
        let place = vec3(place.x, solids.ground(place.x, place.z), place.z);
        (field.is_free(solids, place, radius + 0.15) && is_good(place)).then_some(place)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ts_rules::trial;

    use super::*;
    use crate::field::tests::{plain, trunk};

    const STEP: f32 = 0.05;
    /// The kinds that are in the game.
    const TRIED: [EnemyKind; 3] = [
        EnemyKind::RagnoTessitore,
        EnemyKind::DroneSegatore,
        EnemyKind::TrollDiFango,
    ];

    fn moment(trial: &Trial) -> Moment<'_> {
        Moment {
            trial,
            hero: Vec3::ZERO,
            level: 1,
            altars: &[],
            homes: [None; 3],
            ready: &TRIED,
            wanted: None,
            enemies: 0,
            is_fighting: false,
        }
    }

    #[test]
    fn the_data_fit_together() {
        let data = encounters();
        assert!(data.spread.0 > 0.0 && data.spread.0 < data.spread.1);
        assert!(
            (0.5 * (data.spread.0 + data.spread.1) - 1.0).abs() < 1e-5,
            "the mean belongs to the difficulty"
        );
        assert!(data.unnoticed < data.arrive && data.arrive < data.leave && data.hidden.1 < data.lost.0);
        assert!(0.0 < data.altar_peace && data.altar_peace < data.altar_quiet);
        assert_eq!(data.homes.len(), Family::ALL.len());
        for kind in EnemyKind::ALL {
            assert_eq!(
                data.ambushes.iter().filter(|attacker| attacker.kind == *kind).count(),
                usize::from(!kind.is_boss()),
                "{kind:?}: everybody attacks, and a boss waits"
            );
        }
        let is_first = |attacker: &&Attacker| attacker.from_level == 1;
        let first: Vec<EnemyKind> = data
            .ambushes
            .iter()
            .filter(is_first)
            .map(|attacker| attacker.kind)
            .collect();
        assert_eq!(first, TRIED, "the first two levels are those of the base game");
        for (seed, kind) in [
            (0, EnemyKind::TrollDiFango),
            (1, EnemyKind::DroneSegatore),
            (2, EnemyKind::RagnoTessitore),
        ] {
            let guard = data
                .guards
                .iter()
                .find(|guard| guard.seed == seed)
                .expect("every seed is guarded");
            assert_eq!(guard.kind, kind);
            for difficulty in Difficulty::ALL {
                let (fewest, most) = guard.count(*difficulty);
                assert!(
                    1 <= fewest && fewest <= most && most <= 3,
                    "seed {seed} on {difficulty:?}: {fewest} to {most}"
                );
                // Nobody has more to do with at a seed than when he is ambushed.
                assert!(
                    most <= trial(*difficulty).group.1,
                    "seed {seed} on {difficulty:?}: {most}"
                );
            }
            // The first seed of most players: two trolls at once are too much for somebody who has just begun.
            if kind == EnemyKind::TrollDiFango {
                assert_eq!(guard.count(Difficulty::Facile), (1, 1));
                assert_eq!(guard.count(Difficulty::Medio), (2, 2));
            }
        }
    }

    /// Sends a hero through the forest for a thousand ambushes and more, and counts.
    #[test]
    fn ambushes_come_as_often_and_as_large_as_the_difficulty_says() {
        for difficulty in Difficulty::ALL {
            let trial = trial(*difficulty);
            let mut director = Director::new(17);
            let (mut waited, mut waits, mut sizes) = (0.0, Vec::new(), BTreeMap::new());
            while waits.len() < 1500 {
                waited += STEP;
                if let Some(group) = director.step(STEP, &moment(trial)) {
                    waits.push(waited);
                    *sizes.entry(group.len() as u32).or_insert(0) += 1;
                    waited = 0.0;
                }
            }
            let waits = &waits[1..];
            let mean = waits.iter().sum::<f32>() / waits.len() as f32;
            assert!((mean / trial.calm - 1.0).abs() < 0.04, "{difficulty:?}: every {mean} s");
            let (shortest, longest) = waits
                .iter()
                .fold((f32::MAX, 0.0_f32), |a, b| (a.0.min(*b), a.1.max(*b)));
            assert!(
                shortest >= 0.49 * trial.calm,
                "{difficulty:?}: no quiet stretch, only {shortest} s"
            );
            assert!(
                longest <= 1.51 * trial.calm,
                "{difficulty:?}: nothing happens for {longest} s"
            );
            // Every size between the fewest and the most comes about equally often.
            let expected: Vec<u32> = (trial.group.0..=trial.group.1).collect();
            assert_eq!(sizes.keys().copied().collect::<Vec<_>>(), expected, "{difficulty:?}");
            for (size, count) in &sizes {
                let share = *count as f32 / 1500.0 * expected.len() as f32;
                assert!(
                    (share - 1.0).abs() < 0.15,
                    "{difficulty:?}: {size} enemies {count} times"
                );
            }
        }
    }

    #[test]
    fn the_first_seconds_altars_and_fights_are_quiet() {
        let trial = trial(Difficulty::Difficile);
        for seed in 0..200 {
            let mut director = Director::new(seed);
            let mut seconds = 0.0;
            while director.step(STEP, &moment(trial)).is_none() {
                seconds += STEP;
            }
            assert!(seconds >= 45.0 - 2.0 * STEP, "after {seconds} s");
        }
        let altars = [vec3(20.0, 5.0, 0.0)];
        let mut director = Director::new(3);
        let mut ambushed =
            |moment: &Moment, seconds: f32| (0..(seconds / STEP) as u32).any(|_| director.step(STEP, moment).is_some());
        let resting = Moment {
            altars: &altars,
            ..moment(trial)
        };
        assert!(!ambushed(&resting, 600.0), "attacked at an altar");
        let fighting = Moment {
            is_fighting: true,
            enemies: 2,
            ..moment(trial)
        };
        assert!(!ambushed(&fighting, 600.0), "attacked during a fight");
        let crowded = Moment {
            enemies: 6,
            ..moment(trial)
        };
        assert!(!ambushed(&crowded, 600.0), "more than six at a time");
        assert!(!ambushed(&fighting, 1.0));
        assert!(!ambushed(&moment(trial), 0.49 * trial.calm), "no rest after a fight");
        assert!(ambushed(&moment(trial), 1.1 * trial.calm));
    }

    #[test]
    fn everybody_attacks_most_often_at_home() {
        let trial = trial(Difficulty::Medio);
        let homes = [vec3(0.0, 0.0, 0.0), vec3(500.0, 0.0, 0.0), vec3(0.0, 0.0, 500.0)];
        for own in TRIED {
            let mut director = Director::new(8);
            let mut counts = BTreeMap::new();
            let moment = Moment {
                hero: homes[own.family() as usize] + vec3(30.0, 0.0, 10.0),
                homes: homes.map(|home| Some((home, 25.0))),
                ..moment(trial)
            };
            let mut ambushes = 0;
            while ambushes < 400 {
                for kind in director.step(STEP, &moment).into_iter().flatten() {
                    *counts.entry(kind).or_insert(0) += 1;
                    ambushes += 1;
                }
            }
            assert_eq!(counts.len(), TRIED.len(), "the others come as well: {counts:?}");
            let most = counts.iter().max_by_key(|(_, count)| **count).map(|(kind, _)| *kind);
            assert_eq!(most, Some(own), "{counts:?}");
        }
    }

    #[test]
    fn at_least_one_of_every_ambush_gets_to_a_hero_high_up() {
        let flies = |kind: &EnemyKind| species(*kind).flies();
        let mut director = Director::new(4);
        for difficulty in Difficulty::ALL {
            let (mut ambushes, mut others) = (0, 0);
            while ambushes < 300 {
                let Some(group) = director.step(STEP, &moment(trial(*difficulty))) else {
                    continue;
                };
                ambushes += 1;
                let mut below = group.clone();
                director.reach(&mut below, 2.0);
                assert_eq!(below, group, "on the ground everybody gets to him");
                let mut above = group.clone();
                director.reach(&mut above, 10.0);
                assert!(
                    above.iter().any(flies) && above.len() == group.len(),
                    "{group:?} became {above:?}"
                );
                others += above.iter().filter(|kind| !flies(kind)).count();
            }
            let has_companions = trial(*difficulty).group.1 > 1;
            assert!(others > 0 || !has_companions, "{difficulty:?}: only those who fly come");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_adventure() {
        let story = |seed| {
            let mut director = Director::new(seed);
            (0..40_000)
                .filter_map(|step| Some((step, director.step(STEP, &moment(trial(Difficulty::Medio)))?)))
                .collect::<Vec<_>>()
        };
        assert_eq!(story(5), story(5));
        assert_ne!(story(5), story(6));
    }

    #[test]
    fn an_ambush_hides_behind_trunks_or_behind_the_back() {
        let mut rng = Rng::new(2, "trunks");
        let trunks = (0..90).map(|_| {
            let place = rng.heading() * rng.range(4.0, 40.0);
            trunk(place.x, place.z, rng.range(0.4, 1.4))
        });
        let solids = plain(trunks.collect());
        let (mut field, mut nearby) = (Field::default(), Nearby::default());
        let mut around = Vec::new();
        for turn in 0..40 {
            let view = rng.heading();
            let hiding = Hiding {
                hero: Vec3::ZERO,
                eye: vec3(0.0, 2.5, 0.0) - view * 5.0,
                view,
            };
            let place = (0..20).find_map(|_| {
                field.step();
                let (place, can_walk) = hiding.place(&solids, &mut field, &mut nearby, &mut rng, (0.55, 1.15))?;
                can_walk.then_some(place)
            });
            let place = place.unwrap_or_else(|| panic!("no place in turn {turn}"));
            assert!(
                !hiding.sees(&solids, &mut nearby, place, (0.55, 1.15)),
                "in full view at {place}"
            );
            assert!((17.0..=30.0).contains(&flat(place).length()) && field.is_free(&solids, place, 0.55));
            around.push(place);
        }
        assert!(
            around.iter().any(|a| around.iter().any(|b| a.distance(*b) > 20.0)),
            "always the same place"
        );
    }
}
