//! The choice of the hero and of the difficulty. The middle stays free for the hero that turns in front of the camera.

use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use ts_core::{Difficulty, HeroId, PowerId, WeaponId};
use ts_i18n::{key, names, text};
use ts_rules::{full_energy, full_life};

use super::{
    ENDS, Facts, Parent, Slide, bar, caption, column, effect, full, heading, hints, named, plate, row, side_shade,
    skill, small, weapon_use,
};
use crate::figure::Shown;
use crate::fingers::{Rolled, Soft, list};
use crate::flow::Action;
use crate::items::{Item, Press, Shine, hand};
use crate::look::{self, Dark, ENERGY, GOLD, IVORY, LIFE, MIST, NIGHT, Symbol, keys, rim, strong, symbol, words};
use crate::screen::Form;

/// Darkens both sides and leaves the middle bright.
fn sides(sheet: &mut Parent) {
    side_shade(sheet, Dark::Left, 0.96, 44.0);
    side_shade(sheet, Dark::Right, 0.96, 48.0);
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

/// The four of them below each other. The first tap brings one of them, the second one or the button chooses him.
fn cards(list: &mut Parent, form: Form) {
    let [height, edge, size] = form.pick([100.0, 18.0, 54.0], [74.0, 14.0, 42.0]);
    for (index, hero) in HeroId::ALL.iter().enumerate() {
        let node = Node {
            height: px(height),
            padding: UiRect::horizontal(px(edge)),
            ..row(edge)
        };
        list.spawn(card(index, Action::Choose(*hero), node))
            .with_children(|card| {
                card.spawn((symbol(Symbol::Hero(*hero), size, IVORY), Shine::text(index, MIST, GOLD)));
                card.spawn((
                    column(form.pick(1.0, 0.0)),
                    Pickable::IGNORE,
                    children![
                        (
                            strong(text(names::hero(*hero)), form.pick(26.0, 22.0), IVORY),
                            Shine::text(index, IVORY, GOLD)
                        ),
                        words(text(names::hero_role(*hero)), form.pick(16.0, 14.5), MIST),
                    ],
                ));
            });
    }
}

pub fn heroes(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    let hero = facts.candidate.0;
    sides(sheet);
    if form.is_small {
        small(sheet, slide, key!("eroi-titolo"), |page| {
            let left = Node {
                width: px(256),
                ..column(6.0)
            };
            page.spawn((left, Pickable::IGNORE))
                .with_children(|list| cards(list, form));
        });
        about_on_a_phone(sheet, &facts.rolled, form, hero);
        return;
    }
    sheet.spawn((left(), slide, Pickable::IGNORE)).with_children(|list| {
        heading(list, key!("eroi-titolo"));
        cards(list, form);
    });
    let mut plate = about(sheet, form, hero);
    if form.is_touch {
        plate.with_children(|plate| choose(plate, form, hero));
    }
    hints(sheet, form, Some(key!("aiuto-scegli")), Some(key!("aiuto-indietro")));
}

/// Goes on with the hero who can be seen.
fn choose(parent: &mut Parent, form: Form, hero: HeroId) {
    let node = Node {
        height: px(form.finger()),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(12)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        margin: UiRect::top(px(form.pick(8, 0))),
        ..default()
    };
    parent.spawn((
        Press(Action::Choose(hero)),
        Soft,
        node,
        BorderColor::all(GOLD),
        children![strong(text(key!("aiuto-scegli")), 21.0, GOLD)],
    ));
}

/// What there is to say about a hero scrolls, and the button that chooses him stays below it.
fn about_on_a_phone(sheet: &mut Parent, rolled: &Rolled, form: Form, hero: HeroId) {
    let place = Node {
        position_type: PositionType::Absolute,
        right: px(ENDS),
        top: px(10),
        bottom: px(12),
        width: px(344),
        ..column(8.0)
    };
    sheet.spawn((place, Pickable::IGNORE)).with_children(|place| {
        let ground = Node {
            flex_shrink: 1.0,
            flex_grow: 1.0,
            min_height: px(0),
            padding: UiRect::axes(px(16), px(8)),
            ..column(0.0)
        };
        place.spawn(plate(ground)).with_children(|plate| {
            list(plate, rolled, column(5.0), |plate| story(plate, form, hero));
        });
        choose(place, form, hero);
    });
}

/// Everything about one hero, on the right.
fn about<'a>(sheet: &'a mut Parent, form: Form, hero: HeroId) -> EntityCommands<'a> {
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(48),
        top: px(40),
        width: px(452),
        padding: UiRect::axes(px(24), px(18)),
        ..column(5.0)
    };
    let mut ground = sheet.spawn(plate(node));
    ground.with_children(|plate| story(plate, form, hero));
    ground
}

