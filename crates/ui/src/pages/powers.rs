//! The superpowers (plan 5.4), one hero at a time: what each of them does, and what its three ranks bring. All numbers are those of
//! `assets/data/powers.ron`, so whatever is balanced there stands here as well.

use bevy::prelude::*;
use ts_arsenal::{Power, Spell};
use ts_core::{Control, Difficulty, HeroId, PowerId};
use ts_i18n::{Key, Value, fill, key, names, text};
use ts_rules::{Blow, Origin, lost_life};

use super::{Facts, Parent, Slide, column, heading, hints, page, plate, row, shade, small_with, tabs};
use crate::fingers::list;
use crate::look::keyboard::cap_of;
use crate::look::{GOLD, IVORY, MIST, Symbol, strong, symbol, words};
use crate::options::Choice;
use crate::screen::Form;

/// The keys of the first and of the second superpower.
pub const CONTROLS: [Control; 2] = [Control::PotereUno, Control::PotereDue];

/// What a superpower does for a hero of this level.
pub fn effect(id: PowerId, level: u32) -> String {
    let percent = |share: f32| Value::from((share * 100.0).round());
    let values: Vec<(&'static str, Value)> = match ts_arsenal::power_at(id, level).form {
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

/// Everything about a superpower that a rank can make better.
fn measures(power: &Power) -> Vec<(Key, String)> {
    let metres = |length: f32| fill(key!("misura-metri"), &[("metri", length.into())]);
    let seconds = |time: f32| fill(key!("misura-secondi"), &[("secondi", time.into())]);
    let percent = |share: f32| fill(key!("misura-percento"), &[("parte", (share * 100.0).round().into())]);
    let mut all = match power.form {
        Spell::Rain {
            damage, radius, slowed, ..
        } => vec![
            (key!("grado-danni-ondata"), damage.to_string()),
            (key!("grado-raggio"), metres(radius)),
            (key!("grado-rallenta"), seconds(slowed)),
        ],
        Spell::Leap { length, .. } => vec![(key!("grado-lunghezza"), metres(length))],
        Spell::Wave {
            damage, radius, stun, ..
        } => vec![
            (key!("grado-danni"), damage.to_string()),
            (key!("grado-raggio"), metres(radius)),
            (key!("grado-stordisce"), seconds(stun)),
        ],
        Spell::Armour {
            seconds: time, radius, ..
        } => vec![
            (key!("grado-durata"), seconds(time)),
            (key!("grado-richiamo"), metres(radius)),
        ],
        Spell::Tide { share, seconds: time } => vec![
            (key!("grado-cura"), percent(share)),
            (key!("grado-durata"), seconds(time)),
        ],
        Spell::Surge {
            damage, length, width, ..
        } => vec![
            (key!("grado-danni"), damage.to_string()),
            (key!("grado-lunghezza"), metres(length)),
            (key!("grado-larghezza"), metres(width)),
        ],
        Spell::Pulse {
            damage,
            radius,
            robot_stun,
            ..
        } => vec![
            (key!("grado-danni"), damage.to_string()),
            (key!("grado-raggio"), metres(radius)),
            (key!("grado-blocco"), seconds(robot_stun)),
        ],
        Spell::Swarm {
            seconds: time, groups, ..
        } => vec![
            (key!("grado-sciami"), groups.to_string()),
            (key!("grado-durata"), seconds(time)),
        ],
    };
    all.push((key!("superpoteri-ricarica"), seconds(power.recharge)));
    all
}

/// The lines of the table: a name and its value at every rank. Whatever is the same at every rank stands in the sentence above, or nowhere.
/// Only the recharge is always there, because players compare it.
fn growth(id: PowerId) -> Vec<(Key, Vec<String>)> {
    let ranks: Vec<_> = ts_arsenal::ranks(id).iter().map(|rank| measures(&rank.power)).collect();
    let lines = ranks[0].iter().enumerate().map(|(line, (title, _))| {
        let values = ranks.iter().filter_map(|rank| rank.get(line));
        (*title, values.map(|(_, value)| value.clone()).collect::<Vec<_>>())
    });
    lines
        .filter(|(title, values)| {
            *title == key!("superpoteri-ricarica") || values.iter().any(|value| *value != values[0])
        })
        .collect()
}

pub fn powers(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    let hero = facts.part.hero;
    shade(sheet, 0.90);
    let heroes = |parent: &mut Parent| {
        let labels: Vec<_> = HeroId::ALL
            .iter()
            .map(|hero| (Some(Symbol::Hero(*hero)), names::hero(*hero)))
            .collect();
        let now = HeroId::ALL.iter().position(|one| *one == hero).unwrap_or(0);
        tabs(parent, form, Choice::Hero, &labels, now);
    };
    let cards = |page: &mut Parent| {
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(form.pick(18, 12)),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            for (power, control) in hero.powers().into_iter().zip(CONTROLS) {
                card(both, facts, hero, power, control);
            }
        });
    };
    if form.is_small {
        small_with(sheet, slide, key!("superpoteri-titolo"), heroes, |page| {
            list(page, &facts.rolled, column(0.0), cards);
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("superpoteri-titolo"));
        let place = Node {
            width: px(1120),
            align_items: AlignItems::Stretch,
            ..column(14.0)
        };
        page.spawn((place, Pickable::IGNORE)).with_children(|place| {
            heroes(place);
            cards(place);
        });
    });
    hints(sheet, form, Some(key!("aiuto-cambia")), Some(key!("aiuto-indietro")));
}

