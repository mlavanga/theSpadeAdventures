//! `ts_rules` (pure): numbers and formulas of the game that several parts share. The numbers are in `assets/data/rules.ron`.

mod damage;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use ts_core::{Difficulty, EnemyKind, HeroId, Progress};

pub use damage::{
    Aim, Blow, Origin, aim, average_enemy, critical_chance, felt_stun, hit_stop, is_heavy, lost_life, peace_after,
    press_lasts, shakes_off, steady_after_stagger,
};

pub const MAX_LEVEL: u32 = 20;

/// What the difficulty changes.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Trial {
    /// Factors for the life of enemies, for their blows, and for falls of the hero.
    pub enemy_life: f32,
    pub enemy_damage: f32,
    pub fall_damage: f32,
    /// Mean time between two ambushes in seconds.
    pub calm: f32,
    /// Fewest and most enemies of an ambush.
    pub group: (u32, u32),
    /// How many attack at the same time, and the shortest time between the beginnings of two attacks in seconds.
    pub attackers: usize,
    pub apart: f32,
    /// How well enemies foresee where a hero who runs will be when their blow arrives: 0 not at all, 1 as well as their kind can.
    pub foresight: f32,
    /// What every level of the hero after the first adds to the life of enemies and to their blows, as a share.
    pub growth: f32,
    /// Factors for the warning before a blow and for the pause after it.
    pub warning: f32,
    pub cooldown: f32,
    /// Share of the full life that comes back every second outside a fight.
    pub recovery: f32,
    /// How close to a vine a flying hero has to be to catch it, in metres.
    pub catch_radius: f32,
}

#[derive(Deserialize)]
struct Nature {
    life: u32,
    energy: u32,
}

/// A flask of Linfa, the drink that heals.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flask {
    /// Of the full life.
    pub share: f32,
    pub seconds: f32,
    /// How many a hero without gifts carries.
    pub room: u8,
}

/// What a finished quest gives for good.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Gift {
    /// Shares of the usual value: so much more life or energy, so much less time until a superpower is ready again.
    Life(f32),
    Energy(f32),
    Recharge(f32),
    /// So many more.
    Flasks(u8),
}

/// All gifts of a hero together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boon {
    /// Factors.
    pub life: f32,
    pub energy: f32,
    pub recharge: f32,
    /// How many flasks of Linfa the hero carries.
    pub flasks: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Numbers {
    facile: Trial,
    medio: Trial,
    difficile: Trial,
    ambra: Nature,
    toro: Nature,
    iara: Nature,
    zeno: Nature,
    life_per_level: f32,
    energy_per_level: f32,
    damage_per_level: f32,
    first_level: u32,
    more_per_level: u32,
    worth: BTreeMap<EnemyKind, u32>,
    seed: u32,
    flask: Flask,
    gifts: BTreeMap<String, Gift>,
    fight: damage::Fight,
}

impl Trial {
    /// Factor for the life of an enemy that attacks a hero of this level, and for its blows.
    pub fn strength(&self, level: u32) -> f32 {
        grown(1.0, self.growth, level)
    }
}

static NUMBERS: LazyLock<Numbers> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/rules.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/rules.ron: {error}"))
});

pub fn trial(difficulty: Difficulty) -> &'static Trial {
    match difficulty {
        Difficulty::Facile => &NUMBERS.facile,
        Difficulty::Medio => &NUMBERS.medio,
        Difficulty::Difficile => &NUMBERS.difficile,
    }
}

fn nature(hero: HeroId) -> &'static Nature {
    match hero {
        HeroId::Ambra => &NUMBERS.ambra,
        HeroId::Toro => &NUMBERS.toro,
        HeroId::Iara => &NUMBERS.iara,
        HeroId::Zeno => &NUMBERS.zeno,
    }
}

fn grown(start: f32, per_level: f32, level: u32) -> f32 {
    start * (1.0 + per_level * (level.clamp(1, MAX_LEVEL) - 1) as f32)
}

pub fn full_life(hero: HeroId, level: u32) -> f32 {
    grown(nature(hero).life as f32, NUMBERS.life_per_level, level).round()
}

pub fn full_energy(hero: HeroId, level: u32) -> f32 {
    grown(nature(hero).energy as f32, NUMBERS.energy_per_level, level).round()
}

