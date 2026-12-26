//! What the kinds of enemies are like: `assets/data/enemies.ron`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use ts_collision::Shape;
use ts_core::{Difficulty, EnemyKind};

/// One kind of enemy, with its numbers for Medio.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Species {
    pub life: f32,
    /// Size of its capsule.
    pub radius: f32,
    pub height: f32,
    /// Height of its eyes above its soles.
    pub eyes: f32,
    pub gait: Gait,
    /// Speed of a chase and of circling around the hero.
    pub speed: f32,
    pub stroll: f32,
    /// Acceleration.
    pub haste: f32,
    /// Fastest turn in radians per second.
    pub turn: f32,
    /// How far it sees the hero, and how far as long as it suspects nothing. How far it hears him behind trunks, and how long it
    /// remembers him.
    pub sight: f32,
    pub notices: f32,
    pub hearing: f32,
    pub memory: f32,
    /// Distance that it keeps while others attack.
    pub circle: f32,
    /// How long it backs off after an attack.
    pub retreat: f32,
    /// A blow that takes at least so much life makes it stagger. It grows with the level of the hero as his blows do, but it is the same
    /// on every difficulty: what interrupts an enemy on Facile does so on Difficile.
    pub poise: f32,
    /// How much of a push it takes: 1 for a hero, less for the heavy ones.
    pub weight: f32,
    /// How it gets to the hero when it attacks him in the forest.
    #[serde(default)]
    pub comes: Comes,
    /// Goes around the hero to where he does not look, hardly to be seen, and attacks from there.
    #[serde(default)]
    pub stalks: bool,
    /// Seconds after which whoever stalks attacks a hero who keeps his eyes on it all the same.
    #[serde(default)]
    pub patience: f32,
    /// Blows do little to it and nothing stuns it unless it stands open.
    #[serde(default)]
    pub armour: bool,
    /// It goes back when it gets farther away from its post than this and the hero does not come back either.
    #[serde(default = "usual_leash")]
    pub leash: f32,
    /// What changes while a boss loses its life, in this order. Phase 0 is the beginning and not in this list.
    #[serde(default)]
    pub phases: Vec<Phase>,
    /// Seconds for which a boss roars when a phase begins, the first one included.
    #[serde(default)]
    pub roars: f32,
    pub attacks: Vec<Attack>,
}

fn usual_leash() -> f32 {
    45.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub enum Comes {
    /// Out of hiding, on its own legs or wings.
    #[default]
    Runs,
    /// Out of the ground, so many metres away from the hero over the ground, within so many seconds.
    Rises { ring: (f32, f32), lasts: f32 },
}

/// A part of the fight against a boss.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    /// Share of its life at which it begins.
    pub below: f32,
    /// Factor of its speed, and of how often it attacks.
    pub haste: f32,
    /// Who comes to its help, and how many on each difficulty.
    #[serde(default)]
    pub calls: Vec<(EnemyKind, u8, u8, u8)>,
}

/// Somebody on foot runs up to the hero for a swipe if there is no more than this between the heights on which they stand.
const LEVEL: f32 = 1.3;
/// Extra distance at which a swipe is worth a run-up.
const NEARBY: f32 = 3.5;
/// Share of the reach of a swipe at which it begins.
pub(crate) const CLOSE: f32 = 0.72;
/// From this height on, somebody on the ground sees a hero on a platform only from some distance.
pub(crate) const HIGH: f32 = 2.5;
/// What breaks out of the ground does not reach whoever stands higher above it than this.
pub(crate) const SPARED: f32 = 2.0;
/// The platforms in the trees are up to this high, with some reserve for the way there.
const PLATFORM: f32 = 15.0;
/// How far within the reach of an attack an enemy waits for its turn. The hero does not stand still.
const RESERVE: f32 = 1.0;

