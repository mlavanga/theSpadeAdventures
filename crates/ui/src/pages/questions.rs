//! Pages that need an answer, and the two ends of a game.
//!
//! Most of them come by themselves while the player strikes with Enter and dodges with the space bar. So the words come first and the answers
//! only when there was time to read.

use bevy::prelude::*;
use ts_core::Progress;
use ts_i18n::{Key, fill, key, names, text};

use super::motion::{later, rise};
use super::{ENDS, Facts, Parent, button, column, full, heading, hints, line, plate, row, shade, summary};
use crate::flow::Action;
use crate::look::{DANGER, GOLD, IVORY, MIST, Symbol, rim, strong, symbol, words};
use crate::screen::Form;

/// Seconds until the words appear, and until the answers do.
const FALLEN: [f32; 2] = [0.9, 1.9];
const WON: [f32; 2] = [0.8, 2.8];
/// Seconds to read what another device has done.
const CONFLICT: f32 = 1.5;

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

/// What Enter does, as soon as it does it. For fingers the answers say everything.
fn hints_later(sheet: &mut Parent, form: Form, seconds: f32, back: Option<Key>) {
    if form.is_touch {
        return;
    }
    sheet
        .spawn((full(), later(seconds), Pickable::IGNORE))
        .with_children(|sheet| hints(sheet, form, Some(key!("aiuto-conferma")), back));
}

/// A question about a game that may be lost.
struct Question {
    title: Key,
    about: Key,
    /// What this game is called here
    name: Key,
    game: Option<Progress>,
    /// The first one is lit, so it has to be the one that loses nothing.
    answers: [(Key, Action); 2],
    back: Option<Key>,
    /// Seconds to read before the answers appear
    pause: f32,
}

impl Question {
    /// On a phone the game that may be lost stands beside the words.
    fn ask_on_a_phone(self, sheet: &mut Parent, form: Form) {
        shade(sheet, 0.88);
        let ground = Node {
            width: px((form.room.x - 2.0 * ENDS).min(860.0)),
            padding: UiRect::axes(px(24), px(16)),
            align_items: AlignItems::Center,
            ..column(16.0)
        };
        sheet.spawn((middle(0.0), Pickable::IGNORE)).with_children(|middle| {
            middle.spawn(plate(ground)).with_children(|plate| {
                let both = Node {
                    width: percent(100),
                    ..row(24.0)
                };
                plate.spawn((both, Pickable::IGNORE)).with_children(|both| {
                    let said = Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        ..column(10.0)
                    };
                    both.spawn((
                        said,
                        Pickable::IGNORE,
                        children![
                            strong(text(self.title), 25.0, GOLD),
                            words(text(self.about), 18.0, IVORY.with_alpha(0.9)),
                        ],
                    ));
                    if let Some(game) = &self.game {
                        let beside = Node {
                            flex_shrink: 0.0,
                            ..default()
                        };
                        both.spawn((beside, Pickable::IGNORE))
                            .with_children(|beside| summary(beside, form, self.name, game, None));
                    }
                });
                plate
                    .spawn((row(20.0), later(self.pause), Pickable::IGNORE))
                    .with_children(|answers| {
                        for (index, (label, action)) in self.answers.into_iter().enumerate() {
                            button(answers, form, index, label, action);
                        }
                    });
            });
        });
    }

    fn ask(self, sheet: &mut Parent, form: Form) {
        if form.is_small {
            self.ask_on_a_phone(sheet, form);
            return;
        }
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
                    plate.spawn((
                        strong(text(self.title), 28.0, GOLD),
                        TextLayout::justify(Justify::Center),
                    ));
                    paragraph(plate, text(self.about), 19.0, 640.0);
                    if let Some(game) = &self.game {
                        summary(plate, form, self.name, game, None);
                    }
                    let answers = Node {
                        margin: UiRect::top(px(8)),
                        ..row(20.0)
                    };
                    plate
                        .spawn((answers, later(self.pause), Pickable::IGNORE))
                        .with_children(|answers| {
                            for (index, (label, action)) in self.answers.into_iter().enumerate() {
                                button(answers, form, index, label, action);
                            }
                        });
                });
        });
        hints_later(sheet, form, self.pause, self.back);
    }
}

