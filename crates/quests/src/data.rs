//! What `quests.ron` and `people.ron` in `assets/data` say. Names of texts and of quests are checked while they are read.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Deserializer};
use ts_core::{Family, PersonId};
use ts_i18n::Key;

use crate::talk::Villager;
use crate::{Lords, Quest};

/// The name of a text that exists.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Text(Key);

impl Text {
    pub fn name(self) -> &'static str {
        self.0.name()
    }
}

impl TryFrom<String> for Text {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        let key = Key::find(&name).ok_or_else(|| format!("assets/i18n/it has no text {name}"))?;
        Ok(Self(key))
    }
}

/// The name of a quest that exists.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Known(pub &'static Quest);

impl TryFrom<String> for Known {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        let quest = quests().iter().find(|quest| quest.name == name);
        quest.map(Self).ok_or_else(|| format!("quests.ron has no quest {name}"))
    }
}

pub fn text<'de, D: Deserializer<'de>>(from: D) -> Result<&'static str, D::Error> {
    Text::deserialize(from).map(Text::name)
}

pub fn text_if_any<'de, D: Deserializer<'de>>(from: D) -> Result<Option<&'static str>, D::Error> {
    Option::<Text>::deserialize(from).map(|text| text.map(Text::name))
}

pub fn texts<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<&'static str>, D::Error> {
    Vec::<Text>::deserialize(from).map(|texts| texts.into_iter().map(Text::name).collect())
}

/// Quests borrow their names from the text of the file, which is part of the program.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "'de: 'static"))]
struct Board {
    homes: BTreeMap<Family, Text>,
    lords: Lords,
    quests: Vec<Quest>,
}

static BOARD: LazyLock<Board> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/quests.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/quests.ron: {error}"))
});

static ARENAS: LazyLock<Vec<&'static str>> = LazyLock::new(|| lords().each.iter().map(|lord| lord.arena).collect());

static PEOPLE: LazyLock<Vec<Villager>> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/people.ron");
    let people: Vec<Villager> = ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/people.ron: {error}"));
    for who in PersonId::ALL {
        let always_talks = people.iter().any(|person| person.id == *who && person.always_talks());
        assert!(
            always_talks,
            "assets/data/people.ron: the last scene of {who:?} needs no conditions"
        );
    }
    people
});

/// Every quest except the main story, in the order in which lists show them.
pub fn quests() -> &'static [Quest] {
    &BOARD.quests
}

/// Everybody who can live in the village, also the guardian who is played ([`is_here`](crate::is_here)).
pub fn people() -> &'static [Villager] {
    &PEOPLE
}

/// The landmark around which this family comes most often.
pub fn home(family: Family) -> Option<&'static str> {
    BOARD.homes.get(&family).map(|home| home.name())
}

/// The lords of the zones, and what the forest says about them.
pub fn lords() -> &'static Lords {
    &BOARD.lords
}

/// Landmarks of the lords, by [`EnemyKind::lord`](ts_core::EnemyKind::lord).
pub fn arenas() -> &'static [&'static str] {
    &ARENAS
}
