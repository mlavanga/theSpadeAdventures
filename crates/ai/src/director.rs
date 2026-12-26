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
    /// The landmark in which each family lives. All of it is home, and at least so many metres around its middle.
    pub homes: BTreeMap<Family, String>,
    pub home_reach: f32,
    /// The landmark in which nobody is ambushed: see [`Director::spare`].
    pub refuge: String,
    /// How many times more often a kind of the later levels comes as long as the hero has not met it, and a family that a quest asks for.
    pub unknown: f32,
    pub wanted: f32,
    pub ambushes: Vec<Attacker>,
    /// Guards appear when the hero is closer than this to their seed, and are taken away beyond `leave`.
    pub arrive: f32,
    pub leave: f32,
    /// Farther away than this, guards may also appear in sight of the player.
    pub unnoticed: f32,
    pub guards: Vec<Guard>,
    pub lords: Lords,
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
    /// Who takes the place of one of them on Medio and Difficile: see [`Guard::who_at`].
    #[serde(default)]
    pub leader: Option<EnemyKind>,
    /// Distance from the seed.
    pub ring: (f32, f32),
    /// Fewest and most on each difficulty.
    facile: (u32, u32),
    medio: (u32, u32),
    difficile: (u32, u32),
}

/// What is the same for all lords of the zones. The rest is in their entries in `enemies.ron`. Metres and seconds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lords {
    /// He is there as soon as the hero is so near to the rim of his arena, and gone when the hero is so much farther away.
    pub comes: f32,
    pub goes: f32,
    /// His roar throws back whoever is so near, with this velocity away from him and upwards.
    pub roars: f32,
    pub throws: (f32, f32),
    /// Most helpers at the same time, and how far before or behind the rim of the arena they come in.
    pub helpers: usize,
    pub rim: (f32, f32),
    /// The hero has got away when the lord has turned back for so long. From then on he heals this share of his life every second.
    pub calms: f32,
    pub heals: f32,
    /// After his fall there is peace for so many times as long as usual between two ambushes.
    pub rests: f32,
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

    /// Of which kind the guard with this number is for a hero of this level. The first one, number 0, is the leader if there is one and he can
    /// be shown. Nobody leads the guards before his kind also attacks in the forest.
    pub fn who_at(&self, number: u32, (difficulty, level): (Difficulty, u32), ready: &[EnemyKind]) -> EnemyKind {
        let attacks = |one: &Attacker, leader: &EnemyKind| one.kind == *leader && level >= one.from_level;
        let leads = |leader: &EnemyKind| {
            number == 0
                && difficulty != Difficulty::Facile
                && ready.contains(leader)
                && encounters().ambushes.iter().any(|one| attacks(one, leader))
        };
        self.leader.filter(leads).unwrap_or(self.kind)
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
    /// Middle and radius of the place in which nobody is ambushed.
    refuge: Option<(Vec3, f32)>,
    /// How often each of [`Encounters::ambushes`] could come when the last ambush was drawn, compared with the others.
    odds: Vec<f32>,
    /// The kinds that have come so far.
    met: Vec<EnemyKind>,
}

