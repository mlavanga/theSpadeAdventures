//! The options, in sections: one row each, with a choice between the arrows or a scale. The section of the keys has two columns, and there
//! every control waits for the key that is pressed next.

use bevy::prelude::*;
use ts_core::{Control, Settings};
use ts_i18n::{Key, fill, key, names, text};

use super::{
    Facts, Parent, Slide, arrow, choice, column, heading, hints, keyboard, label_of, plate, row, shade, small_with,
    tabs,
};
use crate::bindings::Outcome;
use crate::fingers::{SOFT, Slider, list};
use crate::flow::Action;
use crate::items::{COLUMN, Item, Press, Shine, hand};
use crate::look::{GOLD, IVORY, MIST, NIGHT, blank_cap, strong, words};
use crate::options::{Change, Choice, STEPS, Section, language, steps};
use crate::screen::Form;

/// Height of the page with the section of the keys, and of one line there.
const WHOLE: i32 = 578;
const LINE: i32 = 45;

/// What a row shows on its right.
enum Value {
    Word(Key),
    /// So many steps are lit.
    Scale(u8),
    /// Something that is done instead of chosen. Without anything to do it only says so.
    Deed(Key, bool),
}

fn name(section: Section) -> Key {
    match section {
        Section::Game => key!("opzioni-gioco"),
        Section::Picture => key!("opzioni-immagine"),
        Section::Sound => key!("opzioni-suono"),
        Section::Keys => key!("opzioni-tasti"),
        Section::Language => key!("opzioni-lingua"),
    }
}