pub fn flask() -> &'static Flask {
    &NUMBERS.flask
}

/// The gift of a quest, if it has one.
pub fn gift(errand: &str) -> Option<Gift> {
    NUMBERS.gifts.get(errand).copied()
}

/// What the quests that this hero has finished have given.
pub fn boon(progress: &Progress) -> Boon {
    let mut boon = Boon {
        life: 1.0,
        energy: 1.0,
        recharge: 1.0,
        flasks: NUMBERS.flask.room,
    };
    for (_, gift) in NUMBERS.gifts.iter().filter(|(errand, _)| progress.has_finished(errand)) {
        match gift {
            Gift::Life(share) => boon.life += share,
            Gift::Energy(share) => boon.energy += share,
            Gift::Recharge(share) => boon.recharge -= share,
            Gift::Flasks(more) => boon.flasks += more,
        }
    }
    boon
}

/// Full life and energy of the hero of a running game, gifts included.
pub fn life_of(progress: &Progress) -> f32 {
    (full_life(progress.hero, progress.level) * boon(progress).life).round()
}

pub fn energy_of(progress: &Progress) -> f32 {
    (full_energy(progress.hero, progress.level) * boon(progress).energy).round()
}

/// Factor for everything the hero strikes with, weapons and powers.
pub fn might(level: u32) -> f32 {
    grown(1.0, NUMBERS.damage_per_level, level)
}

/// Experience that leads from this level to the next one. `None` at the last level.
pub fn next_level(level: u32) -> Option<u32> {
    (level < MAX_LEVEL).then(|| NUMBERS.first_level + NUMBERS.more_per_level * (level.max(1) - 1))
}

/// Experience for a defeated enemy.
pub fn worth(kind: EnemyKind) -> u32 {
    NUMBERS.worth.get(&kind).copied().unwrap_or_default()
}

/// Experience for an ancient seed.
pub fn seed_worth() -> u32 {
    NUMBERS.seed
}

/// Adds experience, raises the level as often as it is enough for, and returns how many levels that were.
pub fn learn(progress: &mut Progress, experience: u32) -> u32 {
    let before = progress.level;
    progress.experience += experience;
    while let Some(needed) = next_level(progress.level).filter(|needed| progress.experience >= *needed) {
        progress.experience -= needed;
        progress.level += 1;
    }
    if progress.level == MAX_LEVEL {
        progress.experience = 0;
    }
    progress.level - before
}

#[cfg(test)]
mod tests {
    use ts_core::Errand;

    use super::*;

    #[test]
    fn everybody_is_worth_something_and_a_lord_most_of_all() {
        let common = EnemyKind::ALL
            .iter()
            .filter(|kind| !kind.is_boss())
            .map(|kind| worth(*kind));
        let lords = EnemyKind::ALL
            .iter()
            .filter(|kind| kind.is_boss())
            .map(|kind| worth(*kind));
        let (least, most) = (common.clone().min().unwrap(), common.max().unwrap());
        assert!(least > 0 && lords.min().unwrap() > 2 * most);
    }

    #[test]
    fn a_lord_shakes_off_what_stops_everybody_else() {
        // The Martello Sismico stuns with every blow.
        assert_eq!(felt_stun(EnemyKind::TrollDiFango, 0.7), 0.7);
        assert!(felt_stun(EnemyKind::Mapinguari, 0.7) < 0.22);
    }

    #[test]
    fn gifts_count_once_their_quest_is_finished() {
        let mut progress = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        let (life, energy) = (life_of(&progress), energy_of(&progress));
        assert_eq!(
            (life, energy),
            (full_life(HeroId::Toro, 1), full_energy(HeroId::Toro, 1))
        );
        for (name, step) in [
            ("campana", Errand::DONE),
            ("rami", Errand::DONE),
            ("ferri", 1),
            ("acque", 0),
        ] {
            progress.errands.push(Errand {
                name: name.into(),
                step,
                count: 0,
            });
        }
        assert_eq!(life_of(&progress), (1.15 * life).round());
        assert_eq!(energy_of(&progress), energy, "this quest is not finished");
        let boon = boon(&progress);
        assert!((boon.recharge - 0.85).abs() < 1e-6);
        assert_eq!(boon.flasks, flask().room);
        assert_eq!(gift("acque"), Some(Gift::Flasks(2)));
        assert_eq!(gift("semi"), None);
    }

