//! The choice of the hero and of the difficulty. The middle stays free for the hero that turns in front of the camera.

use bevy::prelude::*;
use ts_core::{Difficulty, HeroId, PowerId, WeaponId};
use ts_i18n::{key, names, text};
use ts_rules::{full_energy, full_life};

use super::{Facts, Parent, Slide, column, effect, full, heading, hints, plate, row};
use crate::figure::Shown;
use crate::flow::Action;
use crate::items::{Item, Shine, hand};
use crate::look::{ENERGY, GOLD, IVORY, LIFE, MIST, NIGHT, Symbol, cap, keys, rim, strong, symbol, words};

/// Darkens both sides and leaves the middle bright.
fn sides(sheet: &mut Parent) {
    let gradient = LinearGradient::to_right(vec![
        ColorStop::new(NIGHT.with_alpha(0.97), percent(0)),
        ColorStop::new(NIGHT.with_alpha(0.90), percent(18)),
        ColorStop::new(NIGHT.with_alpha(0.62), percent(29)),
        ColorStop::new(NIGHT.with_alpha(0.0), percent(42)),
        ColorStop::new(NIGHT.with_alpha(0.0), percent(55)),
        ColorStop::new(NIGHT.with_alpha(0.62), percent(67)),
        ColorStop::new(NIGHT.with_alpha(0.90), percent(78)),
        ColorStop::new(NIGHT.with_alpha(0.97), percent(100)),
    ]);
    sheet.spawn((full(), BackgroundGradient::from(gradient), Pickable::IGNORE));
}

fn left() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(60),
        top: px(40),
        width: px(330),
        ..column(8.0)
    }
}

/// Something framed that can be chosen.
fn card(index: usize, action: Action, node: Node) -> impl Bundle {
    (
        Item { index, action },
        hand(),
        Shine {
            item: index,
            text: None,
            ground: Some([NIGHT.with_alpha(0.80), Color::srgba(0.17, 0.13, 0.055, 0.96)]),
            edge: Some([IVORY.with_alpha(0.16), GOLD]),
        },
        Node {
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(12)),
            ..node
        },
        BackgroundColor(NIGHT),
        BorderColor::all(IVORY),
    )
}

pub fn heroes(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    sides(sheet);
    sheet.spawn((left(), slide, Pickable::IGNORE)).with_children(|list| {
        heading(list, key!("eroi-titolo"));
        for (index, hero) in HeroId::ALL.iter().enumerate() {
            let node = Node {
                height: px(100),
                padding: UiRect::horizontal(px(18)),
                ..row(18.0)
            };
            list.spawn(card(index, Action::Choose(*hero), node))
                .with_children(|card| {
                    card.spawn((symbol(Symbol::Hero(*hero), 54.0, IVORY), Shine::text(index, MIST, GOLD)));
                    card.spawn((
                        column(1.0),
                        Pickable::IGNORE,
                        children![
                            (
                                strong(text(names::hero(*hero)), 26.0, IVORY),
                                Shine::text(index, IVORY, GOLD)
                            ),
                            words(text(names::hero_role(*hero)), 16.0, MIST),
                        ],
                    ));
                });
        }
    });
    about(sheet, facts.candidate.0);
    hints(sheet, Some(key!("aiuto-scegli")), Some(key!("aiuto-indietro")));
}

/// Everything about one hero, on the right.
fn about(sheet: &mut Parent, hero: HeroId) {
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(48),
        top: px(40),
        width: px(452),
        padding: UiRect::axes(px(24), px(18)),
        ..column(5.0)
    };
    sheet.spawn(plate(node)).with_children(|plate| {
        plate.spawn((
            Node {
                align_items: AlignItems::Baseline,
                column_gap: px(12),
                ..default()
            },
            Pickable::IGNORE,
            children![
                strong(text(names::hero(hero)), 34.0, GOLD),
                words(text(names::hero_role(hero)), 18.0, IVORY),
            ],
        ));
        plate.spawn(words(text(names::hero_story(hero)), 16.5, MIST));
        gauge(plate, key!("eroi-vita"), LIFE, full_life(hero, 1), |id| {
            full_life(id, 1)
        });
        gauge(plate, key!("eroi-energia"), ENERGY, full_energy(hero, 1), |id| {
            full_energy(id, 1)
        });
        plate.spawn(caption(key!("eroi-armi")));
        for (slot, weapon) in hero.weapons().into_iter().enumerate() {
            weapon_row(plate, slot as u8, weapon);
        }
        plate.spawn(caption(key!("eroi-superpoteri")));
        for (slot, power) in hero.powers().into_iter().enumerate() {
            power_row(plate, slot, power);
        }
    });
}

