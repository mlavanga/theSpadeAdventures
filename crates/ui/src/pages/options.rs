//! The options, one row each: a choice between the arrows, or a scale.

use bevy::prelude::*;
use ts_core::Settings;
use ts_i18n::{Key, key, names, text};

use super::{Facts, Parent, Slide, column, heading, hints, plate, row, shade};
use crate::flow::Action;
use crate::items::{Item, Press, Shine, hand};
use crate::look::{GOLD, IVORY, MIST, Symbol, strong, symbol, words};
use crate::options::{Change, Choice, STEPS, steps};

/// What a row shows on its right.
enum Value {
    Word(Key),
    /// So many steps are lit.
    Scale(u8),
}

fn describe(choice: Choice, settings: &Settings, is_full: bool) -> (Key, Key, Value) {
    let when = |is_true, yes, no| Value::Word(if is_true { yes } else { no });
    match choice {
        Choice::Difficulty => (
            key!("opzione-difficolta"),
            key!("opzione-difficolta-nota"),
            Value::Word(names::difficulty(settings.difficulty)),
        ),
        Choice::Quality => (
            key!("opzione-qualita"),
            key!("opzione-qualita-nota"),
            Value::Word(names::quality(settings.quality)),
        ),
        Choice::Pace => (
            key!("opzione-ritmo"),
            key!("opzione-ritmo-nota"),
            when(settings.is_smooth, key!("opzione-fluidita"), key!("opzione-nitidezza")),
        ),
        Choice::Volume => (
            key!("opzione-volume"),
            key!("opzione-volume-nota"),
            Value::Scale(steps(settings.volume)),
        ),
        Choice::Shake => (
            key!("opzione-scossa"),
            key!("opzione-scossa-nota"),
            Value::Scale(steps(settings.camera_shake)),
        ),
        Choice::Screen => (
            key!("opzione-schermo"),
            key!("opzione-schermo-nota"),
            when(is_full, key!("opzione-si"), key!("opzione-no")),
        ),
    }
}

pub fn options(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    shade(sheet, 0.90);
    let mut settings = facts.options.0.clone();
    // The running game follows its own difficulty.
    if let Some(game) = facts.running() {
        settings.difficulty = game.difficulty;
    }
    let is_full = facts.full_screen.is_on();
    let place = Node {
        position_type: PositionType::Absolute,
        left: percent(50),
        margin: UiRect::left(px(-430)),
        top: px(0),
        bottom: px(64),
        width: px(860),
        justify_content: JustifyContent::Center,
        ..column(4.0)
    };
    sheet.spawn((place, slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("opzioni-titolo"));
        page.spawn(plate(Node {
            padding: UiRect::all(px(14)),
            ..column(4.0)
        }))
        .with_children(|list| {
            for (index, choice) in Choice::ALL.into_iter().enumerate() {
                option(list, index, choice, describe(choice, &settings, is_full));
            }
        });
    });
    hints(sheet, Some(key!("aiuto-cambia")), Some(key!("aiuto-indietro")));
}

fn option(list: &mut Parent, index: usize, choice: Choice, (label, note, value): (Key, Key, Value)) {
    let node = Node {
        height: px(72),
        padding: UiRect::horizontal(px(20)),
        border: UiRect::left(px(4)),
        justify_content: JustifyContent::SpaceBetween,
        ..row(20.0)
    };
    let looks = Shine {
        item: index,
        text: None,
        ground: Some([GOLD.with_alpha(0.0), GOLD.with_alpha(0.08)]),
        edge: Some([GOLD.with_alpha(0.0), GOLD]),
    };
    let item = Item {
        index,
        action: Action::Change(choice, Change::Next),
    };
    list.spawn((
        item,
        hand(),
        looks,
        node,
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    ))
    .with_children(|option| {
        option.spawn((
            column(1.0),
            Pickable::IGNORE,
            children![
                (strong(text(label), 21.0, IVORY), Shine::text(index, IVORY, GOLD)),
                words(text(note), 15.0, MIST),
            ],
        ));
        let place = Node {
            width: px(270),
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..row(8.0)
        };
        option.spawn((place, Pickable::IGNORE)).with_children(|place| {
            arrow(place, index, Action::Change(choice, Change::Less), true);
            match value {
                Value::Word(word) => {
                    place.spawn(strong(text(word), 20.0, IVORY));
                }
                Value::Scale(lit) => scale(place, choice, lit),
            }
            arrow(place, index, Action::Change(choice, Change::More), false);
        });
    });
}

fn arrow(place: &mut Parent, index: usize, action: Action, is_left: bool) {
    let area = Node {
        width: px(38),
        height: px(48),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let turn = UiTransform::from_scale(Vec2::new(if is_left { -1.0 } else { 1.0 }, 1.0));
    place.spawn((
        Press(action),
        area,
        children![(
            symbol(Symbol::Chevron, 18.0, MIST),
            Shine::text(index, MIST.with_alpha(0.7), GOLD),
            turn,
        )],
    ));
}

/// Ten small fields. A click on one of them lights it and all before it, a click on the first one that is lit alone turns it off.
fn scale(place: &mut Parent, choice: Choice, lit: u8) {
    place.spawn((row(0.0), Pickable::IGNORE)).with_children(|scale| {
        for step in 1..=STEPS {
            let to = if step == 1 && lit == 1 { 0 } else { step };
            let color = if step <= lit { GOLD } else { IVORY.with_alpha(0.16) };
            let field = Node {
                width: px(17),
                height: px(48),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            };
            let mark = Node {
                width: px(11),
                height: px(22),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            };
            scale.spawn((
                Press(Action::Change(choice, Change::To(to))),
                field,
                children![(mark, BackgroundColor(color), Pickable::IGNORE)],
            ));
        }
    });
}