    #[test]
    fn a_higher_difficulty_is_harder_in_every_way() {
        for (easy, hard) in [
            (Difficulty::Facile, Difficulty::Medio),
            (Difficulty::Medio, Difficulty::Difficile),
        ] {
            let (easy, hard) = (trial(easy), trial(hard));
            assert!(easy.enemy_life < hard.enemy_life && easy.enemy_damage < hard.enemy_damage);
            assert!(easy.fall_damage < hard.fall_damage && easy.recovery > hard.recovery);
            assert!(easy.calm > hard.calm && easy.group.0 < hard.group.0 && easy.group.1 < hard.group.1);
            assert!(
                easy.warning > hard.warning && easy.cooldown > hard.cooldown && easy.catch_radius > hard.catch_radius
            );
            assert!(easy.attackers < hard.attackers && easy.apart > hard.apart);
            assert!(easy.foresight < hard.foresight && easy.growth <= hard.growth);
        }
        assert_eq!(trial(Difficulty::Facile).fall_damage, 0.0, "falls never hurt on Facile");
        assert_eq!(
            trial(Difficulty::Medio).enemy_damage,
            1.0,
            "the numbers of the data files are those of Medio"
        );
    }

    #[test]
    fn a_fight_takes_as_long_at_a_high_level_and_leaves_no_more_life() {
        for difficulty in Difficulty::ALL {
            let trial = trial(*difficulty);
            assert_eq!(
                trial.strength(1),
                1.0,
                "the numbers of the data files are those of level 1"
            );
            for level in 1..MAX_LEVEL {
                let enemy = trial.strength(level);
                assert!(trial.strength(level + 1) > enemy, "{difficulty:?}: enemies grow");
                // The hero always grows at least as fast: whoever has learnt something feels it.
                assert!(might(level) >= enemy - 1e-4, "{difficulty:?}: level {level}");
                let life = full_life(HeroId::Ambra, level) / full_life(HeroId::Ambra, 1);
                assert!(life >= enemy - 1e-4, "{difficulty:?}: level {level}");
            }
        }
        let trial = trial(Difficulty::Medio);
        assert!(might(15) < 1.1 * trial.strength(15), "but on Medio never much faster");
    }

    #[test]
    fn heroes_grow_with_every_level() {
        for hero in HeroId::ALL {
            for level in 1..MAX_LEVEL {
                assert!(full_life(*hero, level + 1) > full_life(*hero, level));
                assert!(full_energy(*hero, level + 1) > full_energy(*hero, level));
                assert!(might(level + 1) > might(level));
            }
            assert_eq!(full_life(*hero, MAX_LEVEL + 1), full_life(*hero, MAX_LEVEL));
        }
        assert_eq!((full_life(HeroId::Toro, 1), might(1)), (150.0, 1.0));
    }

    #[test]
    fn experience_adds_up_to_levels() {
        let mut progress = Progress::new(HeroId::Zeno, Difficulty::Facile, 1);
        assert_eq!(learn(&mut progress, 49), 0);
        assert_eq!(learn(&mut progress, 1), 1);
        assert_eq!((progress.level, progress.experience), (2, 0));
        assert_eq!(learn(&mut progress, 75 + 100 + 3), 2, "several levels at once");
        assert_eq!((progress.level, progress.experience), (4, 3));
        learn(&mut progress, 1_000_000);
        assert_eq!(
            (progress.level, progress.experience, next_level(progress.level)),
            (MAX_LEVEL, 0, None)
        );
    }

    #[test]
    fn one_adventure_leads_to_a_level_in_the_middle() {
        let mut progress = Progress::new(HeroId::Iara, Difficulty::Facile, 1);
        // A troll, two drones and two spiders guard the three seeds, and one or two enemies come every minute and a half for half an hour.
        let [spider, drone, troll] = [
            EnemyKind::RagnoTessitore,
            EnemyKind::DroneSegatore,
            EnemyKind::TrollDiFango,
        ]
        .map(worth);
        let guards = troll + 2 * drone + 2 * spider;
        learn(
            &mut progress,
            guards + 3 * seed_worth() + 30 * (spider + drone + troll) / 3,
        );
        assert!((6..=10).contains(&progress.level), "level {}", progress.level);
    }
}
