//! Pages that need an answer, and the two ends of a game.

use bevy::prelude::*;
use ts_i18n::{Key, fill, key, names, text};

use super::motion::{later, rise};
use super::{Facts, Parent, button, column, full, heading, hints, line, plate, row, shade, summary};
use crate::flow::Action;
use crate::look::{DANGER, GOLD, IVORY, MIST, Symbol, rim, strong, symbol, words};

fn middle(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..Node {
            row_gap: px(gap),
            flex_direction: FlexDirection::Column,
            ..full()
        }
    }
}

fn paragraph(parent: &mut Parent, words_of: impl Into<String>, size: f32, width: f32) {
    parent.spawn((
        words(words_of, size, IVORY.with_alpha(0.9)),
        TextLayout::justify(Justify::Center),
        rim(),
        Node {
            max_width: px(width),
            ..default()
        },
    ));
}

/// A question with the game that is at stake.
fn question(sheet: &mut Parent, title: Key, about: Key, game: Key, facts: &Facts, answers: [(Key, Action); 2]) {
    shade(sheet, 0.88);
    sheet.spawn((middle(0.0), Pickable::IGNORE)).with_children(|middle| {
        middle
            .spawn(plate(Node {
                width: px(760),
                padding: UiRect::axes(px(44), px(30)),
                align_items: AlignItems::Center,
                ..column(16.0)
            }))
            .with_children(|plate| {
                plate.spawn((strong(text(title), 28.0, GOLD), TextLayout::justify(Justify::Center)));
                paragraph(plate, text(about), 19.0, 640.0);
                if let Some(progress) = &facts.saved.0 {
                    summary(plate, game, progress);
                }
                plate
                    .spawn((
                        Node {
                            margin: UiRect::top(px(8)),
                            ..row(20.0)
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|answers_row| {
                        for (index, (label, action)) in answers.into_iter().enumerate() {
                            button(answers_row, index, label, action);
                        }
                    });
            });
    });
}

pub fn replace(sheet: &mut Parent, facts: &Facts) {
    let answers = [
        (key!("domanda-nuova-no"), Action::Back),
        (key!("domanda-nuova-si"), Action::Replace),
    ];
    let (title, about) = (key!("domanda-nuova"), key!("domanda-nuova-testo"));
    question(sheet, title, about, key!("partita-titolo"), facts, answers);
    hints(sheet, Some(key!("aiuto-conferma")), Some(key!("aiuto-indietro")));
}

pub fn conflict(sheet: &mut Parent, facts: &Facts) {
    let answers = [
        (key!("conflitto-si"), Action::Overwrite),
        (key!("conflitto-no"), Action::Yield),
    ];
    let (title, about) = (key!("conflitto"), key!("conflitto-testo"));
    question(sheet, title, about, key!("conflitto-altra"), facts, answers);
    hints(sheet, Some(key!("aiuto-conferma")), None);
}

pub fn fallen(sheet: &mut Parent, facts: &Facts) {
    let hero = facts.running().map_or("", |game| game.hero.key());
    let (center, edge) = (
        Color::srgba(0.05, 0.01, 0.01, 0.86),
        Color::srgba(0.12, 0.012, 0.008, 0.98),
    );
    // First the hero is seen falling.
    rise(sheet, center, edge, 1.4);
    sheet
        .spawn((middle(14.0), later(0.9), Pickable::IGNORE))
        .with_children(|middle| {
            middle.spawn((
                strong(fill(key!("caduta-titolo"), &[("eroe", hero.into())]), 68.0, DANGER),
                rim(),
            ));
            middle.spawn(line(120.0));
            paragraph(middle, text(key!("caduta-testo")), 21.0, 720.0);
            middle.spawn((
                Node {
                    height: px(14),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            button(middle, 0, key!("caduta-avanti"), Action::Rise);
        });
}

pub fn won(sheet: &mut Parent, facts: &Facts) {
    let (center, edge) = (
        Color::srgba(0.16, 0.115, 0.04, 0.88),
        Color::srgba(0.01, 0.028, 0.018, 0.97),
    );
    rise(sheet, center, edge, 1.6);
    sheet
        .spawn((middle(12.0), later(0.8), Pickable::IGNORE))
        .with_children(|middle| {
            middle.spawn(symbol(Symbol::Seed, 84.0, GOLD));
            heading(middle, key!("fine-titolo"));
            paragraph(middle, text(key!("fine-radici")), 21.0, 720.0);
            paragraph(middle, text(key!("fine-pace")), 21.0, 720.0);
            if let Some(game) = facts.running() {
                let name = text(names::hero(game.hero));
                paragraph(middle, fill(key!("fine-grazie"), &[("nome", name.into())]), 21.0, 720.0);
                let minutes = (game.seconds_played / 60.0) as u32;
                let facts = [
                    fill(key!("partita-livello"), &[("livello", game.level.into())]),
                    fill(key!("partita-nemici"), &[("nemici", game.enemies_defeated.into())]),
                    fill(
                        key!("partita-tempo"),
                        &[("ore", (minutes / 60).into()), ("minuti", (minutes % 60).into())],
                    ),
                ];
                middle
                    .spawn((
                        Node {
                            margin: UiRect::vertical(px(12)),
                            ..row(44.0)
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|line| {
                        for fact in facts {
                            line.spawn((words(fact, 18.0, MIST), rim()));
                        }
                    });
            }
            middle.spawn((row(20.0), Pickable::IGNORE)).with_children(|answers| {
                button(answers, 0, key!("pausa-menu"), Action::Leave);
                button(answers, 1, key!("fine-resta"), Action::Resume);
            });
        });
    hints(sheet, Some(key!("aiuto-conferma")), None);
}
