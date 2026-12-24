//! Looks whether a weapon that is worn goes through anything: the body and its clothes, the weapon in hand, and on a vine the
//! other weapon that is worn there.

use std::collections::BTreeMap;

use ts_contracts::Deed;
use ts_core::HeroId;

use super::film::{Model, SCENES, Scene};

/// Every how many frames the bodies are looked at.
const EVERY: usize = 2;

/// What a worn weapon goes through while the hero moves.
fn faults(model: &Model, scene: Scene, held: u8) -> Vec<String> {
    let weapon = model.hero.weapons()[usize::from(held)];
    let mut faults = BTreeMap::new();
    let mut frame = 0;
    model.play(scene, held, |seconds, parts, moment| {
        frame += 1;
        if !usize::is_multiple_of(frame, EVERY) {
            return;
        }
        let corners = model.corners(parts);
        let is_rolling = moment.act.deed == Some(Deed::Dodge);
        for part in parts
            .weapons
            .iter()
            .filter(|part| part.home() == part.wear && part.glides == 0.0)
        {
            let worn = model.name(part.entity.index_u32() as usize);
            for through in model.through(part, &corners, parts) {
                // A body that rolls turns over within its loincloth, which hangs down as before, and so do the weapons on it.
                if !(is_rolling && through.starts_with("tail_")) {
                    let fault = format!(
                        "{:?}, {} with {weapon:?}: {worn} goes through {through}",
                        model.hero, scene.0
                    );
                    faults.entry(fault).or_insert(seconds);
                }
            }
        }
    });
    let faults = faults.into_iter();
    faults
        .map(|(fault, seconds)| format!("{fault} after {seconds:.2} s"))
        .collect()
}

fn check(hero: HeroId) {
    let model = Model::load(hero);
    let faults = SCENES
        .iter()
        .flat_map(|scene| [0, 1].map(|held| faults(&model, *scene, held)));
    let faults: Vec<String> = faults.flatten().collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn a_weapon_in_a_wrong_place_is_noticed() {
    let mut model = Model::load(HeroId::Toro);
    let swinging = SCENES.into_iter().find(|(name, ..)| *name == "swinging");
    let swinging = swinging.expect("he can swing");
    assert_eq!(faults(&model, swinging, 0), [""; 0]);
    let place = |model: &Model, name| model.nodes.iter().position(|node| node.name == name);
    let [hammer, axe] = ["wear_0_r", "wear_1_r"].map(|name| place(&model, name).expect("he wears both"));
    model.nodes[axe].place = model.nodes[hammer].place;
    let faults = faults(&model, swinging, 0);
    assert!(
        faults
            .iter()
            .any(|fault| fault.contains("weapon_1_r goes through weapon_0_r"))
    );
}

#[test]
fn nothing_goes_through_the_weapons_that_ambra_wears() {
    check(HeroId::Ambra);
}

#[test]
fn nothing_goes_through_the_weapons_that_toro_wears() {
    check(HeroId::Toro);
}

#[test]
fn nothing_goes_through_the_weapons_that_iara_wears() {
    check(HeroId::Iara);
}

#[test]
fn nothing_goes_through_the_weapons_that_zeno_wears() {
    check(HeroId::Zeno);
}
