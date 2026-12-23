//! Heroes, weapons, powers and enemies (plan 5.3 to 5.5).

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
    EnemyKind {
        RagnoTessitore = "ragno_tessitore",
        DroneSegatore = "drone_segatore",
        TrollDiFango = "troll_di_fango",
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

impl EnemyKind {
    pub const fn family(self) -> Family {
        match self {
            Self::RagnoTessitore => Family::Mostro,
            Self::DroneSegatore => Family::Robot,
            Self::TrollDiFango => Family::Troll,
        }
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
}