/// What a new game costs. Whoever plays without saving has to know it before he begins.
pub fn replace(sheet: &mut Parent, facts: &Facts) {
    let game = facts.to_continue();
    let (title, about, yes) = match (facts.can_save(), &game) {
        (true, _) => (
            key!("domanda-nuova"),
            key!("domanda-nuova-testo"),
            key!("domanda-nuova-si"),
        ),
        (false, None) => (
            key!("domanda-senza"),
            key!("domanda-senza-testo"),
            key!("domanda-senza-si"),
        ),
        (false, Some(_)) => (
            key!("domanda-altra"),
            key!("domanda-altra-testo"),
            key!("domanda-nuova-si"),
        ),
    };
    let question = Question {
        title,
        about,
        name: key!("partita-titolo"),
        game,
        answers: [(key!("domanda-nuova-no"), Action::Back), (yes, Action::Replace)],
        back: Some(key!("aiuto-indietro")),
        // The player has opened it and is in no hurry.
        pause: 0.0,
    };
    question.ask(sheet, *facts.form);
}

pub fn conflict(sheet: &mut Parent, facts: &Facts) {
    let question = Question {
        title: key!("conflitto"),
        about: key!("conflitto-testo"),
        name: key!("conflitto-altra"),
        game: facts.saved.0.clone(),
        answers: [
            (key!("conflitto-no"), Action::Yield),
            (key!("conflitto-si"), Action::Overwrite),
        ],
        back: None,
        pause: CONFLICT,
    };
    question.ask(sheet, *facts.form);
}

pub fn fallen(sheet: &mut Parent, facts: &Facts) {
    let form = *facts.form;
    let hero = facts.running().map_or("", |game| game.hero.key());
    let (center, edge) = (
        Color::srgba(0.05, 0.01, 0.01, 0.86),
        Color::srgba(0.12, 0.012, 0.008, 0.98),
    );
    // First the hero is seen falling.
    rise(sheet, center, edge, 1.4);
    sheet
        .spawn((middle(14.0), later(FALLEN[0]), Pickable::IGNORE))
        .with_children(|middle| {
            middle.spawn((
                strong(
                    fill(key!("caduta-titolo"), &[("eroe", hero.into())]),
                    form.pick(68.0, 54.0),
                    DANGER,
                ),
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
            middle
                .spawn((row(0.0), later(FALLEN[1]), Pickable::IGNORE))
                .with_children(|answer| button(answer, form, 0, key!("caduta-avanti"), Action::Rise));
        });
}

pub fn won(sheet: &mut Parent, facts: &Facts) {
    let form = *facts.form;
    let size = form.pick(21.0, 17.0);
    let (center, edge) = (
        Color::srgba(0.16, 0.115, 0.04, 0.88),
        Color::srgba(0.01, 0.028, 0.018, 0.97),
    );
    rise(sheet, center, edge, 1.6);
    sheet
        .spawn((middle(form.pick(12.0, 7.0)), later(WON[0]), Pickable::IGNORE))
        .with_children(|middle| {
            middle.spawn(symbol(Symbol::Seed, form.pick(84.0, 50.0), GOLD));
            if form.is_small {
                middle.spawn((strong(text(key!("fine-titolo")), 30.0, IVORY), rim()));
            } else {
                heading(middle, key!("fine-titolo"));
            }
            paragraph(middle, text(key!("fine-radici")), size, 720.0);
            paragraph(middle, text(key!("fine-pace")), size, 720.0);
            if let Some(game) = facts.running() {
                let name = text(names::hero(game.hero));
                paragraph(middle, fill(key!("fine-grazie"), &[("nome", name.into())]), size, 720.0);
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
                            margin: UiRect::vertical(px(form.pick(12, 5))),
                            ..row(44.0)
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|line| {
                        for fact in facts {
                            line.spawn((words(fact, form.pick(18.0, 16.0), MIST), rim()));
                        }
                    });
            }
            middle
                .spawn((row(20.0), later(WON[1]), Pickable::IGNORE))
                .with_children(|answers| {
                    button(answers, form, 0, key!("pausa-menu"), Action::Leave);
                    button(answers, form, 1, key!("fine-resta"), Action::Resume);
                });
        });
    hints_later(sheet, form, WON[1], None);
}