/// How it gets around.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Gait {
    Walks,
    /// `height` of its lowest point above the soles of the hero.
    Flies {
        height: f32,
    },
    /// Turns on the spot. Its speeds only say how nimble it is.
    Rooted,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    pub form: Form,
    pub harm: Harm,
    pub damage: f32,
    /// Nearest and farthest distance from the hero at which it begins. A swipe also lands within the farthest one.
    pub reach: (f32, f32),
    /// How often it is chosen, compared with the others that suit the distance.
    pub chance: f32,
    /// Warning before the strike, the strike itself, and how long the enemy is open to blows after it.
    pub warning: f32,
    pub lasts: f32,
    pub recovery: f32,
    /// Time until its next attack.
    pub pause: f32,
    /// Speed with which the hero is thrown back.
    pub push: f32,
    #[serde(default)]
    pub stun: f32,
    /// For how long the hero is slowed.
    #[serde(default)]
    pub slow: f32,
    /// For how long it stands open to every blow after this attack has missed. A throw has none: when it is over, nobody knows yet whether
    /// it hits.
    #[serde(default)]
    pub exposes: f32,
    /// A boss has this attack from this phase on.
    #[serde(default)]
    pub phase: u8,
}

/// What an attack does. Every form is one function in `attack`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Form {
    /// Hits what is in reach and within `arc` radians to either side.
    Swipe { arc: f32 },
    /// Jumps at the hero. `rise` is how high above the straight line. `lead` is how well it foresees where the hero runs: 0 not at
    /// all, 1 exactly.
    Leap { rise: f32, lead: f32 },
    /// Rushes through the hero in flight.
    Dive { speed: f32, lead: f32 },
    /// Throws something in an arc. It hurts everybody within `splash`, or whom it hits if that is 0.
    Throw {
        speed: f32,
        gravity: f32,
        size: f32,
        splash: f32,
        lead: f32,
    },
    /// Runs in a straight line through the hero, on foot. If something solid stops it, it stands open for `crash` seconds, whether it has
    /// hit or not.
    Charge { speed: f32, lead: f32, crash: f32 },
    /// Something breaks out of the ground below the hero and hurts whoever has his feet within `radius` and does not stand far above it.
    Erupt { radius: f32, lead: f32 },
    /// A straight ray of this width through the place where the hero was, as far as the attack reaches. Trunks and the ground stop it.
    Beam { width: f32 },
}

impl Attack {
    /// Whether it gets from the ground to a hero on a platform.
    fn reaches_up(&self) -> bool {
        matches!(self.form, Form::Throw { .. } | Form::Beam { .. }) && self.reach.1 > PLATFORM
    }
}

impl Form {
    /// Whether it goes over the ground or through it, so that a slope between the two does not matter.
    pub(crate) fn is_on_ground(&self) -> bool {
        matches!(self, Self::Charge { .. } | Self::Erupt { .. })
    }
}

/// Kind of a blow: the part of `ts_contracts::Harm` that enemies use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Harm {
    Blade,
    Blunt,
    Venom,
    Mud,
    Spark,
    Thorn,
}

static SPECIES: LazyLock<BTreeMap<EnemyKind, Species>> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/enemies.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/enemies.ron: {error}"))
});

pub fn species(kind: EnemyKind) -> &'static Species {
    &SPECIES[&kind]
}

impl Species {
    pub fn shape(&self) -> Shape {
        Shape {
            radius: self.radius,
            height: self.height,
            ..Shape::HERO
        }
    }

    pub fn flies(&self) -> bool {
        matches!(self.gait, Gait::Flies { .. })
    }

    pub fn is_rooted(&self) -> bool {
        self.gait == Gait::Rooted
    }

    /// Whether it gets to a hero who stands on a platform in the trees.
    pub fn reaches_up(&self) -> bool {
        self.flies() || self.attacks.iter().any(Attack::reaches_up)
    }

    /// Whether a run-up brings it right beside a hero who stands `rise` metres higher. `is_barred` says that something is in the way.
    fn runs_up(&self, rise: f32, is_barred: bool) -> bool {
        !is_barred && !self.is_rooted() && (self.flies() || rise.abs() < LEVEL)
    }

