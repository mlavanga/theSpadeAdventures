//! The numbers of `assets/data/looks.ron`. What they mean is written there.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::math::{Mat3, Quat, Vec2, Vec3};
use serde::Deserialize;
use ts_core::{HeroId, PersonId, PowerId, WeaponId};

use crate::clips::Clip;
use crate::pose::between;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Looks {
    pub heroes: BTreeMap<HeroId, Look>,
    pub villagers: BTreeMap<PersonId, Villager>,
    pub people: People,
    pub steps: Vec<Step>,
    pub weapons: BTreeMap<WeaponId, Handling>,
    pub casts: BTreeMap<PowerId, Blow>,
    pub roll: Blow,
    pub fetch: Fetch,
    pub gait: Gait,
    pub turn: Turn,
    pub leap: Leap,
    pub flinch: Flinch,
    pub blend: Blend,
    pub vine: Hang,
    pub climb: Ladder,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub body: String,
    pub size: f32,
    pub soles: f32,
    pub ease: Ease,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ease {
    pub every: f32,
    pub shift: f32,
    pub roll: f32,
    pub glance: f32,
    pub breath: f32,
}

/// Somebody who is no hero.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Villager {
    pub look: Look,
    #[serde(default)]
    pub model: Option<String>,
    pub instead: HeroId,
    pub tint: Vec3,
    #[serde(default)]
    pub holds: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct People {
    pub sees: f32,
    pub forgets: f32,
    pub waits: f32,
    pub patience: f32,
    pub turn: Vec2,
    pub eyes: f32,
    pub widest: Vec2,
    pub step: Pivot,
    pub talking: f32,
    pub dancing: f32,
    pub dance: Dance,
    pub calm: f32,
    pub hidden: f32,
    pub sparse: f32,
    pub every: usize,
    pub shadows: usize,
    pub room: Vec2,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dance {
    pub sway: f32,
    pub roll: f32,
    pub lift: f32,
    pub ahead: f32,
    pub round: f32,
    pub both: Vec2,
    pub spin: Vec2,
    pub one: Vec2,
    pub hand: Vec3,
    pub waves: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pivot {
    pub late: f32,
    pub span: f32,
    pub seconds: f32,
    pub lift: f32,
    pub ahead: f32,
    pub sinks: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub clip: Clip,
    pub speed: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handling {
    pub style: Style,
    #[serde(default)]
    pub carry: Option<Carry>,
    #[serde(default)]
    pub aside: f32,
    #[serde(default)]
    pub second: Option<Second>,
    #[serde(default)]
    pub thrust: Option<Thrust>,
    pub blows: Vec<Blow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Style {
    Blade,
    Bow,
    Crossbow,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carry {
    pub still: Hold,
    #[serde(default)]
    pub run: Option<Hold>,
    #[serde(default)]
    pub swing: f32,
    #[serde(default)]
    pub calm: f32,
    #[serde(default = "low")]
    pub elbow: Vec3,
    #[serde(default)]
    pub both: bool,
}

fn low() -> Vec3 {
    Vec3::new(-0.7, -0.8, -0.5)
}

/// Place of a hand and how the weapon lies in it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub place: Vec3,
    pub shaft: Vec3,
    pub ahead: Vec3,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Second {
    pub place: Vec3,
    #[serde(default = "up")]
    pub shaft: Vec3,
    #[serde(default = "ahead")]
    pub ahead: Vec3,
}

fn up() -> Vec3 {
    Vec3::Y
}

fn ahead() -> Vec3 {
    Vec3::Z
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrust {
    pub place: Vec3,
    pub shaft: Vec3,
    pub ahead: Vec3,
    pub back: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blow {
    pub clip: Clip,
    pub start: f32,
    pub lands: f32,
    pub end: f32,
    #[serde(default)]
    pub mirrored: bool,
    #[serde(default)]
    pub both: bool,
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default)]
    pub spins: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fetch {
    pub there: f32,
    pub back: f32,
    pub glide: f32,
    pub grasp: f32,
    pub over: Vec3,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gait {
    pub speed: f32,
    pub stance: f32,
    pub twist: f32,
    pub drop: f32,
    pub aside: f32,
    pub hop: f32,
    pub shoulders: f32,
    pub swivel: f32,
    pub arms: f32,
    pub lean: f32,
    pub bank: f32,
    pub widest_bank: f32,
    pub look: f32,
    pub widest: f32,
    pub aside_until: f32,
    pub waist: f32,
    pub turns_round: f32,
}

/// What the weight of a hero does when he starts, stops and turns.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub step: Pivot,
    pub quick: f32,
    pub twist: f32,
    pub lag: f32,
    pub widest: f32,
    pub chest: f32,
    pub wound: f32,
    pub throws: f32,
    pub stiff: f32,
    pub damp: f32,
    pub farthest: f32,
    pub gives: f32,
    pub push: f32,
    pub leaves: f32,
    pub heel: f32,
    pub heels: f32,
    pub still: f32,
    pub slow: f32,
    pub busy: f32,
    pub brakes: f32,
    pub loses: f32,
    pub lands: f32,
    pub fades: f32,
    pub reach: f32,
    pub pulls: f32,
    pub near: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leap {
    pub clip: Clip,
    pub rises: f32,
    pub turns: f32,
    pub falls: f32,
    pub speed: f32,
    pub lead: [Vec2; 3],
    pub trail: [Vec2; 3],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flinch {
    pub speed: f32,
    pub stiff: f32,
    pub damp: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blend {
    pub usual: f32,
    pub quick: f32,
    pub slow: f32,
    pub steps: f32,
    pub heading: f32,
    pub lean: f32,
    pub widest: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hang {
    pub bend: f32,
    pub stretch: f32,
    pub ahead: f32,
    pub apart: f32,
    pub quick: f32,
    pub kick: f32,
    pub tip: f32,
    pub trail: f32,
    pub give: f32,
    pub stiff: f32,
    pub damp: f32,
    pub reach: f32,
    pub palm: f32,
    pub fist: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    pub every: u8,
    pub step: f32,
    pub hands: Vec2,
    pub feet: Vec2,
    pub off: Vec2,
    pub near: f32,
    pub back: f32,
    pub inside: f32,
    pub apart: f32,
    pub sole: f32,
    pub fist: f32,
    pub push: f32,
    pub heel: Vec2,
    pub knees: f32,
    pub sway: f32,
    pub roll: f32,
    pub twist: f32,
    pub surge: f32,
    pub look: f32,
}

static LOOKS: LazyLock<Looks> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/looks.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/looks.ron: {error}"))
});

pub fn looks() -> &'static Looks {
    &LOOKS
}

impl Looks {
    pub fn of(&self, who: impl Into<PersonId>) -> &Look {
        let who = who.into();
        match who.hero() {
            Some(hero) => &self.heroes[&hero],
            None => &self.villagers[&who].look,
        }
    }

    pub fn handling(&self, weapon: WeaponId) -> &Handling {
        &self.weapons[&weapon]
    }
}

impl Hold {
    /// The turn that brings Y to the shaft and Z close to the knuckles.
    fn turn(&self) -> Quat {
        let shaft = self.shaft.normalize_or(Vec3::Y);
        let across = shaft.cross(self.ahead).normalize_or(Vec3::X);
        Quat::from_mat3(&Mat3::from_cols(across, shaft, across.cross(shaft)))
    }
}

impl Carry {
    /// Place and turn of the right hand: `moving` goes from standing at 0 to running at 1.
    pub fn at(&self, moving: f32) -> (Vec3, Quat) {
        let Some(run) = self.run.as_ref().filter(|_| moving > 0.0) else {
            return (self.still.place, self.still.turn());
        };
        let place = self.still.place.lerp(run.place, moving);
        (place, between(self.still.turn(), run.turn(), moving))
    }
}

impl Blow {
    /// Seconds of the clip that belong to a share of the deed, so that the blow lands at [`Act::LANDS`](ts_contracts::Act).
    pub fn seconds(&self, share: f32) -> f32 {
        let lands = ts_contracts::Act::LANDS;
        if share < lands {
            let share = share / lands;
            // It gathers speed towards the blow.
            self.start + (self.lands - self.start) * share * (0.6 + 0.4 * share)
        } else {
            self.lands + (self.end - self.lands) * (share - lands) / (1.0 - lands)
        }
    }
}

#[cfg(test)]
mod tests {
    use ts_contracts::Act;

    use super::*;

    #[test]
    fn the_file_describes_every_hero_weapon_and_power() {
        let looks = looks();
        assert!(HeroId::ALL.iter().all(|hero| looks.heroes.contains_key(hero)));
        assert!(PowerId::ALL.iter().all(|power| looks.casts.contains_key(power)));
        for weapon in WeaponId::ALL {
            let handling = &looks.weapons[weapon];
            assert!(!handling.blows.is_empty(), "{weapon:?} has no blow");
            for blow in &handling.blows {
                assert!(blow.start < blow.lands && blow.lands < blow.end, "{weapon:?}: {blow:?}");
            }
        }
        assert!(looks.steps.len() > 1 && looks.steps.is_sorted_by(|a, b| a.speed < b.speed));
    }

    #[test]
    fn the_file_describes_everybody_in_the_village() {
        let looks = looks();
        for person in PersonId::ALL {
            let look = looks.of(*person);
            // The movements of the heroes are there anyway.
            assert!(
                looks.heroes.values().any(|hero| hero.body == look.body),
                "{person:?} has the body of nobody"
            );
        }
        assert!(looks.villagers.keys().all(|person| person.hero().is_none()));
        let people = &looks.people;
        assert!(people.sees < people.forgets && people.forgets < people.sparse && people.sparse < people.hidden);
        assert!(people.patience < people.widest.x && people.every > 0);
    }

    #[test]
    fn a_blow_lands_when_the_rules_say() {
        let blow = Blow {
            clip: Clip::SwordAttack,
            start: 0.2,
            lands: 0.6,
            end: 1.1,
            mirrored: false,
            both: false,
            free: false,
            tilt: 0.0,
            spins: false,
        };
        assert!((blow.seconds(0.0) - 0.2).abs() < 1e-6);
        assert!((blow.seconds(Act::LANDS) - 0.6).abs() < 1e-6);
        assert!((blow.seconds(1.0) - 1.1).abs() < 1e-6);
        assert!((0..100).all(|i| blow.seconds(0.01 * i as f32) < blow.seconds(0.01 * (i + 1) as f32)));
    }
}
