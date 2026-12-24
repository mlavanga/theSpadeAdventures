//! What somebody of the village says, and the answers to choose from. `ts_story` decides what comes next (`ts_contracts::Talk`).

use bevy::prelude::*;
use ts_i18n::{key, names};

use super::{
    Facts, Glance, Parent, Slide, choice, column, full, label_of, named, plate, row, say, sign, way_back, way_on,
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
    let ground = Node {
        height: percent(52),
        bottom: px(0),
        ..full()
    };
    sheet.spawn((ground, look::dark(Dark::Bottom, 0.70), Pickable::IGNORE));
    let whole = Node {
        align_items: AlignItems::FlexEnd,
        justify_content: JustifyContent::Center,
        padding: UiRect::bottom(px(40)),
        ..full()
    };
    let mut whole = sheet.spawn((whole, Glance(GLANCE)));
    // Whoever has nothing to choose may click anywhere, as on the title.
    match speech.answers.len() {
        1 => whole.insert(Press(Action::Answer(0))),
        _ => whole.insert(Pickable::IGNORE),
    };
    let panel = Node {
        width: px(760),
        padding: UiRect::new(px(24), px(24), px(18), px(16)),
        column_gap: px(26),
        align_items: AlignItems::FlexStart,
        ..default()
    };
    let (game, settings) = (facts.running(), &facts.options.0);
    whole.with_children(|whole| {
        whole.spawn((plate(panel), slide.up())).with_children(|panel| {
            panel.spawn(symbol(sign(speech.who), 64.0, GOLD));
            let said = Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_basis: px(0),
                ..column(0.0)
            };
            panel.spawn((said, Pickable::IGNORE)).with_children(|said| {
                let who = [names::person(speech.who), names::person_role(speech.who)];
                named(said, who, [22.0, 15.0], MIST);
                said.spawn((
                    words(say(speech.text, game, settings, &[]), 21.0, IVORY),
                    Node {
                        min_height: px(LINES),
                        margin: UiRect::new(px(0), px(0), px(6), px(9)),
                        ..default()
                    },
                ));
                let below = Node {
                    align_items: AlignItems::FlexEnd,
                    justify_content: JustifyContent::SpaceBetween,
                    margin: UiRect::left(px(-EDGE)),
                    ..row(12.0)
                };
                said.spawn((below, Pickable::IGNORE)).with_children(|below| {
                    let answers = Node {
                        min_height: px(ANSWERS * ANSWER),
                        width: px(400),
                        ..column(0.0)
                    };
                    below.spawn((answers, Pickable::IGNORE)).with_children(|answers| {
                        for (index, answer) in speech.answers.iter().enumerate() {
                            let node = Node {
                                min_height: px(ANSWER),
                                padding: UiRect::left(px(EDGE - 4.0)),
                                ..default()
                            };
                            answers
                                .spawn(choice(index, Action::Answer(index as u8), node))
                                .with_child(label_of(index, say(answer, game, settings, &[]), 19.0));
                        }
                    });
                    below.spawn((row(24.0), Pickable::IGNORE)).with_children(|keys| {
                        keys.spawn(way_on(key!("aiuto-scegli")));
                        keys.spawn(way_back(key!("aiuto-salta")));
                    });
                });
            });
        });
    });
}
