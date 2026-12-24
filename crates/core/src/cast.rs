//! Heroes, the people of the village, weapons, powers and enemies (plan 5.3 to 5.5).

use serde::{Deserialize, Serialize};

/// An enumeration with the list of its values and, for each, the stem of its translation keys, data entries and file names.
macro_rules! keyed {
    ($(#[$about:meta])* $name:ident { $($(#[$note:meta])* $value:ident = $key:literal),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$note])* $value),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$value),+];

            pub const fn key(self) -> &'static str {
                match self { $(Self::$value => $key),+ }
            }
        }
    };
}
pub(crate) use keyed;

keyed! {
    /// The four guardians. One of them is played per saved game.
    HeroId { Ambra = "ambra", Toro = "toro", Iara = "iara", Zeno = "zeno" }
}

keyed! {
    /// Every hero owns two weapons from the start and switches between them at any time.
    WeaponId {
        ArcoDiOssidiana = "arco_di_ossidiana",
        LameGemelle = "lame_gemelle",
        MartelloSismico = "martello_sismico",
        AsciaBipenne = "ascia_bipenne",
        BastoneDelleMaree = "bastone_delle_maree",
        FalceDiLuna = "falce_di_luna",
        GuantoVoltaico = "guanto_voltaico",
        BalestraARampino = "balestra_a_rampino",
    }
}

keyed! {
    /// The superpowers: Tab casts the first of a hero, Shift the second.
    PowerId {
        PioggiaDiSpine = "pioggia_di_spine",
        BalzoDelGiaguaro = "balzo_del_giaguaro",
        ScossaTellurica = "scossa_tellurica",
        CortecciaDiFerro = "corteccia_di_ferro",
        MareaCurativa = "marea_curativa",
        SpiritoDellAnaconda = "spirito_dell_anaconda",
        ImpulsoEmp = "impulso_emp",
        SciameDiLucciole = "sciame_di_lucciole",
    }
}

keyed! {
    Family { Mostro = "mostro", Robot = "robot", Troll = "troll" }
}

keyed! {
    /// Who lives in the village: the keeper of the seeds, and the guardians. The one that is played is not there.
    PersonId { Mirta = "mirta", Ambra = "ambra", Toro = "toro", Iara = "iara", Zeno = "zeno" }
}

keyed! {
    EnemyKind {
        RagnoTessitore = "ragno_tessitore",
        DroneSegatore = "drone_segatore",
        TrollDiFango = "troll_di_fango",
        GiaguaroDOmbra = "giaguaro_d_ombra",
        SentinellaTrivella = "sentinella_trivella",
        TrollDelleRadici = "troll_delle_radici",
        PiantaCarnivora = "pianta_carnivora",
        TorrettaLaser = "torretta_laser",
        TrollDiPietra = "troll_di_pietra",
        /// The lords of three zones. Nobody has to fight them.
        Mapinguari = "mapinguari",
        ColossoDisboscatore = "colosso_disboscatore",
        ReDellaFangaia = "re_della_fangaia",
    }
}

impl HeroId {
    pub const fn weapons(self) -> [WeaponId; 2] {
        match self {
            Self::Ambra => [WeaponId::ArcoDiOssidiana, WeaponId::LameGemelle],
            Self::Toro => [WeaponId::MartelloSismico, WeaponId::AsciaBipenne],
            Self::Iara => [WeaponId::BastoneDelleMaree, WeaponId::FalceDiLuna],
            Self::Zeno => [WeaponId::GuantoVoltaico, WeaponId::BalestraARampino],
        }
    }

    pub const fn powers(self) -> [PowerId; 2] {
        match self {
            Self::Ambra => [PowerId::PioggiaDiSpine, PowerId::BalzoDelGiaguaro],
            Self::Toro => [PowerId::ScossaTellurica, PowerId::CortecciaDiFerro],
            Self::Iara => [PowerId::MareaCurativa, PowerId::SpiritoDellAnaconda],
            Self::Zeno => [PowerId::ImpulsoEmp, PowerId::SciameDiLucciole],
        }
    }
}