fn story(plate: &mut Parent, form: Form, hero: HeroId) {
    let sizes = form.pick([34.0, 18.0], [27.0, 15.5]);
    named(plate, [names::hero(hero), names::hero_role(hero)], sizes, IVORY);
    plate.spawn(words(text(names::hero_story(hero)), form.pick(16.5, 15.5), MIST));
    gauge(plate, key!("eroi-vita"), LIFE, full_life(hero, 1), |id| {
        full_life(id, 1)
    });
    gauge(plate, key!("eroi-energia"), ENERGY, full_energy(hero, 1), |id| {
        full_energy(id, 1)
    });
    plate.spawn(caption(key!("eroi-armi")));
    for (slot, weapon) in hero.weapons().into_iter().enumerate() {
        weapon_row(plate, form, slot as u8, weapon);
    }
    plate.spawn(caption(key!("eroi-superpoteri")));
    for (slot, power) in hero.powers().into_iter().enumerate() {
        power_row(plate, form, slot, power);
    }
}

/// A bar that compares this hero with the strongest one.
fn gauge(plate: &mut Parent, title: ts_i18n::Key, color: Color, value: f32, of: impl Fn(HeroId) -> f32) {
    let most = HeroId::ALL.iter().map(|id| of(*id)).fold(1.0, f32::max);
    bar(plate, title, color, value / most, value.to_string(), [64.0, 30.0]);
}

/// The weapon that the hero in the middle holds is marked (`figure::present`).
fn weapon_row(plate: &mut Parent, form: Form, slot: u8, weapon: WeaponId) {
    let node = Node {
        padding: UiRect::axes(px(8), px(4)),
        margin: UiRect::horizontal(px(-8)),
        border_radius: BorderRadius::all(px(8)),
        ..row(12.0)
    };
    let about = weapon_use(form, weapon);
    skill(plate, form, Symbol::Weapon(weapon), names::weapon(weapon), None, about).insert((
        Shown(slot),
        node,
        BackgroundColor(Color::NONE),
    ));
}

fn power_row(plate: &mut Parent, form: Form, slot: usize, power: PowerId) {
    let on_key = text(keys::POWERS[slot]).into_owned();
    skill(
        plate,
        form,
        Symbol::Power(power),
        names::power(power),
        Some(on_key),
        effect(power),
    );
}

/// Three cards beside each other below the hero, who looks at the player above them.
fn trial_on_a_phone(sheet: &mut Parent, slide: Slide) {
    let ground = Node {
        height: percent(76),
        bottom: px(0),
        ..full()
    };
    sheet.spawn((ground, look::dark(Dark::Bottom, 0.92), Pickable::IGNORE));
    small(sheet, slide, key!("prova-titolo"), |page| {
        let place = Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::FlexEnd,
            ..column(8.0)
        };
        page.spawn((place, Pickable::IGNORE)).with_children(|place| {
            let line = Node {
                column_gap: px(10),
                align_items: AlignItems::Stretch,
                ..default()
            };
            place.spawn((line, Pickable::IGNORE)).with_children(|line| {
                for (index, difficulty) in Difficulty::ALL.iter().enumerate() {
                    let node = Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        padding: UiRect::axes(px(16), px(10)),
                        ..column(3.0)
                    };
                    line.spawn(card(index, Action::Begin(*difficulty), node))
                        .with_children(|card| {
                            card.spawn((
                                strong(text(names::difficulty(*difficulty)), 23.0, IVORY),
                                Shine::text(index, IVORY, GOLD),
                            ));
                            card.spawn(words(text(names::difficulty_note(*difficulty)), 15.0, MIST));
                        });
                }
            });
            place.spawn((words(text(key!("prova-nota")), 15.0, MIST), rim()));
        });
    });
}

pub fn trial(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    if form.is_small {
        trial_on_a_phone(sheet, slide);
        return;
    }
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
    about(sheet, form, hero);
    hints(sheet, form, Some(key!("aiuto-conferma")), Some(key!("aiuto-indietro")));
}
