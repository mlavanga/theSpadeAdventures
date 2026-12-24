//! Title, main menu and pause.

use bevy::prelude::*;
use ts_contracts::SaveTrouble;
use ts_i18n::{Key, key, text};

use super::motion::{Pulse, Slide};
use super::{Facts, Parent, column, entry, full, heading, hints, line, side_shade, summary, warning};
use crate::flow::{Action, Page};
use crate::items::Item;
use crate::look::{self, Dark, GOLD, IVORY, MIST, Symbol, rim, strong, symbol, words};

/// Name of the game over the living forest. A click anywhere is as good as Enter.
pub fn title(sheet: &mut Parent) {
    for (dark, alpha, height) in [(Dark::Top, 0.80, 74.0), (Dark::Bottom, 0.82, 40.0)] {
        let place = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(height),
            bottom: if dark == Dark::Bottom { px(0) } else { auto() },
            ..default()
        };
        sheet.spawn((place, look::dark(dark, alpha), Pickable::IGNORE));
    }
    let whole = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::top(px(92)),
        ..full()
    };
    let start = Node {
        position_type: PositionType::Absolute,
        bottom: px(76),
        ..default()
    };
    let item = Item {
        index: 0,
        action: Action::Enter,
    };
    sheet.spawn((
        item,
        whole,
        children![
            symbol(Symbol::Emblem, 128.0, GOLD),
            (
                strong(text(key!("titolo")), 84.0, IVORY),
                rim(),
                Node {
                    margin: UiRect::top(px(10)),
                    ..default()
                }
            ),
            line(220.0),
            (words(text(key!("titolo-motto")), 24.0, IVORY.with_alpha(0.86)), rim()),
            (Pulse, strong(text(key!("titolo-inizio")), 28.0, GOLD), rim(), start),
        ],
    ));
}

fn list(gap: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(60),
        top: px(0),
        bottom: px(0),
        justify_content: JustifyContent::Center,
        ..column(gap)
    }
}

/// The choices below each other. Each keeps its number, whether the one before it is there or not.
fn entries<const N: usize>(list: &mut Parent, choices: [(Key, Action, bool); N]) {
    for (index, (label, action, is_there)) in choices.into_iter().enumerate() {
        if is_there {
            entry(list, index, label, action);
        }
    }
}

/// Where the summary of a game stands beside a list.
fn beside() -> Node {
    Node {
        position_type: PositionType::Absolute,
        right: px(64),
        bottom: px(64),
        ..default()
    }
}

pub fn menu(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    side_shade(sheet, Dark::Left, 0.97, 90.0);
    let saved = facts.to_continue();
    let choices = [
        (key!("menu-continua"), Action::Continue, saved.is_some()),
        (key!("menu-nuova"), Action::New, true),
        (key!("menu-opzioni"), Action::Open(Page::Options), true),
        (key!("menu-superpoteri"), Action::Open(Page::Powers), true),
        (key!("menu-comandi"), Action::Open(Page::Controls), true),
        (key!("menu-riconoscimenti"), Action::Open(Page::Credits), true),
        // A page in the browser is closed by the browser.
        (key!("menu-esci"), Action::Quit, cfg!(not(target_arch = "wasm32"))),
    ];
    sheet.spawn((list(4.0), slide, Pickable::IGNORE)).with_children(|list| {
        list.spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(16),
                margin: UiRect::bottom(px(4)),
                ..default()
            },
            Pickable::IGNORE,
            children![
                symbol(Symbol::Emblem, 60.0, GOLD),
                (strong(text(key!("titolo")), 38.0, IVORY), rim()),
            ],
        ));
        list.spawn((
            Node {
                height: px(14),
                ..default()
            },
            Pickable::IGNORE,
        ));
        entries(list, choices);
    });
    sheet.spawn((beside(), Pickable::IGNORE)).with_children(|place| {
        let title = key!("partita-titolo");
        match (&saved, *facts.trouble) {
            (Some(game), SaveTrouble::Restored) => summary(place, title, game, Some(key!("partita-copia"))),
            (Some(game), SaveTrouble::TooNew) => summary(place, title, game, Some(key!("partita-senza"))),
            (Some(game), _) => summary(place, title, game, None),
            (None, SaveTrouble::TooNew) => warning(place, key!("partita-recente"), key!("partita-recente-testo")),
            (None, SaveTrouble::Lost) => warning(place, key!("partita-rovinata"), key!("partita-rovinata-testo")),
            (None, _) => {}
        }
    });
    hints(sheet, Some(key!("aiuto-scegli")), None);
}

pub fn pause(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    super::shade(sheet, 0.60);
    side_shade(sheet, Dark::Left, 0.97, 90.0);
    sheet.spawn((list(4.0), slide, Pickable::IGNORE)).with_children(|list| {
        heading(list, key!("pausa-titolo"));
        let choices = [
            (key!("pausa-riprendi"), Action::Resume, true),
            (key!("pausa-salva"), Action::Save, facts.can_save()),
            (key!("pausa-scheda"), Action::Open(Page::Sheet), true),
            (key!("pausa-mappa"), Action::Open(Page::Map), true),
            (key!("menu-opzioni"), Action::Open(Page::Options), true),
            (key!("menu-superpoteri"), Action::Open(Page::Powers), true),
            (key!("menu-comandi"), Action::Open(Page::Controls), true),
            (key!("pausa-menu"), Action::Leave, true),
        ];
        entries(list, choices);
        let note = if facts.can_save() {
            key!("pausa-nota")
        } else {
            key!("partita-senza")
        };
        list.spawn((
            words(text(note), 16.0, MIST),
            Node {
                max_width: px(366),
                margin: UiRect::new(px(24), px(0), px(6), px(0)),
                ..default()
            },
        ));
    });
    if let Some(progress) = facts.running() {
        sheet.spawn((beside(), Pickable::IGNORE)).with_children(|place| {
            summary(place, key!("partita-titolo"), progress, None);
        });
    }
    hints(sheet, Some(key!("aiuto-scegli")), Some(key!("aiuto-riprendi")));
}