impl Director {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed, "encounters"),
            seconds: 0.0,
            left: None,
            refuge: None,
            odds: Vec::new(),
            met: Vec::new(),
        }
    }

    /// From now on nobody is ambushed within this radius around this place: the middle and the radius of the landmark
    /// [`Encounters::refuge`]. Those who hunt the hero already follow him there.
    pub fn spare(&mut self, refuge: Option<(Vec3, f32)>) {
        self.refuge = refuge;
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
        self.weigh(moment);
        let mut group: Vec<EnemyKind> = Vec::with_capacity(count);
        for _ in 0..count {
            let next = self.draw(group.iter(), |_| true);
            group.extend(next);
        }
        Some(group)
    }

    /// No ambush comes here and now: neither in the first seconds nor near an altar nor in the village.
    pub fn is_quiet(&self, moment: &Moment) -> bool {
        let data = encounters();
        let is_within = |middle: Vec3, reach: f32| flat(moment.hero - middle).length() < reach;
        self.seconds < data.first_quiet
            || moment.altars.iter().any(|altar| is_within(*altar, data.altar_quiet))
            || self.refuge.is_some_and(|(middle, radius)| is_within(middle, radius))
    }

    /// Who can come here and now, and how often.
    fn weigh(&mut self, moment: &Moment) {
        let data = encounters();
        self.odds.clear();
        self.odds.extend(data.ambushes.iter().map(|attacker| {
            if !moment.ready.contains(&attacker.kind) || moment.level < attacker.from_level {
                return 0.0;
            }
            let family = attacker.kind.family();
            let is_home = moment.homes[family as usize]
                .is_some_and(|(middle, radius)| flat(moment.hero - middle).length() < radius.max(data.home_reach));
            let weight = if is_home { attacker.at_home } else { attacker.weight };
            if moment.wanted == Some(family) {
                weight * data.wanted
            } else {
                weight
            }
        }));
    }

    /// One more for a group in which these are already, if somebody who can come is right for it.
    fn draw<'a>(
        &mut self,
        others: impl Iterator<Item = &'a EnemyKind> + Clone,
        is_right: impl Fn(&EnemyKind) -> bool,
    ) -> Option<EnemyKind> {
        let data = encounters();
        let comes_alone = |kind: &EnemyKind| data.ambushes.iter().any(|one| one.kind == *kind && one.alone);
        let has_company = others.clone().any(comes_alone);
        let mut sum = 0.0;
        let mut chosen = None;
        for (attacker, odds) in data.ambushes.iter().zip(&self.odds) {
            let kind = attacker.kind;
            let here = others.clone().filter(|other| **other == kind).count();
            if *odds <= 0.0 || here >= attacker.most || !(attacker.alone || has_company) || !is_right(&kind) {
                continue;
            }
            let is_unknown = attacker.from_level > first_level() && here == 0 && !self.met.contains(&kind);
            let weight = if is_unknown { odds * data.unknown } else { *odds };
            sum += weight;
            if self.rng.unit() * sum < weight {
                chosen = Some(kind);
            }
        }
        chosen
    }

    /// The last word on an ambush before it comes out of hiding. It has to get to a hero who is `height` metres above the ground: whoever
    /// only fights down there stays away for somebody else, and at least one of them flies. Ask as late as possible, because until then
    /// he goes on climbing. Those who come now he knows from then on.
    pub fn reach(&mut self, group: &mut [EnemyKind], height: f32) {
        if height > encounters().high {
            for index in 0..group.len() {
                if !species(group[index]).reaches_up() {
                    let (before, after) = (&group[..index], &group[index + 1..]);
                    let other = self.draw(before.iter().chain(after), |kind| species(*kind).reaches_up());
                    group[index] = other.unwrap_or(group[index]);
                }
            }
            self.lend_wings(group);
        }
        for kind in group {
            if !self.met.contains(kind) {
                self.met.push(*kind);
            }
        }
    }

    /// Puts somebody who flies into the last place unless one of them does.
    fn lend_wings(&mut self, group: &mut [EnemyKind]) {
        let flies = |kind: &EnemyKind| species(*kind).flies();
        if group.iter().any(flies) {
            return;
        }
        let mut sum = 0.0;
        for attacker in encounters().ambushes.iter().filter(|attacker| flies(&attacker.kind)) {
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
    use crate::heading;

    const STEP: f32 = 0.05;
    /// The kinds that attack from the beginning, those of the base game.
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

    /// The table of the design: how often anywhere and at home, how many at most, whether alone as well, and from which level on.
    const TABLE: [(EnemyKind, f32, f32, usize, bool, u32); 9] = [
        (EnemyKind::RagnoTessitore, 3.0, 5.0, 5, true, 1),
        (EnemyKind::DroneSegatore, 2.2, 6.0, 3, true, 1),
        (EnemyKind::TrollDiFango, 1.2, 8.0, 2, true, 1),
        (EnemyKind::GiaguaroDOmbra, 1.5, 4.5, 2, true, 3),
        (EnemyKind::SentinellaTrivella, 1.5, 4.5, 2, true, 3),
        (EnemyKind::TrollDelleRadici, 1.3, 3.9, 1, true, 4),
        (EnemyKind::PiantaCarnivora, 0.6, 1.8, 1, false, 3),
        (EnemyKind::TorrettaLaser, 0.3, 1.5, 2, false, 4),
        (EnemyKind::TrollDiPietra, 0.4, 1.2, 1, true, 6),
    ];

    /// The middles of the zones, in the order of the families, with the radius of the new map.
    const HOMES: [Option<(Vec3, f32)>; 3] = [
        Some((vec3(0.0, 0.0, 0.0), 120.0)),
        Some((vec3(500.0, 0.0, 0.0), 120.0)),
        Some((vec3(0.0, 0.0, 500.0), 120.0)),
    ];

    /// The next ambush, after some minutes in a few steps.
    fn next(director: &mut Director, moment: &Moment) -> Vec<EnemyKind> {
        (0..100)
            .find_map(|_| director.step(20.0, moment))
            .expect("an ambush comes")
    }

    /// How often each kind of the table is chosen when these are already there.
    fn expected(weight: impl Fn(usize) -> f32, level: u32, others: &[EnemyKind]) -> [f32; 9] {
        let has_company = others
            .iter()
            .any(|kind| TABLE.iter().any(|row| row.0 == *kind && row.4));
        let mut shares = [0.0; 9];
        for (index, (kind, _, _, most, alone, from)) in TABLE.iter().enumerate() {
            let is_full = others.iter().filter(|other| *other == kind).count() >= *most;
            if level >= *from && !is_full && (*alone || has_company) {
                shares[index] = weight(index);
            }
        }
        let sum: f32 = shares.iter().sum();
        shares.map(|share| share / sum)
    }

    /// Compares the first two of ten thousand ambushes with what is expected.
    fn compare(what: &str, moment: &Moment, weight: impl Fn(usize) -> f32 + Copy) {
        const DRAWS: usize = 10_000;
        let mut director = Director::new(moment.level.into());
        let of = |kind: EnemyKind| TABLE.iter().position(|row| row.0 == kind).expect("no lord comes");
        let (mut first, mut second, mut pairs) = ([0.0_f32; 9], [0.0_f32; 9], 0.0);
        for kind in moment.ready {
            // He knows them all.
            director.reach(&mut [*kind], 0.0);
        }
        for _ in 0..DRAWS {
            let group = next(&mut director, moment);
            assert!((moment.trial.group.0 as usize..=moment.trial.group.1 as usize).contains(&group.len()));
            for (kind, .., most, alone, from) in TABLE {
                let count = group.iter().filter(|other| **other == kind).count();
                assert!(
                    count <= most && (count == 0 || moment.level >= from),
                    "{what}: {group:?}"
                );
                assert!(alone || group[0] != kind, "{what}: {group:?}");
            }
            first[of(group[0])] += 1.0 / DRAWS as f32;
            if let Some(kind) = group.get(1) {
                second[of(*kind)] += 1.0;
                pairs += 1.0;
            }
        }
        let expected_first = expected(weight, moment.level, &[]);
        let mut expected_second = [0.0; 9];
        for (index, share) in expected_first.iter().enumerate() {
            let given = expected(weight, moment.level, &[TABLE[index].0]);
            expected_second = std::array::from_fn(|other| expected_second[other] + share * given[other]);
        }
        for (index, row) in TABLE.iter().enumerate() {
            for (place, share, wanted) in [
                ("first", first[index], expected_first[index]),
                ("second", second[index] / pairs, expected_second[index]),
            ] {
                assert!(
                    (share - wanted).abs() < 0.018 && (share > 0.0) == (wanted > 0.0),
                    "{what}: {:?} is the {place} in {share:.3} of the ambushes instead of {wanted:.3}",
                    row.0
                );
            }
        }
    }

    #[test]
    fn the_shares_are_those_of_the_table() {
        let anywhere = |index: usize| TABLE[index].1;
        for level in [3, 4, 5, 6, 20] {
            for difficulty in Difficulty::ALL {
                let moment = Moment {
                    level,
                    ready: EnemyKind::ALL,
                    homes: HOMES,
                    hero: vec3(250.0, 0.0, 250.0),
                    ..moment(trial(*difficulty))
                };
                compare("anywhere", &moment, anywhere);
            }
        }
        for own in Family::ALL {
            let (middle, _) = HOMES[*own as usize].expect("everybody has a home");
            let at_home = |index: usize| {
                let (kind, anywhere, at_home, ..) = TABLE[index];
                if kind.family() == *own { at_home } else { anywhere }
            };
            let twice = |index: usize| at_home(index) * if TABLE[index].0.family() == *own { 2.0 } else { 1.0 };
            let moment = Moment {
                level: 9,
                ready: EnemyKind::ALL,
                homes: HOMES,
                hero: middle + vec3(80.0, 3.0, -60.0),
                ..moment(trial(Difficulty::Medio))
            };
            compare("at home", &moment, at_home);
            let moment = Moment {
                wanted: Some(*own),
                ..moment
            };
            compare("at home, and a quest asks for them", &moment, twice);
        }
    }

    /// The base game must not change for those who begin: the same seed gives the same ambushes as there.
    #[test]
    fn at_the_first_two_levels_everything_is_drawn_as_before() {
        let as_before = |mut rng: Rng, trial: &Trial| {
            let count = trial.group.0 + rng.below((trial.group.1 - trial.group.0 + 1) as usize) as u32;
            let mut group = Vec::new();
            for _ in 0..count {
                let (mut sum, mut chosen) = (0.0, None);
                for (kind, weight, _, most, ..) in &TABLE[..3] {
                    if group.iter().filter(|other| *other == kind).count() < *most {
                        sum += weight;
                        if rng.unit() * sum < *weight {
                            chosen = Some(*kind);
                        }
                    }
                }
                group.extend(chosen);
            }
            (group, rng.bits())
        };
        for difficulty in Difficulty::ALL {
            for level in [1, 2] {
                let moment = Moment {
                    level,
                    ready: EnemyKind::ALL,
                    ..moment(trial(*difficulty))
                };
                let mut director = Director::new(11);
                let mut ambushes = 0;
                while ambushes < 1000 {
                    let before = director.rng.clone();
                    let Some(mut group) = director.step(STEP, &moment) else {
                        continue;
                    };
                    director.reach(&mut group, 0.0);
                    let after = director.rng.clone().bits();
                    assert_eq!(
                        (group, after),
                        as_before(before, moment.trial),
                        "{difficulty:?}, level {level}"
                    );
                    ambushes += 1;
                }
            }
        }
    }

    /// A small landmark is the middle of a zone, a big one is all of it.
    #[test]
    fn home_is_the_landmark_and_at_least_what_lies_around_it() {
        let trial = trial(Difficulty::Medio);
        for (radius, reach) in [(25.0, 65.0), (120.0, 120.0)] {
            for (apart, is_home) in [(0.0, true), (reach - 1.0, true), (reach + 1.0, false)] {
                let middle = vec3(40.0, 2.0, -300.0);
                let moment = Moment {
                    hero: middle + heading(1.0) * apart + Vec3::Y * 11.0,
                    homes: [Some((middle, radius)); 3],
                    level: 9,
                    ready: EnemyKind::ALL,
                    ..moment(trial)
                };
                let mut director = Director::new(1);
                director.weigh(&moment);
                let wanted = TABLE.map(|row| if is_home { row.2 } else { row.1 });
                assert_eq!(director.odds, wanted, "{apart} m from a landmark of {radius} m");
            }
        }
    }

    #[test]
    fn nobody_is_ambushed_in_the_village() {
        let world = include_str!("../../../assets/data/world.ron");
        let names = encounters().homes.values().chain([&encounters().refuge]);
        for name in names {
            assert!(world.contains(&format!("\"{name}\"")), "there is no landmark {name}");
        }
        let trial = trial(Difficulty::Difficile);
        let mut director = Director::new(9);
        let village = (vec3(0.0, 4.0, 90.0), 105.0);
        director.spare(Some(village));
        let mut ambushes = |apart: f32| {
            let moment = Moment {
                hero: village.0 + heading(2.0) * apart,
                ..moment(trial)
            };
            let steps = (0..(1200.0 / STEP) as u32).filter(|_| director.step(STEP, &moment).is_some());
            let count = steps.count();
            assert_eq!(
                director.is_quiet(&moment),
                apart < 105.0,
                "an ambush that hides must not come out"
            );
            count
        };
        assert_eq!(ambushes(0.0), 0);
        assert_eq!(ambushes(104.0), 0);
        assert!(ambushes(106.0) > 20);
        assert_eq!(ambushes(60.0), 0);
        // Nobody knows of a village: as before.
        director.spare(None);
        assert!(!director.is_quiet(&Moment {
            hero: village.0,
            ..moment(trial)
        }));
    }

    #[test]
    fn who_is_new_comes_three_times_as_often_until_he_has_come() {
        let trial = trial(Difficulty::Medio);
        let moment = Moment {
            level: 3,
            ready: EnemyKind::ALL,
            ..moment(trial)
        };
        // Weights at level 3 for the first of a group, new ones times three: 3, 2.2, 1.2, 4.5, 4.5.
        let share = |meets: &[EnemyKind], kind: EnemyKind| {
            let mut count = 0.0;
            for seed in 0..10_000 {
                let mut director = Director::new(seed);
                director.reach(&mut meets.to_vec(), 0.0);
                let group = next(&mut director, &moment);
                count += f32::from(u8::from(group[0] == kind)) / 10_000.0;
            }
            count
        };
        let (jaguar, drill) = (EnemyKind::GiaguaroDOmbra, EnemyKind::SentinellaTrivella);
        for (meets, kind, wanted) in [
            (&[][..], jaguar, 4.5 / 15.4),
            (&[], EnemyKind::RagnoTessitore, 3.0 / 15.4),
            (&[jaguar], jaguar, 1.5 / 12.4),
            (&[jaguar], drill, 4.5 / 12.4),
            (&[jaguar, drill], drill, 1.5 / 9.4),
        ] {
            let share = share(meets, kind);
            assert!(
                (share - wanted).abs() < 0.015,
                "{kind:?} comes in {share:.3} instead of {wanted:.3} after {meets:?}"
            );
        }
        // Whoever was drawn but never came is still unknown, and one ambush does not consist of the same surprise twice.
        let (mut pairs, mut firsts) = (0, 0);
        for seed in 0..4000 {
            let mut director = Director::new(seed);
            let group = next(&mut director, &moment);
            assert!(director.met.is_empty());
            firsts += u32::from(group[0] == jaguar);
            pairs += u32::from(group[..2] == [jaguar, jaguar]);
        }
        // 3, 2.2, 1.2, 1.5, 3 and the plant with 1.8.
        let share = f64::from(pairs) / f64::from(firsts);
        assert!((share - 1.5 / 12.7).abs() < 0.03, "{share}");
    }

    #[test]
    fn whoever_only_fights_on_the_ground_does_not_come_to_a_hero_in_the_trees() {
        let moment = Moment {
            level: 9,
            ready: EnemyKind::ALL,
            ..moment(trial(Difficulty::Difficile))
        };
        let stays_below = |kind: &EnemyKind| !species(*kind).reaches_up();
        let below = [
            EnemyKind::GiaguaroDOmbra,
            EnemyKind::SentinellaTrivella,
            EnemyKind::TrollDelleRadici,
        ];
        let mut director = Director::new(21);
        let (mut changed, mut sent) = (0, BTreeMap::new());
        for _ in 0..3000 {
            let group = next(&mut director, &moment);
            let mut above = group.clone();
            director.reach(&mut above, 9.0);
            assert_eq!(above.len(), group.len());
            assert!(
                !above.iter().any(|kind| below.contains(kind) || stays_below(kind)),
                "{above:?}"
            );
            assert!(above.iter().any(|kind| species(*kind).flies()), "{above:?}");
            for (index, (kind, .., most, alone, _)) in TABLE.iter().enumerate() {
                let count = above.iter().filter(|other| *other == kind).count();
                assert!(count <= *most, "{above:?}");
                assert!(*alone || count < above.len(), "{above:?}");
                *sent.entry(index).or_insert(0) += count;
            }
            // Nobody else is sent away, except the last one for somebody who flies.
            for (before, after) in group.iter().zip(&above).take(group.len() - 1) {
                assert!(before == after || stays_below(before), "{group:?} became {above:?}");
            }
            changed += u32::from(above != group);
        }
        assert!(changed > 500, "only {changed} of 3000 ambushes were changed");
        assert!(
            !director.met.iter().any(stays_below),
            "he has met nobody who stayed below"
        );
        assert!(sent.values().filter(|count| **count > 50).count() == 6, "{sent:?}");
    }

    #[test]
    fn a_new_kind_leads_the_guards_of_two_seeds() {
        let guard = |seed| encounters().guards.iter().find(|guard| guard.seed == seed);
        for (seed, usual, leader) in [
            (0, EnemyKind::TrollDiFango, None),
            (1, EnemyKind::DroneSegatore, Some(EnemyKind::SentinellaTrivella)),
            (2, EnemyKind::RagnoTessitore, Some(EnemyKind::GiaguaroDOmbra)),
        ] {
            let guard = guard(seed).expect("every seed is guarded");
            for difficulty in Difficulty::ALL {
                for number in 0..3 {
                    let is_new = number == 0 && *difficulty != Difficulty::Facile;
                    let wanted = leader.filter(|_| is_new).unwrap_or(usual);
                    // Nobody new comes to a beginner: the first two levels are those of the base game.
                    for level in 1..=ts_rules::MAX_LEVEL {
                        let wanted = if level < 3 { usual } else { wanted };
                        let who = guard.who_at(number, (*difficulty, level), EnemyKind::ALL);
                        assert_eq!(who, wanted, "{difficulty:?}, level {level}");
                        // Whoever cannot be shown yet stays at home.
                        assert_eq!(guard.who_at(number, (*difficulty, level), &TRIED), usual);
                    }
                }
            }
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