fn describe(form: Form, choice: Choice, settings: &Settings, is_full: bool) -> (Key, String, Value) {
    let when = |is_true, yes, no| Value::Word(if is_true { yes } else { no });
    let is_or_not = |is_true| when(is_true, key!("opzione-si"), key!("opzione-no"));
    let (label, note, value) = match choice {
        Choice::Difficulty => (
            key!("opzione-difficolta"),
            key!("opzione-difficolta-nota"),
            Value::Word(names::difficulty(settings.difficulty)),
        ),
        Choice::Language => (
            key!("opzione-lingua"),
            key!("opzione-lingua-nota"),
            Value::Word(names::language(language(settings))),
        ),
        Choice::Calm => (
            key!("opzione-calma"),
            key!("opzione-calma-nota"),
            is_or_not(settings.is_calm),
        ),
        Choice::Letters => (
            key!("opzione-testi"),
            key!("opzione-testi-nota"),
            when(
                settings.has_large_texts,
                key!("opzione-testi-grandi"),
                key!("opzione-testi-normali"),
            ),
        ),
        Choice::Hints if settings.learnt.is_empty() => (
            key!("opzione-consigli"),
            key!("opzione-consigli-nota"),
            Value::Deed(key!("opzione-consigli-attivi"), false),
        ),
        Choice::Hints => (
            key!("opzione-consigli"),
            key!("opzione-consigli-nota"),
            Value::Deed(key!("opzione-consigli-ancora"), true),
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
        Choice::Shake => (
            key!("opzione-scossa"),
            if settings.is_calm {
                key!("opzione-scossa-calma")
            } else {
                key!("opzione-scossa-nota")
            },
            Value::Scale(steps(settings.camera_shake)),
        ),
        Choice::Screen => (
            key!("opzione-schermo"),
            if form.is_touch {
                key!("opzione-schermo-nota-tocco")
            } else {
                key!("opzione-schermo-nota")
            },
            is_or_not(is_full),
        ),
        Choice::Volume => (
            key!("opzione-volume"),
            key!("opzione-volume-nota"),
            Value::Scale(steps(settings.volume)),
        ),
        Choice::Music => (
            key!("opzione-musica"),
            key!("opzione-musica-nota"),
            Value::Scale(steps(settings.music)),
        ),
        Choice::Forest => (
            key!("opzione-foresta"),
            key!("opzione-foresta-nota"),
            Value::Scale(steps(settings.ambience)),
        ),
        Choice::Effects => (
            key!("opzione-effetti"),
            key!("opzione-effetti-nota"),
            Value::Scale(steps(settings.effects)),
        ),
        // The tabs have no row.
        Choice::Section | Choice::Hero => (key!("opzioni-titolo"), key!("opzioni-titolo"), Value::Scale(0)),
    };
    (label, fill(note, &keyboard::values(settings)), value)
}

pub fn options(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    shade(sheet, 0.90);
    let mut settings = facts.options.0.clone();
    settings.difficulty = facts.difficulty();
    let is_full = facts.full_screen.is_on();
    let section = facts.part.section(form.is_touch);
    let all = Section::all(form.is_touch);
    let parts = |parent: &mut Parent| {
        let labels: Vec<_> = all.iter().map(|section| (None, name(*section))).collect();
        let now = all.iter().position(|one| *one == section).unwrap_or(0);
        tabs(parent, form, Choice::Section, &labels, now);
    };
    let rows = |list: &mut Parent| {
        // The tabs are the first item.
        for (index, choice) in (1..).zip(section.choices().iter().copied()) {
            if choice != Choice::Screen || facts.full_screen.is_offered() {
                option(list, form, index, choice, describe(form, choice, &settings, is_full));
            }
        }
        if section == Section::Keys {
            bindings(list, facts);
        }
    };
    if form.is_small {
        small_with(sheet, slide, key!("opzioni-titolo"), parts, |page| {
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
        let whole = Node {
            // The section of the keys is the highest one. The others leave its room free, so that nothing jumps when the next one comes.
            min_height: px(if form.is_touch { 0 } else { WHOLE }),
            ..column(4.0)
        };
        page.spawn((whole, Pickable::IGNORE)).with_children(|page| {
            heading(page, key!("opzioni-titolo"));
            page.spawn(plate(Node {
                padding: UiRect::all(px(14)),
                min_height: px(400),
                ..column(4.0)
            }))
            .with_children(|plate| {
                parts(plate);
                rows(plate);
            });
        });
    });
    hints(sheet, form, Some(key!("aiuto-cambia")), Some(key!("aiuto-indietro")));
}

fn option(list: &mut Parent, form: Form, index: usize, choice: Choice, (label, note, value): (Key, String, Value)) {
    let node = Node {
        min_height: px(72),
        padding: UiRect::axes(px(form.pick(20, 14)), px(4)),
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
                words(note, 15.0, MIST),
            ],
        ));
        let place = Node {
            width: px(if form.is_touch { 300 } else { 270 }),
            justify_content: if matches!(value, Value::Deed(..)) {
                JustifyContent::Center
            } else {
                JustifyContent::SpaceBetween
            },
            flex_shrink: 0.0,
            ..row(8.0)
        };
        option.spawn((place, Pickable::IGNORE)).with_children(|place| {
            if let (true, Value::Scale(lit)) = (form.is_touch, &value) {
                slider(place, form, choice, *lit);
                return;
            }
            if let Value::Deed(word, is_open) = value {
                deed(place, index, word, is_open);
                return;
            }
            arrow(place, form, index, Action::Change(choice, Change::Less), true);
            match value {
                Value::Word(word) => {
                    place.spawn(strong(text(word), 20.0, IVORY));
                }
                Value::Scale(lit) => scale(place, choice, lit),
                Value::Deed(..) => {}
            }
            arrow(place, form, index, Action::Change(choice, Change::More), false);
        });
    });
}

/// A frame around what can be done. The whole row can be pressed.
fn deed(place: &mut Parent, index: usize, word: Key, is_open: bool) {
    if !is_open {
        place.spawn(words(text(word), 18.0, MIST));
        return;
    }
    let frame = Node {
        padding: UiRect::axes(px(18), px(8)),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(9)),
        ..default()
    };
    let shine = Shine {
        item: index,
        text: None,
        ground: None,
        edge: Some([IVORY.with_alpha(0.28), GOLD]),
    };
    place.spawn((
        frame,
        BorderColor::all(IVORY.with_alpha(0.28)),
        shine,
        Pickable::IGNORE,
        children![(strong(text(word), 18.0, IVORY), Shine::text(index, IVORY, GOLD))],
    ));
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

