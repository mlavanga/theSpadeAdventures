//! The options, one row each: a choice between the arrows, or a scale.

use bevy::prelude::*;
use ts_core::Settings;
use ts_i18n::{Key, key, names, text};

use super::{Facts, Parent, Slide, column, heading, hints, plate, row, shade, small};
use crate::fingers::{SOFT, Slider, Soft, list};
use crate::flow::Action;
use crate::items::{Item, Press, Shine, hand};
use crate::look::{GOLD, IVORY, MIST, Symbol, strong, symbol, words};
use crate::options::{Change, Choice, STEPS, steps};
use crate::screen::Form;

/// What a row shows on its right.
enum Value {
    Word(Key),
    /// So many steps are lit.
    Scale(u8),
}

fn describe(form: Form, choice: Choice, settings: &Settings, is_full: bool) -> (Key, Key, Value) {
    let when = |is_true, yes, no| Value::Word(if is_true { yes } else { no });
    match choice {
        Choice::Difficulty => (
            key!("opzione-difficolta"),
            key!("opzione-difficolta-nota"),
            Value::Word(names::difficulty(settings.difficulty)),
        ),
        Choice::Quality => (
            key!("opzione-qualita"),
            if form.is_touch {
                key!("opzione-qualita-nota-tocco")
            } else {
                key!("opzione-qualita-nota")
            },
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
            if form.is_touch {
                key!("opzione-schermo-nota-tocco")
            } else {
                key!("opzione-schermo-nota")
            },
            when(is_full, key!("opzione-si"), key!("opzione-no")),
        ),
    }
}

pub fn options(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    shade(sheet, 0.90);
    let mut settings = facts.options.0.clone();
    settings.difficulty = facts.difficulty();
    let is_full = facts.full_screen.is_on();
    let rows = |list: &mut Parent| {
        for (index, choice) in Choice::ALL.into_iter().enumerate() {
            if choice != Choice::Screen || facts.full_screen.is_offered() {
                option(list, form, index, choice, describe(form, choice, &settings, is_full));
            }
        }
    };
    if form.is_small {
        small(sheet, slide, key!("opzioni-titolo"), |page| {
            list(page, &facts.rolled, column(6.0), rows);
        });
        return;
    }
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
        .with_children(rows);
    });
    hints(sheet, form, Some(key!("aiuto-cambia")), Some(key!("aiuto-indietro")));
}

fn option(list: &mut Parent, form: Form, index: usize, choice: Choice, (label, note, value): (Key, Key, Value)) {
    let node = Node {
        min_height: px(72),
        padding: UiRect::horizontal(px(form.pick(20, 14))),
        border: UiRect::left(px(4)),
        border_radius: BorderRadius::all(px(if form.is_touch { 8 } else { 0 })),
        justify_content: JustifyContent::SpaceBetween,
        ..row(20.0)
    };
    let looks = Shine {
        item: index,
        text: None,
        ground: Some(if form.is_touch {
            [SOFT, GOLD.with_alpha(0.22)]
        } else {
            [GOLD.with_alpha(0.0), GOLD.with_alpha(0.08)]
        }),
        edge: Some([GOLD.with_alpha(0.0), GOLD]),
    };
    let is_scale = matches!(value, Value::Scale(_));
    let ground = if form.is_touch { SOFT } else { Color::NONE };
    let mut option = list.spawn((node, BackgroundColor(ground), BorderColor::all(Color::NONE)));
    // A finger that rests beside a scale does not mean the next step.
    if !(form.is_touch && is_scale) {
        let action = Action::Change(choice, Change::Next);
        option.insert((Item { index, action }, hand(), looks));
    }
    option.with_children(|option| {
        let about = Node {
            flex_shrink: 1.0,
            ..column(1.0)
        };
        option.spawn((
            about,
            Pickable::IGNORE,
            children![
                (strong(text(label), 21.0, IVORY), Shine::text(index, IVORY, GOLD)),
                words(text(note), 15.0, MIST),
            ],
        ));
        let place = Node {
            width: px(if form.is_touch { 300 } else { 270 }),
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..row(8.0)
        };
        option.spawn((place, Pickable::IGNORE)).with_children(|place| {
            if let (true, Value::Scale(lit)) = (form.is_touch, &value) {
                slider(place, form, choice, *lit);
                return;
            }
            arrow(place, form, index, Action::Change(choice, Change::Less), true);
            match value {
                Value::Word(word) => {
                    place.spawn(strong(text(word), 20.0, IVORY));
                }
                Value::Scale(lit) => scale(place, choice, lit),
            }
            arrow(place, form, index, Action::Change(choice, Change::More), false);
        });
    });
}

fn arrow(place: &mut Parent, form: Form, index: usize, action: Action, is_left: bool) {
    let area = Node {
        width: px(form.finger().max(38.0)),
        height: px(form.finger().max(48.0)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border_radius: BorderRadius::all(px(12)),
        ..default()
    };
    let turn = UiTransform::from_scale(Vec2::new(if is_left { -1.0 } else { 1.0 }, 1.0));
    let mut arrow = place.spawn((
        Press(action),
        area,
        children![(
            symbol(Symbol::Chevron, 18.0, MIST),
            Shine::text(index, MIST.with_alpha(if form.is_touch { 1.0 } else { 0.7 }), GOLD),
            turn,
        )],
    ));
    if form.is_touch {
        arrow.insert(Soft);
    }
}

/// How wide a field of a scale is, and the mark in it.
fn mark(width: f32, is_lit: bool) -> impl Bundle {
    let color = if is_lit { GOLD } else { IVORY.with_alpha(0.16) };
    let node = Node {
        width: px(width),
        height: px(22),
        border_radius: BorderRadius::all(px(3)),
        ..default()
    };
    (node, BackgroundColor(color), Pickable::IGNORE)
}

/// Ten fields that light up under the finger.
fn slider(place: &mut Parent, form: Form, choice: Choice, lit: u8) {
    let track = Node {
        width: percent(100),
        height: px(form.finger()),
        justify_content: JustifyContent::SpaceBetween,
        padding: UiRect::horizontal(px(4)),
        ..row(0.0)
    };
    let slider = (Slider { choice, lit }, track, Pickable::IGNORE);
    place.spawn(slider).with_children(|track| {
        for step in 1..=STEPS {
            track.spawn(mark(20.0, step <= lit));
        }
    });
}

/// Ten small fields. A click on one of them lights it and all before it, a click on the first one that is lit alone turns it off.
fn scale(place: &mut Parent, choice: Choice, lit: u8) {
    place.spawn((row(0.0), Pickable::IGNORE)).with_children(|scale| {
        for step in 1..=STEPS {
            let to = if step == 1 && lit == 1 { 0 } else { step };
            let field = Node {
                width: px(17),
                height: px(48),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            };
            scale.spawn((
                Press(Action::Change(choice, Change::To(to))),
                field,
                children![mark(11.0, step <= lit)],
            ));
        }
    });
}
