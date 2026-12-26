//! Pages that are only read: superpowers, controls, credits.

use bevy::prelude::*;
use ts_arsenal::Spell;
use ts_core::{Difficulty, HeroId, PowerId};
use ts_i18n::{Key, Value, fill, key, names, text};
use ts_rules::{Blow, Origin, lost_life};

use super::{Facts, Parent, Slide, column, heading, hints, page, plate, row, shade, small};
use crate::fingers::list;
use crate::look::{GOLD, IVORY, MIST, NIGHT, Symbol, cap, keys, strong, symbol, words};
use crate::screen::Form;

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

/// Widths of the columns of the table: hero, key, name, effect, energy, recharge. For fingers there is no key.
const COLUMNS: [f32; 6] = [170.0, 92.0, 262.0, 446.0, 80.0, 80.0];
const NARROW: [f32; 6] = [106.0, 0.0, 212.0, 0.0, 66.0, 72.0];
const EFFECT: usize = 3;

/// On a phone the effect takes what the others leave.
fn cell(form: Form, index: usize) -> Node {
    if form.is_small && index == EFFECT {
        return Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            padding: UiRect::right(px(16)),
            ..row(0.0)
        };
    }
    Node {
        width: px(form.pick(COLUMNS, NARROW)[index]),
        flex_shrink: 0.0,
        ..row(form.pick(12.0, 8.0))
    }
}

/// The list of superpowers that the player asked for (plan 5.4).
pub fn powers(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    shade(sheet, 0.90);
    let mine = facts.running().map(|game| game.hero);
    let ground = Node {
        padding: UiRect::axes(px(16), px(8)),
        ..column(0.0)
    };
    let table = |table: &mut Parent| {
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
                let mut cell = head.spawn((cell(form, index), Pickable::IGNORE));
                if !(form.is_touch && index == 1) {
                    cell.with_child(strong(text(title), 15.0, GOLD));
                }
            }
        });
        for hero in HeroId::ALL {
            for (slot, power) in hero.powers().into_iter().enumerate() {
                power_line(table, form, *hero, slot, power, mine == Some(*hero));
            }
        }
    };
    if form.is_small {
        small(sheet, slide, key!("superpoteri-titolo"), |page| {
            list(page, &facts.rolled, column(0.0), |list| {
                list.spawn(plate(ground)).with_children(table);
            });
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("superpoteri-titolo"));
        page.spawn(plate(ground)).with_children(table);
    });
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
}

