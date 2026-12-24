//! Title, main menu and pause.

use bevy::prelude::*;
use ts_i18n::{key, text};

use super::motion::{Pulse, Slide};
use super::{Facts, Parent, column, entry, full, heading, hints, line, side_shade, summary};
use crate::flow::{Action, Page};
use crate::items::Item;
use crate::look::{GOLD, IVORY, MIST, NIGHT, Symbol, rim, strong, symbol, words};

/// Name of the game over the living forest. A click anywhere is as good as Enter.
pub fn title(sheet: &mut Parent) {
    let gradient = LinearGradient::to_bottom(vec![
        ColorStop::new(NIGHT.with_alpha(0.90), percent(0)),
        ColorStop::new(NIGHT.with_alpha(0.55), percent(45)),
        ColorStop::new(NIGHT.with_alpha(0.15), percent(70)),
        ColorStop::new(NIGHT.with_alpha(0.94), percent(100)),
    ]);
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
        BackgroundGradient::from(gradient),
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
    side_shade(sheet);
    let is_saved = facts.saved.0.is_some();
    let mut choices = vec![
        (key!("menu-nuova"), Action::New),
        (key!("menu-opzioni"), Action::Open(Page::Options)),
        (key!("menu-superpoteri"), Action::Open(Page::Powers)),
        (key!("menu-comandi"), Action::Open(Page::Controls)),
        (key!("menu-riconoscimenti"), Action::Open(Page::Credits)),
    ];
    if is_saved {
        choices.insert(0, (key!("menu-continua"), Action::Continue));
    }
    // A page in the browser is closed by the browser.
    if cfg!(not(target_arch = "wasm32")) {
        choices.push((key!("menu-esci"), Action::Quit));
    }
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
        for (index, (label, action)) in choices.into_iter().enumerate() {
            entry(list, index, label, action);
        }
    });
    if let Some(progress) = &facts.saved.0 {
        sheet.spawn((beside(), Pickable::IGNORE)).with_children(|place| {
            summary(place, key!("partita-titolo"), progress);
        });
    }
    hints(sheet, Some(key!("aiuto-scegli")), None);
}

pub fn pause(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    super::shade(sheet, 0.60);
    side_shade(sheet);
    sheet.spawn((list(4.0), slide, Pickable::IGNORE)).with_children(|list| {
        heading(list, key!("pausa-titolo"));
        let choices = [
            (key!("pausa-riprendi"), Action::Resume),
            (key!("pausa-salva"), Action::Save),
            (key!("menu-opzioni"), Action::Open(Page::Options)),
            (key!("menu-superpoteri"), Action::Open(Page::Powers)),
            (key!("menu-comandi"), Action::Open(Page::Controls)),
            (key!("pausa-menu"), Action::Leave),
        ];
        for (index, (label, action)) in choices.into_iter().enumerate() {
            entry(list, index, label, action);
        }
        list.spawn((
            words(text(key!("pausa-nota")), 16.0, MIST),
            Node {
                margin: UiRect::new(px(24), px(0), px(6), px(0)),
                ..default()
            },
        ));
    });
    if let Some(progress) = facts.running() {
        sheet.spawn((beside(), Pickable::IGNORE)).with_children(|place| {
            summary(place, key!("partita-titolo"), progress);
        });
    }
    hints(sheet, Some(key!("aiuto-scegli")), Some(key!("aiuto-riprendi")));
}
