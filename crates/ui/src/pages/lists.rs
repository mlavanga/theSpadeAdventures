//! Pages that are only read: superpowers, controls, credits.

use bevy::prelude::*;
use ts_arsenal::Spell;
use ts_core::{Difficulty, HeroId, PowerId};
use ts_i18n::{Key, Value, fill, key, names, text};
use ts_rules::{Blow, Origin, lost_life};

use super::{Facts, Parent, Slide, column, heading, hints, plate, row, shade};
use crate::look::{GOLD, IVORY, MIST, Symbol, cap, keys, strong, symbol, words};

/// What a superpower does, with the numbers of `assets/data/powers.ron`.
pub fn effect(id: PowerId) -> String {
    let percent = |share: f32| Value::from((share * 100.0).round());
    let values: Vec<(&'static str, Value)> = match ts_arsenal::power(id).form {
        Spell::Rain { radius, .. } => vec![("raggio", radius.into())],
        Spell::Leap { length, .. } | Spell::Surge { length, .. } => vec![("lunghezza", length.into())],
        Spell::Wave { radius, stun, .. } => vec![("raggio", radius.into()), ("stordimento", stun.into())],
        Spell::Armour { seconds, .. } => vec![("durata", seconds.into()), ("riparo", percent(cover()))],
        Spell::Tide { share, seconds } => vec![("cura", percent(share)), ("durata", seconds.into())],
        Spell::Pulse { radius, robot_stun, .. } => vec![("raggio", radius.into()), ("blocco", robot_stun.into())],
        Spell::Swarm { seconds, .. } => vec![("durata", seconds.into())],
    };
    fill(names::power_effect(id), &values)
}

/// Share of the damage that does not reach a guarded hero.
fn cover() -> f32 {
    let lost = |is_guarded| {
        let blow = Blow {
            origin: Origin::Enemy,
            damage: 100.0,
            is_critical: false,
            is_exposed: false,
            is_guarded,
        };
        lost_life(&blow, Difficulty::Medio)
    };
    1.0 - lost(true) / lost(false)
}

fn page() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(60),
        right: px(60),
        top: px(0),
        // The hints stay free.
        bottom: px(64),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..column(4.0)
    }
}

/// Widths of the columns of the table: hero, key, name, effect, energy, recharge.
const COLUMNS: [f32; 6] = [170.0, 92.0, 262.0, 446.0, 80.0, 80.0];

fn cell(index: usize) -> Node {
    Node {
        width: px(COLUMNS[index]),
        flex_shrink: 0.0,
        ..row(12.0)
    }
}

/// The list of superpowers that the player asked for (plan 5.4).
pub fn powers(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    shade(sheet, 0.90);
    let mine = facts.running().map(|game| game.hero);
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("superpoteri-titolo"));
        page.spawn(plate(Node {
            padding: UiRect::axes(px(16), px(8)),
            ..column(0.0)
        }))
        .with_children(|table| {
            let titles = [
                key!("superpoteri-eroe"),
                key!("superpoteri-tasto"),
                key!("superpoteri-nome"),
                key!("superpoteri-effetto"),
                key!("superpoteri-energia"),
                key!("superpoteri-ricarica"),
            ];
            table.spawn((row(0.0), Pickable::IGNORE)).with_children(|head| {
                for (index, title) in titles.into_iter().enumerate() {
                    head.spawn((
                        cell(index),
                        Pickable::IGNORE,
                        children![strong(text(title), 15.0, GOLD)],
                    ));
                }
            });
            for hero in HeroId::ALL {
                for (slot, power) in hero.powers().into_iter().enumerate() {
                    power_line(table, *hero, slot, power, mine == Some(*hero));
                }
            }
        });
    });
    hints(sheet, None, Some(key!("aiuto-indietro")));
}

fn power_line(table: &mut Parent, hero: HeroId, slot: usize, power: PowerId, is_mine: bool) {
    let data = ts_arsenal::power(power);
    let line = Node {
        height: px(61),
        // A thin line above each hero.
        border: UiRect::top(px(if slot == 0 { 1 } else { 0 })),
        ..row(0.0)
    };
    let ground = if is_mine { GOLD.with_alpha(0.10) } else { Color::NONE };
    let edge = BorderColor::all(IVORY.with_alpha(0.16));
    table
        .spawn((line, BackgroundColor(ground), edge, Pickable::IGNORE))
        .with_children(|line| {
            line.spawn((cell(0), Pickable::IGNORE)).with_children(|cell| {
                if slot == 0 {
                    cell.spawn(symbol(Symbol::Hero(hero), 34.0, IVORY));
                    cell.spawn(strong(text(names::hero(hero)), 20.0, IVORY));
                }
            });
            line.spawn((cell(1), Pickable::IGNORE, children![cap(keys::POWERS[slot], 14.0)]));
            line.spawn((
                cell(2),
                Pickable::IGNORE,
                children![
                    symbol(Symbol::Power(power), 36.0, GOLD),
                    strong(text(names::power(power)), 18.0, IVORY),
                ],
            ));
            line.spawn((
                cell(3),
                Pickable::IGNORE,
                children![(
                    words(effect(power), 15.0, MIST),
                    Node {
                        max_width: px(COLUMNS[3] - 26.0),
                        ..default()
                    }
                )],
            ));
            line.spawn((
                cell(4),
                Pickable::IGNORE,
                children![strong(data.energy.to_string(), 18.0, IVORY)],
            ));
            let recharge = fill(key!("misura-secondi"), &[("secondi", data.recharge.into())]);
            line.spawn((cell(5), Pickable::IGNORE, children![strong(recharge, 18.0, IVORY)]));
        });
}