/// Everything about one superpower.
fn card(both: &mut Parent, facts: &Facts, hero: HeroId, power: PowerId, control: Control) {
    let form = *facts.form;
    let level = facts.level_of(hero);
    let ground = Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        padding: UiRect::axes(px(form.pick(26, 14)), px(form.pick(20, 10))),
        ..column(form.pick(14.0, 7.0))
    };
    both.spawn(plate(ground)).with_children(|card| {
        card.spawn((row(form.pick(18.0, 10.0)), Pickable::IGNORE))
            .with_children(|head| {
                head.spawn(symbol(Symbol::Power(power), form.pick(68.0, 42.0), GOLD));
                let about = Node {
                    flex_shrink: 1.0,
                    ..column(form.pick(3.0, 0.0))
                };
                head.spawn((about, Pickable::IGNORE)).with_children(|about| {
                    about.spawn((row(12.0), Pickable::IGNORE)).with_children(|line| {
                        line.spawn(strong(text(names::power(power)), form.pick(25.0, 19.0), IVORY));
                        if !form.is_touch {
                            line.spawn(cap_of(&facts.options.0, control, 13.0));
                        }
                    });
                    let energy = ts_arsenal::power(power).energy;
                    let costs = fill(key!("superpoteri-costo"), &[("energia", energy.into())]);
                    about.spawn(words(costs, form.pick(16.0, 14.5), MIST));
                });
            });
        // In larger letters one hero needs a third line. The others leave it free: a page in the middle of the screen must not jump from hero to
        // hero. This room is around the words and not on them, because the engine takes the least height of a text for its height.
        let room = Node {
            min_height: if form.is_small { auto() } else { px(facts.fits(41, 72)) },
            ..column(0.0)
        };
        let says = effect(power, level.unwrap_or(1));
        let says = words(says, form.pick(17.0, 15.0), IVORY);
        card.spawn((room, Pickable::IGNORE, children![says]));
        table(card, form, power, level);
    });
}