    /// Nearest and farthest distance over the ground at which an attack makes sense against a hero who stands `rise` metres higher: than
    /// its feet, or than the ground below him if the attack goes over the ground (`Form::is_on_ground`).
    pub fn span(&self, attack: &Attack, rise: f32, is_barred: bool) -> Option<(f32, f32)> {
        let (near, far) = attack.reach;
        match attack.form {
            Form::Swipe { .. } if self.runs_up(rise, is_barred) => Some((0.0, far + NEARBY)),
            // Whoever is tall enough also hits a hero who has climbed onto something right in front of it.
            Form::Swipe { .. } => (-LEVEL..LEVEL.max(0.75 * self.height))
                .contains(&rise)
                .then_some((0.0, CLOSE * far)),
            Form::Leap { .. } => (-4.0..=2.0).contains(&rise).then_some((near, far)),
            Form::Charge { .. } => (rise.abs() < LEVEL && !is_barred).then_some((near, far)),
            Form::Erupt { .. } => (rise < SPARED).then_some((near, far)),
            // The whole way counts, not only the part of it over the ground.
            Form::Dive { .. } | Form::Throw { .. } | Form::Beam { .. } => (rise.abs() < far).then(|| {
                let over_ground = |reach: f32| (reach * reach - rise * rise).max(0.0).sqrt();
                (over_ground(near), over_ground(far))
            }),
        }
    }

    /// Who comes to the help of a boss when this phase begins.
    pub fn helpers(&self, phase: u8, difficulty: Difficulty) -> impl Iterator<Item = EnemyKind> {
        let phase = usize::from(phase)
            .checked_sub(1)
            .and_then(|index| self.phases.get(index));
        let calls = phase.into_iter().flat_map(|phase| &phase.calls);
        calls.flat_map(move |(kind, facile, medio, difficile)| {
            let count = match difficulty {
                Difficulty::Facile => facile,
                Difficulty::Medio => medio,
                Difficulty::Difficile => difficile,
            };
            std::iter::repeat_n(*kind, usize::from(*count))
        })
    }

    /// Distance over the ground that it keeps from a hero who stands `rise` metres higher until its turn comes: the usual one if it
    /// can attack from there in this phase, or else as little more or less as it takes.
    pub fn keeps(&self, rise: f32, is_barred: bool, phase: u8) -> f32 {
        let usual = if rise > HIGH && !self.flies() {
            self.circle + 0.8 * rise
        } else {
            self.circle
        };
        let runs_up = self.runs_up(rise, is_barred);
        let place = |is_beside: bool| {
            let needs_touch = |attack: &&Attack| matches!(attack.form, Form::Swipe { .. }) && !runs_up;
            let has = |attack: &&Attack| attack.phase <= phase && needs_touch(attack) == is_beside;
            let places = self.attacks.iter().filter(has).filter_map(|attack| {
                let (near, far) = self.span(attack, rise, is_barred)?;
                let reserve = RESERVE.min(0.5 * (far - near));
                Some(usual.clamp(near + reserve, far - reserve))
            });
            places.min_by(|a, b| (a - usual).abs().total_cmp(&(b - usual).abs()))
        };
        // Nobody waits right beside the hero for a blow without a run-up, unless there is no other way to get at him.
        place(false).or_else(|| place(true)).unwrap_or(usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_believable_numbers() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            assert!(species.life > 0.0 && species.speed > species.stroll, "{kind:?}");
            assert!(species.height >= 2.0 * species.radius, "{kind:?} is no upright capsule");
            assert!(species.eyes < species.height && species.poise > 0.0, "{kind:?}");
            assert!(!species.attacks.is_empty() && species.attacks.len() < 256, "{kind:?}");
            for attack in &species.attacks {
                assert!(
                    attack.reach.0 < attack.reach.1 && attack.chance > 0.0,
                    "{kind:?}: {attack:?}"
                );
                let is_thrown = matches!(attack.form, Form::Throw { .. });
                assert!(attack.exposes == 0.0 || !is_thrown, "{kind:?}: {attack:?} never misses");
                if let Form::Charge { crash, .. } = attack.form {
                    assert!(crash > attack.exposes, "{kind:?}: a trunk is worth more than a miss");
                }
                // The warning has to be long enough for a human being, even on Difficile.
                assert!(attack.warning >= 0.45 && attack.lasts > 0.0, "{kind:?}: {attack:?}");
                assert!(attack.damage < 40.0, "{kind:?}: {attack:?} takes too much at once");
            }
        }
    }