pub fn controls(sheet: &mut Parent, slide: Slide) {
    shade(sheet, 0.90);
    let pointer: [(&[Key], Key); 7] = [
        (&[keys::CLICK], key!("comando-corri")),
        (&[keys::CLICK], key!("comando-bersaglio")),
        (&[keys::CLICK], key!("comando-salta")),
        (&[keys::CLICK], key!("comando-scala")),
        (&[key!("comandi-clic-destro")], key!("comando-schiva")),
        (&[keys::DRAG], key!("comando-visuale")),
        (&[key!("comandi-rotella")], key!("comando-zoom")),
    ];
    let board: [(&[Key], Key); 8] = [
        (&[keys::ENTER], key!("comando-azione")),
        (&[keys::TAB, key!("tasto-q")], key!("comando-potere-uno")),
        (&[keys::SHIFT, key!("tasto-e")], key!("comando-potere-due")),
        (&[keys::ONE, keys::TWO], key!("comando-armi")),
        (&[keys::SPACE], key!("comando-schiva")),
        (
            &[
                key!("tasto-w"),
                key!("tasto-a"),
                key!("tasto-s"),
                key!("tasto-d"),
                key!("comandi-frecce"),
            ],
            key!("comando-muovi"),
        ),
        (&[keys::ESCAPE, key!("tasto-p")], key!("comando-pausa")),
        (&[key!("tasto-f")], key!("comando-schermo")),
    ];
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("comandi-titolo"));
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(20),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            for (width, rows) in [(164.0, &pointer[..]), (200.0, &board[..])] {
                both.spawn(plate(Node {
                    width: px(560),
                    padding: UiRect::axes(px(20), px(12)),
                    ..column(0.0)
                }))
                .with_children(|half| {
                    for (caps, about) in rows {
                        command(half, width, caps, *about);
                    }
                });
            }
        });
    });
    hints(sheet, None, Some(key!("aiuto-indietro")));
}

fn command(half: &mut Parent, width: f32, caps: &[Key], about: Key) {
    let line = Node {
        min_height: px(62),
        ..row(14.0)
    };
    half.spawn((line, Pickable::IGNORE)).with_children(|line| {
        let place = Node {
            width: px(width),
            flex_shrink: 0.0,
            ..row(5.0)
        };
        line.spawn((place, Pickable::IGNORE)).with_children(|place| {
            for label in caps {
                place.spawn(cap(*label, 14.0));
            }
        });
        line.spawn((
            words(text(about), 17.0, IVORY),
            Node {
                flex_shrink: 1.0,
                ..default()
            },
        ));
    });
}

pub fn credits(sheet: &mut Parent, slide: Slide) {
    shade(sheet, 0.90);
    let thanks = [
        (key!("riconoscimenti-gioco"), key!("riconoscimenti-gioco-testo")),
        (key!("riconoscimenti-motore"), key!("riconoscimenti-motore-testo")),
        (key!("riconoscimenti-superfici"), key!("riconoscimenti-superfici-testo")),
        (key!("riconoscimenti-corpi"), key!("riconoscimenti-corpi-testo")),
        (key!("riconoscimenti-lettere"), key!("riconoscimenti-lettere-testo")),
    ];
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("riconoscimenti-titolo"));
        page.spawn(plate(Node {
            width: px(820),
            padding: UiRect::axes(px(40), px(26)),
            align_items: AlignItems::Center,
            ..column(17.0)
        }))
        .with_children(|list| {
            for (title, about) in thanks {
                list.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        ..column(4.0)
                    },
                    Pickable::IGNORE,
                    children![
                        strong(text(title), 21.0, GOLD),
                        (words(text(about), 18.0, IVORY), TextLayout::justify(Justify::Center)),
                    ],
                ));
            }
            list.spawn(symbol(Symbol::Emblem, 54.0, GOLD));
            list.spawn(words(text(key!("riconoscimenti-grazie")), 18.0, MIST));
        });
    });
    hints(sheet, None, Some(key!("aiuto-indietro")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_tells_its_numbers() {
        for id in PowerId::ALL {
            let effect = effect(*id);
            assert!(!effect.contains(['{', '$']), "{effect}");
        }
        assert!(effect(PowerId::CortecciaDiFerro).contains("60%"));
        assert!(effect(PowerId::ScossaTellurica).contains("1,5\u{a0}s"));
    }

    /// The guide has the same list as the game.
    #[test]
    fn the_guide_lists_every_superpower() {
        let guide = include_str!("../../../../GUIDA.md");
        for hero in HeroId::ALL {
            for (slot, id) in hero.powers().into_iter().enumerate() {
                let data = ts_arsenal::power(id);
                let line = format!(
                    "| {} | {} | **{}** | {} | {} | {} s |",
                    text(names::hero(*hero)),
                    text(keys::POWERS[slot]),
                    text(names::power(id)),
                    effect(id).replace('\u{a0}', " "),
                    data.energy,
                    data.recharge,
                );
                assert!(guide.contains(&line), "GUIDA.md has no line\n{line}");
            }
        }
    }
}
