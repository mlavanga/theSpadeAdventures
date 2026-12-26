//! What somebody of the village says, and the answers to choose from. `ts_story` decides what comes next (`ts_contracts::Talk`).

use bevy::prelude::*;
use ts_i18n::{key, names};

use super::{
    ENDS, Facts, Glance, Parent, Slide, choice, column, full, label_of, named, plate, row, say, sign, tap, way_back,
    way_on,
};
use crate::flow::Action;
use crate::items::Press;
use crate::look::{self, Dark, GOLD, IVORY, MIST, symbol, words};

/// Seconds in which nobody can have read a word.
const GLANCE: f32 = 0.3;
/// Pixels: the room of three lines of words, of one answer, and from the edge of a lit answer to its words.
const LINES: f32 = 76.0;
const ANSWER: f32 = 38.0;
const EDGE: f32 = 18.0;
/// So many answers always have their room. Then the first one stays where it is from page to page.
const ANSWERS: f32 = 2.0;

pub fn talk(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let Some(speech) = &facts.talk.0 else { return };
    let form = *facts.form;
    // Fingers need more room for an answer, so on a phone the words have a little less.
    let answer = form.finger().max(ANSWER);
    let [lines, bottom, size, picture] = form.pick([LINES, 40.0, 21.0, 64.0], [50.0, 12.0, 19.0, 50.0]);
    let lines = facts.fits(lines, lines * look::larger(size) / size);
    let more_room = if form.is_touch { 7.0 } else { 0.0 };
    let ground = Node {
        height: percent(form.pick(52, 80)),
        bottom: px(0),
        ..full()
    };
    sheet.spawn((ground, look::dark(Dark::Bottom, 0.70), Pickable::IGNORE));
    if form.is_small {
        // Out of the way of the thumbs, and far away from the answers.
        let corner = Node {
            position_type: PositionType::Absolute,
            right: px(ENDS),
            top: px(10),
            ..default()
        };
        sheet.spawn((corner, Pickable::IGNORE)).with_children(|corner| {
            tap(corner, Action::Back, Some(key!("aiuto-salta")), form.finger());
        });
    }
    let whole = Node {
        align_items: AlignItems::FlexEnd,
        justify_content: JustifyContent::Center,
        padding: UiRect::bottom(px(bottom)),
        ..full()
    };
    let mut whole = sheet.spawn((whole, Glance(GLANCE)));
    // Whoever has nothing to choose may click anywhere, as on the title.
    match speech.answers.len() {
        1 => whole.insert(Press(Action::Answer(0))),
        _ => whole.insert(Pickable::IGNORE),
    };
    let panel = Node {
        width: px(form.pick(760.0, form.room.x - 2.0 * ENDS)),
        padding: UiRect::new(px(24), px(24), px(form.pick(18, 12)), px(form.pick(16, 12))),
        column_gap: px(form.pick(26, 18)),
        align_items: AlignItems::FlexStart,
        ..default()
    };
    whole.with_children(|whole| {
        whole.spawn((plate(panel), slide.up())).with_children(|panel| {
            panel.spawn(symbol(sign(speech.who), picture, GOLD));
            let said = Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_basis: px(0),
                ..column(0.0)
            };
            panel.spawn((said, Pickable::IGNORE)).with_children(|said| {
                let who = [names::person(speech.who), names::person_role(speech.who)];
                named(said, who, [22.0, 15.0], MIST);
                // Around the words and not on them: the engine takes the least height of a text for its height, and a long speech needs more.
                let room = Node {
                    min_height: px(lines),
                    margin: UiRect::new(px(0), px(0), px(6), px(9)),
                    ..column(0.0)
                };
                let told = words(say(facts, speech.text, &[]), size, IVORY);
                said.spawn((room, Pickable::IGNORE, children![told]));
                let below = Node {
                    align_items: AlignItems::FlexEnd,
                    justify_content: JustifyContent::SpaceBetween,
                    margin: UiRect::left(px(-EDGE)),
                    ..row(12.0)
                };
                said.spawn((below, Pickable::IGNORE)).with_children(|below| {
                    // On a phone two answers stand beside each other.
                    let answers = Node {
                        min_height: px(form.pick(ANSWERS, 1.0) * (answer + more_room)),
                        width: form.pick(px(if form.is_touch { 520 } else { 400 }), percent(100)),
                        flex_direction: form.pick(FlexDirection::Column, FlexDirection::Row),
                        flex_wrap: form.pick(FlexWrap::NoWrap, FlexWrap::Wrap),
                        row_gap: px(more_room),
                        column_gap: px(10),
                        ..default()
                    };
                    below.spawn((answers, Pickable::IGNORE)).with_children(|answers| {
                        for (index, words) in speech.answers.iter().enumerate() {
                            let node = Node {
                                min_height: px(answer),
                                padding: UiRect::left(px(EDGE - 4.0)),
                                flex_grow: form.pick(0.0, 1.0),
                                flex_basis: form.pick(auto(), percent(42)),
                                ..default()
                            };
                            answers
                                .spawn(choice(form, index, Action::Answer(index as u8), node))
                                .with_child(label_of(index, say(facts, words, &[]), 19.0));
                        }
                    });
                    if form.is_small {
                        return;
                    }
                    below.spawn((row(24.0), Pickable::IGNORE)).with_children(|keys| {
                        if form.is_touch {
                            tap(keys, Action::Back, Some(key!("aiuto-salta")), form.finger());
                            return;
                        }
                        keys.spawn(way_on(key!("aiuto-scegli")));
                        keys.spawn(way_back(key!("aiuto-salta")));
                    });
                });
            });
        });
    });
}