impl From<HeroId> for PersonId {
    fn from(hero: HeroId) -> Self {
        match hero {
            HeroId::Ambra => Self::Ambra,
            HeroId::Toro => Self::Toro,
            HeroId::Iara => Self::Iara,
            HeroId::Zeno => Self::Zeno,
        }
    }
}

impl PersonId {
    /// The guardian that this person is, or `None` for somebody who only lives in the village.
    pub const fn hero(self) -> Option<HeroId> {
        match self {
            Self::Mirta => None,
            Self::Ambra => Some(HeroId::Ambra),
            Self::Toro => Some(HeroId::Toro),
            Self::Iara => Some(HeroId::Iara),
            Self::Zeno => Some(HeroId::Zeno),
        }
    }
}

impl EnemyKind {
    pub const fn family(self) -> Family {
        match self {
            Self::RagnoTessitore | Self::GiaguaroDOmbra | Self::PiantaCarnivora | Self::Mapinguari => Family::Mostro,
            Self::DroneSegatore | Self::SentinellaTrivella | Self::TorrettaLaser | Self::ColossoDisboscatore => {
                Family::Robot
            }
            Self::TrollDiFango | Self::TrollDelleRadici | Self::TrollDiPietra | Self::ReDellaFangaia => Family::Troll,
        }
    }

    /// The first of its family, from whom it borrows what it does not have yet: body, sounds.
    pub const fn elder(self) -> Self {
        match self.family() {
            Family::Mostro => Self::RagnoTessitore,
            Family::Robot => Self::DroneSegatore,
            Family::Troll => Self::TrollDiFango,
        }
    }

    /// Which of the lords it is, which is its bit in `Progress::bosses_defeated`. `None` for everybody else.
    pub const fn lord(self) -> Option<u8> {
        match self {
            Self::Mapinguari => Some(0),
            Self::ColossoDisboscatore => Some(1),
            Self::ReDellaFangaia => Some(2),
            _ => None,
        }
    }

    pub const fn is_boss(self) -> bool {
        self.lord().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_weapon_and_power_belongs_to_exactly_one_hero() {
        let weapons: BTreeSet<_> = HeroId::ALL.iter().flat_map(|hero| hero.weapons()).collect();
        let powers: BTreeSet<_> = HeroId::ALL.iter().flat_map(|hero| hero.powers()).collect();
        assert_eq!(weapons.len(), WeaponId::ALL.len());
        assert_eq!(powers.len(), PowerId::ALL.len());
        assert_eq!(WeaponId::ALL.len(), 2 * HeroId::ALL.len());
        assert_eq!(PowerId::ALL.len(), 2 * HeroId::ALL.len());
    }

    #[test]
    fn every_family_has_an_enemy() {
        let families: BTreeSet<_> = EnemyKind::ALL.iter().map(|kind| kind.family()).collect();
        assert_eq!(families.len(), Family::ALL.len());
    }

    #[test]
    fn every_family_has_a_lord() {
        let lords: Vec<_> = EnemyKind::ALL.iter().filter(|kind| kind.is_boss()).collect();
        assert!(lords.iter().map(|kind| kind.lord()).eq((0..3).map(Some)), "{lords:?}");
        let families: BTreeSet<_> = lords.iter().map(|kind| kind.family()).collect();
        assert_eq!(families.len(), Family::ALL.len());
    }

    #[test]
    fn every_guardian_is_a_person_of_the_village() {
        for hero in HeroId::ALL {
            let person = PersonId::from(*hero);
            assert_eq!((person.hero(), person.key()), (Some(*hero), hero.key()));
        }
        assert_eq!(PersonId::ALL.iter().filter(|person| person.hero().is_none()).count(), 1);
    }
}