/// What a control is called beside its key.
fn control_name(control: Control) -> Key {
    match control {
        Control::Avanti => key!("tasti-avanti"),
        Control::Indietro => key!("tasti-indietro"),
        Control::Sinistra => key!("tasti-sinistra"),
        Control::Destra => key!("tasti-destra"),
        Control::Azione => key!("tasti-azione"),
        Control::PotereUno => key!("comando-potere-uno"),
        Control::PotereDue => key!("comando-potere-due"),
        Control::Schiva => key!("comando-schiva"),
        Control::ArmaUno => key!("tasti-arma-uno"),
        Control::ArmaDue => key!("tasti-arma-due"),
        Control::Cura => key!("tasti-cura"),
        Control::Viaggio => key!("tasti-viaggio"),
        Control::Mappa => key!("pausa-mappa"),
        Control::Scheda => key!("pausa-scheda"),
        Control::Pausa => key!("comando-pausa"),
        Control::Schermo => key!("comando-schermo"),
    }
}

/// Every control with its key, in two columns. Below them everybody's keys can be brought back, and the page says what to do next.
fn bindings(list: &mut Parent, facts: &Facts) {
    let both = Node {
        column_gap: px(16),
        margin: UiRect::top(px(4)),
        ..default()
    };
    list.spawn((both, Pickable::IGNORE)).with_children(|both| {
        for (half, controls) in Control::ALL.chunks(COLUMN).enumerate() {
            let half_node = Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                ..column(0.0)
            };
            both.spawn((half_node, Pickable::IGNORE)).with_children(|column| {
                for (line, control) in controls.iter().enumerate() {
                    binding(column, facts, 1 + half * COLUMN + line, *control);
                }
            });
        }
    });
    let below = Node {
        justify_content: JustifyContent::SpaceBetween,
        margin: UiRect::top(px(6)),
        ..row(20.0)
    };
    list.spawn((below, Pickable::IGNORE)).with_children(|below| {
        let index = 1 + Control::ALL.len();
        let node = Node {
            height: px(46),
            padding: UiRect::horizontal(px(14)),
            flex_shrink: 0.0,
            ..default()
        };
        let label = text(key!("tasti-ripristina"));
        below
            .spawn(choice(*facts.form, index, Action::UsualKeys, node))
            .with_child(label_of(index, label, 18.0));
        let named = |control: Control| text(control_name(control)).into();
        let (says, color) = match *facts.outcome {
            _ if facts.listening.0.is_some() && *facts.outcome == Outcome::Nothing => {
                (text(key!("tasti-scegli")).into_owned(), GOLD)
            }
            Outcome::Nothing => (text(key!("tasti-nota")).into_owned(), MIST),
            Outcome::Taken => (text(key!("tasti-occupato")).into_owned(), GOLD),
            Outcome::Swapped([one, other]) => {
                let names = [("uno", named(one)), ("altro", named(other))];
                (fill(key!("tasti-scambiati"), &names), GOLD)
            }
        };
        let about = Node {
            flex_shrink: 1.0,
            margin: UiRect::right(px(14)),
            ..default()
        };
        below.spawn((words(says, 16.0, color), TextLayout::justify(Justify::Right), about));
    });
}

fn binding(column: &mut Parent, facts: &Facts, index: usize, control: Control) {
    let settings = &facts.options.0;
    let waits = facts.listening.0 == Some(control);
    let node = Node {
        height: px(LINE),
        padding: UiRect::horizontal(px(14)),
        justify_content: JustifyContent::SpaceBetween,
        column_gap: px(12),
        ..default()
    };
    column
        .spawn(choice(*facts.form, index, Action::Bind(control), node))
        .with_children(|line| {
            line.spawn(label_of(index, text(control_name(control)), 18.0));
            if waits {
                let slot = Node {
                    padding: UiRect::axes(px(12), px(4)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                };
                line.spawn((
                    slot,
                    BackgroundColor(NIGHT),
                    BorderColor::all(GOLD),
                    Pickable::IGNORE,
                    children![strong(text(key!("tasti-attesa")), 15.0, GOLD)],
                ));
                return;
            }
            // What the player has changed himself stands out.
            let color = if settings.keys.contains_key(control.key()) {
                GOLD
            } else {
                IVORY
            };
            let label = keyboard::label(settings, control);
            line.spawn((blank_cap(15.0), children![strong(label, 15.0, color)]));
        });
}
