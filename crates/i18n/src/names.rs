//! Names and descriptions of everything that `ts_core` counts up. The tests make sure that each of them has its texts.

use ts_core::{Difficulty, EnemyKind, HeroId, Language, PersonId, PowerId, Quality, WeaponId};

use crate::Key;

/// `member("arma", "falce_di_luna", "-uso")` is the text `arma-falce_di_luna-uso`.
fn member(family: &str, member: &str, part: &str) -> Key {
    let name = format!("{family}-{member}{part}");
    Key::find(&name).unwrap_or_else(|| panic!("assets/i18n/it/gioco.ftl has no {name}"))
}

pub fn hero(id: HeroId) -> Key {
    member("eroe", id.key(), "")
}

/// With its article: `la Cacciatrice`.
pub fn hero_role(id: HeroId) -> Key {
    member("eroe", id.key(), "-ruolo")
}

pub fn hero_story(id: HeroId) -> Key {
    member("eroe", id.key(), "-storia")
}

/// The guardians keep the names that they have as heroes.
pub fn person(id: PersonId) -> Key {
    id.hero().map_or_else(|| member("persona", id.key(), ""), hero)
}

/// With its article, as those of the heroes.
pub fn person_role(id: PersonId) -> Key {
    id.hero()
        .map_or_else(|| member("persona", id.key(), "-ruolo"), hero_role)
}

pub fn weapon(id: WeaponId) -> Key {
    member("arma", id.key(), "")
}

pub fn weapon_use(id: WeaponId) -> Key {
    member("arma", id.key(), "-uso")
}

pub fn power(id: PowerId) -> Key {
    member("potere", id.key(), "")
}

/// Its values are those of `assets/data/powers.ron`.
pub fn power_effect(id: PowerId) -> Key {
    member("potere", id.key(), "-effetto")
}

pub fn enemy(kind: EnemyKind) -> Key {
    member("nemico", kind.key(), "")
}

pub fn difficulty(difficulty: Difficulty) -> Key {
    member("difficolta", difficulty.key(), "")
}

pub fn difficulty_note(difficulty: Difficulty) -> Key {
    member("difficolta", difficulty.key(), "-nota")
}

pub fn quality(quality: Quality) -> Key {
    member("qualita", quality.key(), "")
}

/// Its own name for itself, in every language the same.
pub fn language(language: Language) -> Key {
    member("lingua", language.key(), "")
}

#[cfg(test)]
pub(crate) fn all() -> Vec<Key> {
    let heroes = HeroId::ALL
        .iter()
        .flat_map(|id| [hero(*id), hero_role(*id), hero_story(*id)]);
    let weapons = WeaponId::ALL.iter().flat_map(|id| [weapon(*id), weapon_use(*id)]);
    let powers = PowerId::ALL.iter().flat_map(|id| [power(*id), power_effect(*id)]);
    let enemies = EnemyKind::ALL.iter().map(|kind| enemy(*kind));
    let difficulties = Difficulty::ALL
        .iter()
        .flat_map(|level| [difficulty(*level), difficulty_note(*level)]);
    let qualities = Quality::ALL.iter().map(|level| quality(*level));
    let languages = Language::ALL.iter().map(|one| language(*one));
    let persons = PersonId::ALL.iter().flat_map(|id| [person(*id), person_role(*id)]);
    let all = heroes.chain(persons).chain(weapons).chain(powers).chain(enemies);
    all.chain(difficulties).chain(qualities).chain(languages).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;

    #[test]
    fn everybody_has_a_name_and_a_description() {
        for key in all() {
            assert!(text(key).chars().count() > 3, "{key:?}");
        }
        assert_eq!(text(hero(HeroId::Zeno)), "Zeno");
        assert_eq!(text(hero_role(HeroId::Zeno)), "l'Inventore");
        assert_eq!(text(power(PowerId::SpiritoDellAnaconda)), "Spirito dell'Anaconda");
    }
}
