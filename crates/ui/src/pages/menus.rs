//! Title, main menu and pause.

use bevy::prelude::*;
use ts_contracts::SaveTrouble;
use ts_i18n::{Key, key, text};

use super::motion::{Pulse, Slide};
use super::{ENDS, Facts, Parent, column, entry, full, heading, hints, line, row, side_shade, summary, warning};
use crate::flow::{Action, Page};
use crate::items::Item;
use crate::look::{self, Dark, GOLD, IVORY, MIST, Symbol, rim, strong, symbol, words};
use crate::screen::Form;

/// Name of the game over the living forest. A click anywhere is as good as Enter.
pub fn title(sheet: &mut Parent, form: Form) {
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
        padding: UiRect::top(px(form.pick(92, 44))),
        ..full()
    };
    let start = Node {
        position_type: PositionType::Absolute,
        bottom: px(form.pick(76, 40)),
        ..default()
    };
    let begin = if form.is_touch {
        key!("titolo-tocca")
    } else {
        key!("titolo-inizio")
    };
    let item = Item {
        index: 0,
        action: Action::Enter,
    };
    sheet.spawn((
        item,
        whole,
        children![
            symbol(Symbol::Emblem, form.pick(128.0, 88.0), GOLD),
            (
                strong(text(key!("titolo")), form.pick(84.0, 62.0), IVORY),
                rim(),
                // Half the screen of a phone breaks both lines.
                TextLayout::justify(Justify::Center),
                Node {
                    margin: UiRect::top(px(10)),
                    ..default()
                }
            ),
            line(220.0),
            // It stands where the haze between the trunks is brightest.
            (
                Node {
                    padding: UiRect::axes(px(form.pick(90.0, 60.0)), px(form.pick(9.0, 6.0))),
                    ..default()
                },
                look::dark(Dark::Middle, 0.62),
                children![(
                    words(text(key!("titolo-motto")), form.pick(24.0, 21.0), IVORY),
                    rim(),
                    TextLayout::justify(Justify::Center)
                )],
            ),
            (Pulse, strong(text(begin), 28.0, GOLD), rim(), start),
        ],
    ));
}

fn list(form: Form, gap: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(form.pick(60.0, ENDS)),
        top: px(0),
        bottom: px(0),
        justify_content: JustifyContent::Center,
        ..column(gap)
    }
}

/// The choices below each other, on a phone two in a line. Each keeps its number, whether the one before it is there or not.
fn entries<const N: usize>(list: &mut Parent, form: Form, choices: [(Key, Action, bool); N]) {
    let node = Node {
        flex_wrap: FlexWrap::Wrap,
        // One pixel more than two of them need: on every fifth screen their widths, rounded to its pixels, add up to more than their sum.
        max_width: px(form.pick(390, 2 * 204 + 8 + 1)),
        column_gap: px(8),
        row_gap: px(form.pick(4, 8)),
        ..default()
    };
    list.spawn((node, Pickable::IGNORE)).with_children(|list| {
        for (index, (label, action, is_there)) in choices.into_iter().enumerate() {
            if is_there {
                entry(list, form, index, label, action);
            }
        }
    });
}

/// Where the summary of a game stands beside a list.
fn beside(form: Form) -> Node {
    if form.is_small {
        return Node {
            position_type: PositionType::Absolute,
            right: px(ENDS),
            top: px(0),
            bottom: px(0),
            ..row(0.0)
        };
    }
    Node {
        position_type: PositionType::Absolute,
        right: px(64),
        bottom: px(64),
        ..default()
    }
}

/// The browser closes its page, and on an iPhone or an iPad only the player closes an app: there the engine would take the window away and go on.
const CAN_QUIT: bool = cfg!(not(any(target_arch = "wasm32", target_os = "ios")));

pub fn menu(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    side_shade(sheet, Dark::Left, 0.97, 90.0);
    let saved = facts.to_continue();
    let choices = [
        (key!("menu-continua"), Action::Continue, saved.is_some()),
        (key!("menu-nuova"), Action::New, true),
        (key!("menu-opzioni"), Action::Open(Page::Options), true),
        (key!("menu-superpoteri"), Action::Open(Page::Powers), true),
        (key!("menu-comandi"), Action::Open(Page::Controls), true),
        (key!("menu-riconoscimenti"), Action::Open(Page::Credits), true),
        (key!("menu-esci"), Action::Quit, CAN_QUIT),
    ];
    sheet
        .spawn((list(form, 4.0), slide, Pickable::IGNORE))
        .with_children(|list| {
            list.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    margin: UiRect::bottom(px(4)),
                    ..default()
                },
                Pickable::IGNORE,
                children![
                    symbol(Symbol::Emblem, form.pick(60.0, 46.0), GOLD),
                    (strong(text(key!("titolo")), form.pick(38.0, 30.0), IVORY), rim()),
                ],
            ));
            list.spawn((
                Node {
                    height: px(14),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            entries(list, form, choices);
        });
    sheet.spawn((beside(form), Pickable::IGNORE)).with_children(|place| {
        let title = key!("partita-titolo");
        match (&saved, *facts.trouble) {
            (Some(game), SaveTrouble::Restored) => summary(place, form, title, game, Some(key!("partita-copia"))),
            (Some(game), SaveTrouble::TooNew) => summary(place, form, title, game, Some(key!("partita-senza"))),
            (Some(game), _) => summary(place, form, title, game, None),
            (None, SaveTrouble::TooNew) => warning(place, form, key!("partita-recente"), key!("partita-recente-testo")),
            (None, SaveTrouble::Lost) => {
                warning(place, form, key!("partita-rovinata"), key!("partita-rovinata-testo"));
            }
            (None, _) => {}
        }
    });
    hints(sheet, form, Some(key!("aiuto-scegli")), None);
}

pub fn pause(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    super::shade(sheet, 0.60);
    side_shade(sheet, Dark::Left, 0.97, 90.0);
    let place = list(form, 4.0);
    sheet.spawn((place, slide, Pickable::IGNORE)).with_children(|list| {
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
        entries(list, form, choices);
        let note = if facts.can_save() {
            key!("pausa-nota")
        } else {
            key!("partita-senza")
        };
        list.spawn((
            words(text(note), 16.0, MIST),
            Node {
                max_width: px(form.pick(366, 400)),
                margin: UiRect::new(px(form.pick(24, 4)), px(0), px(6), px(0)),
                ..default()
            },
        ));
    });
    if let Some(progress) = facts.running() {
        sheet.spawn((beside(form), Pickable::IGNORE)).with_children(|place| {
            summary(place, form, key!("partita-titolo"), progress, None);
        });
    }
    // For fingers the first one of the choices leads back.
    let back = (!form.is_touch).then_some(key!("aiuto-riprendi"));
    hints(sheet, form, Some(key!("aiuto-scegli")), back);
}