    #[test]
    fn everybody_waits_where_one_of_its_attacks_begins() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            for (phase, is_barred) in (0..=species.phases.len() as u8).flat_map(|phase| [(phase, false), (phase, true)])
            {
                let attacks = || species.attacks.iter().filter(|attack| attack.phase <= phase);
                // From a pit up to the highest platforms.
                for rise in (-60..125).map(|rise| 0.1 * rise as f32) {
                    let mut spans = attacks().filter_map(|attack| species.span(attack, rise, is_barred));
                    let reaches_up = species.flies() || attacks().any(Attack::reaches_up);
                    if !reaches_up && spans.clone().next().is_none() {
                        // Against those who only fight on the ground a platform is a safe place.
                        continue;
                    }
                    let keeps = species.keeps(rise, is_barred, phase);
                    assert!(
                        spans.any(|(near, far)| (near..=far).contains(&(keeps - 0.3))
                            && (near..=far).contains(&(keeps + 0.3))),
                        "{kind:?} waits {keeps} m from a hero {rise} m above it, barred: {is_barred}, phase {phase}"
                    );
                }
                assert!(
                    is_barred || species.keeps(0.0, false, phase) == species.circle,
                    "{kind:?} keeps its distance on the plain"
                );
            }
        }
    }

    #[test]
    fn somebody_reaches_a_hero_high_up_in_the_trees() {
        let reaches = |kind: EnemyKind| species(kind).reaches_up();
        assert!(reaches(EnemyKind::DroneSegatore) && reaches(EnemyKind::TrollDiFango));
        assert!(!reaches(EnemyKind::GiaguaroDOmbra) && !reaches(EnemyKind::TrollDelleRadici));
    }

    #[test]
    fn a_boss_gets_worse_and_everybody_else_stays_as_it_is() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            assert_eq!(species.phases.len(), if kind.is_boss() { 2 } else { 0 }, "{kind:?}");
            assert!(
                species
                    .phases
                    .is_sorted_by(|a, b| a.below > b.below && a.haste <= b.haste),
                "{kind:?}"
            );
            for (helper, facile, medio, difficile) in species.phases.iter().flat_map(|phase| &phase.calls) {
                assert!(
                    !helper.is_boss() && facile <= medio && medio <= difficile && *difficile <= 3,
                    "{kind:?}"
                );
            }
            let latest = species.attacks.iter().map(|attack| attack.phase).max();
            assert_eq!(latest, Some(u8::from(kind.is_boss())), "{kind:?}");
            assert_eq!(species.roars > 0.0, kind.is_boss(), "{kind:?}");
            assert_eq!(species.patience > 0.0, species.stalks, "{kind:?}");
        }
    }

    #[test]
    fn a_boss_calls_for_help_as_its_entry_says() {
        use EnemyKind::{GiaguaroDOmbra as Jaguar, Mapinguari, RagnoTessitore as Spider};
        let helpers = |kind, phase, difficulty| species(kind).helpers(phase, difficulty).collect::<Vec<_>>();
        assert_eq!(helpers(Mapinguari, 1, Difficulty::Facile), [Spider]);
        assert_eq!(helpers(Mapinguari, 1, Difficulty::Difficile), [Spider; 3]);
        assert_eq!(helpers(Mapinguari, 2, Difficulty::Facile), []);
        assert_eq!(helpers(Mapinguari, 2, Difficulty::Medio), [Jaguar]);
        for kind in EnemyKind::ALL {
            // Nobody comes when the fight begins, and there is no phase after the last one.
            for phase in [0, species(*kind).phases.len() as u8 + 1] {
                assert_eq!(helpers(*kind, phase, Difficulty::Difficile), [], "{kind:?}");
            }
        }
    }

    #[test]
    fn whoever_rises_does_so_where_it_can_strike() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            let Comes::Rises { ring, lasts } = species.comes else {
                assert!(!species.is_rooted(), "{kind:?} would never get to the hero");
                continue;
            };
            assert!(
                ring.0 < ring.1 && lasts > 0.5,
                "{kind:?}: time to see it, and to step aside"
            );
            if species.is_rooted() {
                for apart in [ring.0, ring.1] {
                    let mut spans = species
                        .attacks
                        .iter()
                        .filter_map(|attack| species.span(attack, 0.0, false));
                    assert!(
                        spans.any(|(near, far)| (near..=far).contains(&apart)),
                        "{kind:?} does nothing {apart} m away"
                    );
                }
            }
        }
    }
}