fn caption(title: ts_i18n::Key) -> impl Bundle {
    (
        strong(text(title), 17.0, GOLD),
        Node {
            margin: UiRect::top(px(7)),
            ..default()
        },
    )
}

/// A bar that compares this hero with the strongest one.
fn gauge(plate: &mut Parent, title: ts_i18n::Key, color: Color, value: f32, of: impl Fn(HeroId) -> f32) {
    let most = HeroId::ALL.iter().map(|id| of(*id)).fold(1.0, f32::max);
    let track = Node {
        flex_grow: 1.0,
        height: px(8),
        border_radius: BorderRadius::all(px(4)),
        ..default()
    };
    let bar = Node {
        width: percent(100.0 * value / most),
        height: percent(100),
        border_radius: BorderRadius::all(px(4)),
        ..default()
    };
    plate.spawn((
        row(12.0),
        Pickable::IGNORE,
        children![
            (
                words(text(title), 16.0, IVORY),
                Node {
                    width: px(64),
                    ..default()
                }
            ),
            (
                track,
                BackgroundColor(IVORY.with_alpha(0.12)),
                Pickable::IGNORE,
                children![(bar, BackgroundColor(color), Pickable::IGNORE)]
            ),
            (
                strong(value.to_string(), 16.0, IVORY),
                Node {
                    width: px(30),
                    ..default()
                }
            ),
        ],
    ));
}

fn weapon_row(plate: &mut Parent, slot: u8, weapon: WeaponId) {
    let node = Node {
        padding: UiRect::axes(px(8), px(4)),
        margin: UiRect::horizontal(px(-8)),
        border_radius: BorderRadius::all(px(8)),
        ..row(12.0)
    };
    let about = Node {
        flex_shrink: 1.0,
        ..column(0.0)
    };
    plate.spawn((
        Shown(slot),
        node,
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
        children![
            symbol(Symbol::Weapon(weapon), 36.0, GOLD),
            (
                about,
                Pickable::IGNORE,
                children![
                    strong(text(names::weapon(weapon)), 19.0, IVORY),
                    words(text(names::weapon_use(weapon)), 15.5, MIST),
                ]
            ),
        ],
    ));
}

fn power_row(plate: &mut Parent, slot: usize, power: PowerId) {
    let about = Node {
        flex_shrink: 1.0,
        ..column(0.0)
    };
    let node = Node {
        padding: UiRect::vertical(px(3)),
        ..row(12.0)
    };
    plate.spawn((
        node,
        Pickable::IGNORE,
        children![
            symbol(Symbol::Power(power), 36.0, GOLD),
            (
                about,
                Pickable::IGNORE,
                children![
                    (
                        row(10.0),
                        Pickable::IGNORE,
                        children![
                            strong(text(names::power(power)), 19.0, IVORY),
                            cap(keys::POWERS[slot], 11.0),
                        ]
                    ),
                    words(effect(power), 15.5, MIST),
                ]
            ),
        ],
    ));
}

pub fn trial(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    sides(sheet);
    let hero = facts.candidate.0;
    sheet.spawn((left(), slide, Pickable::IGNORE)).with_children(|list| {
        heading(list, key!("prova-titolo"));
        for (index, difficulty) in Difficulty::ALL.iter().enumerate() {
            let node = Node {
                padding: UiRect::axes(px(20), px(14)),
                ..column(4.0)
            };
            list.spawn(card(index, Action::Begin(*difficulty), node))
                .with_children(|card| {
                    card.spawn((
                        strong(text(names::difficulty(*difficulty)), 25.0, IVORY),
                        Shine::text(index, IVORY, GOLD),
                    ));
                    card.spawn(words(text(names::difficulty_note(*difficulty)), 15.5, MIST));
                });
        }
        list.spawn((words(text(key!("prova-nota")), 15.5, MIST), rim()));
    });
    about(sheet, hero);
    hints(sheet, Some(key!("aiuto-conferma")), Some(key!("aiuto-indietro")));
}