/// What the ranks bring, beside each other. That of the hero with whom the player plays is lit.
fn table(card: &mut Parent, form: Form, power: PowerId, level: Option<u32>) {
    let mine = level.map(|level| ts_arsenal::rank_at(power, level));
    let names = [key!("grado-uno"), key!("grado-due"), key!("grado-tre")];
    let head = (
        key!("superpoteri-grado"),
        names.map(|name| text(name).into_owned()).to_vec(),
    );
    let from = ts_arsenal::ranks(power).iter().map(|rank| rank.from.to_string());
    let from = (key!("superpoteri-livello"), from.collect());
    let lines = [head, from].into_iter().chain(growth(power));
    let [height, width, size] = form.pick([33.0, 88.0, 17.0], [25.0, 62.0, 15.0]);
    let table_node = Node {
        // The tables of both cards end at the same height.
        margin: UiRect::top(auto()),
        ..column(0.0)
    };
    card.spawn((table_node, Pickable::IGNORE)).with_children(|table| {
        for (index, (title, values)) in lines.enumerate() {
            let is_head = index == 0;
            let line = Node {
                min_height: px(height),
                border: UiRect::top(px(if is_head { 0 } else { 1 })),
                align_items: AlignItems::Stretch,
                ..default()
            };
            let edge = BorderColor::all(IVORY.with_alpha(0.12));
            table.spawn((line, edge, Pickable::IGNORE)).with_children(|line| {
                let about = Node {
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..row(0.0)
                };
                let color = if is_head { GOLD } else { MIST };
                line.spawn((
                    about,
                    Pickable::IGNORE,
                    children![words(text(title), size - 1.0, color)],
                ));
                for (rank, value) in (1..).zip(values) {
                    let is_mine = mine == Some(rank);
                    let cell = Node {
                        width: px(width),
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        ..row(0.0)
                    };
                    let ground = if is_mine { GOLD.with_alpha(0.12) } else { Color::NONE };
                    let color = if is_mine || is_head { GOLD } else { IVORY };
                    line.spawn((
                        cell,
                        BackgroundColor(ground),
                        Pickable::IGNORE,
                        children![strong(value, size, color)],
                    ));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_tells_its_numbers() {
        for id in PowerId::ALL {
            for level in [1, 5, 10] {
                let effect = effect(*id, level);
                assert!(!effect.contains(['{', '$']), "{effect}");
            }
        }
        assert!(effect(PowerId::CortecciaDiFerro, 1).contains("60%"));
        assert!(effect(PowerId::ScossaTellurica, 1).contains("1,5\u{a0}s"));
        assert!(
            effect(PowerId::ScossaTellurica, 5).contains("1,8\u{a0}s"),
            "the second rank"
        );
    }

    /// Every rank brings something that the player can read, and nothing else fills the table.
    #[test]
    fn the_table_shows_what_every_rank_brings() {
        for id in PowerId::ALL {
            let lines = growth(*id);
            assert!((2..=4).contains(&lines.len()), "{id:?} has {} lines", lines.len());
            for (_, values) in &lines {
                assert_eq!(values.len(), 3, "{id:?}");
                assert!(!values.concat().contains(['{', '$']), "{values:?}");
            }
            for rank in 1..3 {
                let brings = lines.iter().any(|(_, values)| values[rank] != values[rank - 1]);
                assert!(brings, "rank {} of {id:?} looks like the one before", rank + 1);
            }
        }
    }

    /// The guide has the same list as the game. `tests::tongue` runs this in every language.
    #[test]
    fn the_guide_lists_every_superpower() {
        let guide = crate::tests::guide();
        let settings = ts_core::Settings::default();
        for hero in HeroId::ALL {
            for (control, id) in CONTROLS.into_iter().zip(hero.powers()) {
                let data = ts_arsenal::power(id);
                let line = format!(
                    "| {} | {} | **{}** | {} | {} | {} s |",
                    text(names::hero(*hero)),
                    crate::look::keyboard::label(&settings, control),
                    text(names::power(id)),
                    effect(id, 1).replace('\u{a0}', " "),
                    data.energy,
                    data.recharge,
                );
                assert!(guide.contains(&line), "the guide has no line\n{line}");
            }
        }
    }
}