fn power_line(table: &mut Parent, form: Form, hero: HeroId, slot: usize, power: PowerId, is_mine: bool) {
    let cell = |index: usize| cell(form, index);
    let data = ts_arsenal::power(power);
    let line = Node {
        min_height: px(61),
        padding: UiRect::vertical(px(form.pick(0, 5))),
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
                    cell.spawn(symbol(Symbol::Hero(hero), form.pick(34.0, 28.0), IVORY));
                    cell.spawn(strong(text(names::hero(hero)), form.pick(20.0, 18.0), IVORY));
                }
            });
            let mut on_key = line.spawn((cell(1), Pickable::IGNORE));
            if !form.is_touch {
                on_key.with_child(cap(keys::POWERS[slot], 14.0));
            }
            line.spawn((
                cell(2),
                Pickable::IGNORE,
                children![
                    symbol(Symbol::Power(power), form.pick(36.0, 32.0), GOLD),
                    strong(text(names::power(power)), form.pick(18.0, 17.0), IVORY),
                ],
            ));
            line.spawn((
                cell(EFFECT),
                Pickable::IGNORE,
                children![(
                    words(effect(power), 15.0, MIST),
                    Node {
                        max_width: form.pick(px(COLUMNS[EFFECT] - 26.0), auto()),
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

/// What fingers do while the game runs: on the left where they touch the forest, on the right the buttons.
pub fn gestures(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    let game = facts.running();
    shade(sheet, 0.90);
    let hero = game.map_or(HeroId::ALL[0], |game| game.hero);
    let [one, two] = hero.powers().map(Symbol::Power);
    let forest: [(Sign, Key); 6] = [
        (Sign::Stick, key!("tocco-corri")),
        (Sign::Finger, key!("tocco-terreno")),
        (Sign::Finger, key!("tocco-liana")),
        (Sign::Finger, key!("tocco-nemico")),
        (Sign::Drag, key!("tocco-visuale")),
        (Sign::Pinch, key!("tocco-zoom")),
    ];
    let glass: [(Sign, Key); 6] = [
        (Sign::Button(Symbol::Weapon(hero.weapons()[0])), key!("tocco-azione")),
        (Sign::Pair([one, two]), key!("tocco-poteri")),
        (Sign::Button(Symbol::Dodge), key!("tocco-schiva")),
        (Sign::Button(Symbol::Weapon(hero.weapons()[1])), key!("tocco-armi")),
        (Sign::Button(Symbol::Flask), key!("tocco-linfa")),
        (Sign::Pair([Symbol::Map, Symbol::Sheet]), key!("tocco-pagine")),
    ];
    let halves = |page: &mut Parent| {
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(form.pick(20, 12)),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            for rows in [&forest, &glass] {
                both.spawn(plate(Node {
                    width: form.pick(px(560), auto()),
                    flex_grow: form.pick(0.0, 1.0),
                    flex_basis: form.pick(auto(), px(0)),
                    padding: UiRect::axes(px(form.pick(20, 14)), px(10)),
                    ..column(0.0)
                }))
                .with_children(|half| {
                    for (sign, about) in rows {
                        gesture(half, form, *sign, *about);
                    }
                });
            }
        });
    };
    if form.is_small {
        small(sheet, slide, key!("comandi-titolo"), |page| {
            list(page, &facts.rolled, column(0.0), halves);
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("comandi-titolo"));
        halves(page);
    });
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
}

/// A small drawing of what a finger does or of what it touches.
#[derive(Clone, Copy)]
enum Sign {
    /// The thumb that has pushed the stick
    Stick,
    Finger,
    /// A finger, and arrows to both sides
    Drag,
    /// Two fingers that move apart
    Pinch,
    /// One of the round buttons of the display
    Button(Symbol),
    Pair([Symbol; 2]),
}

/// A round spot with a rim: a fingertip, a ring, or a button.
fn disc(parent: &mut Parent, size: f32, ground: Color, edge: Color, inside: Option<Symbol>) {
    let node = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(1.5)),
        border_radius: BorderRadius::all(percent(50)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let mut disc = parent.spawn((node, BackgroundColor(ground), BorderColor::all(edge), Pickable::IGNORE));
    if let Some(inside) = inside {
        disc.with_child(symbol(inside, 0.62 * size, GOLD));
    }
}

fn gesture(half: &mut Parent, form: Form, sign: Sign, about: Key) {
    let line = Node {
        min_height: px(form.pick(66, 62)),
        ..row(14.0)
    };
    let tip = |parent: &mut Parent| disc(parent, 24.0, IVORY.with_alpha(0.75), IVORY, None);
    let arrow = |parent: &mut Parent, degrees: f32| {
        let turned = UiTransform::from_rotation(Rot2::degrees(degrees));
        parent.spawn((symbol(Symbol::Chevron, 15.0, GOLD), turned));
    };
    half.spawn((line, Pickable::IGNORE)).with_children(|line| {
        let place = Node {
            width: px(92),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            ..row(5.0)
        };
        line.spawn((place, Pickable::IGNORE)).with_children(|place| match sign {
            Sign::Stick => {
                let ring = Node {
                    width: px(50),
                    height: px(50),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(percent(50)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                };
                place
                    .spawn((ring, BorderColor::all(IVORY.with_alpha(0.5)), Pickable::IGNORE))
                    .with_children(tip);
            }
            Sign::Finger => {
                let ring = Node {
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(percent(50)),
                    padding: UiRect::all(px(5)),
                    ..default()
                };
                place
                    .spawn((ring, BorderColor::all(GOLD.with_alpha(0.7)), Pickable::IGNORE))
                    .with_children(tip);
            }
            Sign::Drag => {
                arrow(place, 180.0);
                tip(place);
                arrow(place, 0.0);
            }
            Sign::Pinch => {
                arrow(place, 180.0);
                tip(place);
                tip(place);
                arrow(place, 0.0);
            }
            Sign::Button(inside) => disc(place, 48.0, NIGHT, IVORY.with_alpha(0.4), Some(inside)),
            Sign::Pair(both) => {
                for inside in both {
                    disc(place, 42.0, NIGHT, IVORY.with_alpha(0.4), Some(inside));
                }
            }
        });
        let about_node = Node {
            flex_shrink: 1.0,
            ..default()
        };
        line.spawn((words(text(about), form.pick(17.0, 16.0), IVORY), about_node));
    });
}

pub fn controls(sheet: &mut Parent, slide: Slide, form: Form) {
    shade(sheet, 0.90);
    let pointer: [(&[Key], Key); 8] = [
        (&[keys::CLICK], key!("comando-corri")),
        (&[keys::CLICK], key!("comando-bersaglio")),
        (&[keys::CLICK], key!("comando-salta")),
        (&[keys::CLICK], key!("comando-scala")),
        (&[keys::CLICK], key!("comando-persona")),
        (&[key!("comandi-clic-destro")], key!("comando-schiva")),
        (&[keys::DRAG], key!("comando-visuale")),
        (&[key!("comandi-rotella")], key!("comando-zoom")),
    ];
    let board: [(&[Key], Key); 10] = [
        (&[keys::ENTER], key!("comando-azione")),
        (&[keys::TAB, key!("tasto-q")], key!("comando-potere-uno")),
        (&[keys::SHIFT, key!("tasto-e")], key!("comando-potere-due")),
        (&[keys::ONE, keys::TWO], key!("comando-armi")),
        (&[keys::SPACE], key!("comando-schiva")),
        (&[key!("tasto-h")], key!("comando-linfa")),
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
        (&[key!("tasto-m"), key!("tasto-c")], key!("comando-mappa")),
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
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
}

fn command(half: &mut Parent, width: f32, caps: &[Key], about: Key) {
    let line = Node {
        min_height: px(52),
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

pub fn credits(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    shade(sheet, 0.90);
    let thanks = [
        (key!("riconoscimenti-gioco"), key!("riconoscimenti-gioco-testo")),
        (key!("riconoscimenti-motore"), key!("riconoscimenti-motore-testo")),
        (key!("riconoscimenti-superfici"), key!("riconoscimenti-superfici-testo")),
        (key!("riconoscimenti-corpi"), key!("riconoscimenti-corpi-testo")),
        (key!("riconoscimenti-lettere"), key!("riconoscimenti-lettere-testo")),
    ];
    let ground = Node {
        width: form.pick(px(820), percent(100)),
        padding: UiRect::axes(px(form.pick(40, 24)), px(form.pick(26, 18))),
        align_items: AlignItems::Center,
        ..column(17.0)
    };
    let names = |list: &mut Parent| {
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
    };
    if form.is_small {
        small(sheet, slide, key!("riconoscimenti-titolo"), |page| {
            list(page, &facts.rolled, column(0.0), |list| {
                list.spawn(plate(ground)).with_children(names);
            });
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("riconoscimenti-titolo"));
        page.spawn(plate(ground)).with_children(names);
    });
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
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
