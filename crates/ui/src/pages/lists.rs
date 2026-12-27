//! Pages that are only read: controls, credits.

use bevy::prelude::*;
use ts_core::{Control, HeroId};
use ts_i18n::{Key, key, text};

use super::{Facts, Parent, Slide, column, heading, hints, keyboard, page, plate, row, shade, small};
use crate::fingers::list;
use crate::look::{GOLD, IVORY, MIST, NIGHT, Symbol, blank_cap, keys, strong, symbol, words};
use crate::screen::Form;

/// What fingers do while the game runs: on the left where they touch the forest, on the right the buttons.
pub fn gestures(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    let game = facts.running();
    shade(sheet, 0.90);
    let hero = game.map_or(HeroId::ALL[0], |game| game.hero);
    let [one, two] = hero.powers().map(Symbol::Power);
    let forest: [(Sign, Key); 6] = [
        (Sign::Stick, key!("tocco-corri")),
        (Sign::Finger, key!("tocco-terreno")),
        (Sign::Finger, key!("tocco-liana")),
        (Sign::Finger, key!("tocco-nemico")),
        (Sign::Drag, key!("tocco-visuale")),
        (Sign::Pinch, key!("tocco-zoom")),
    ];
    let glass: [(Sign, Key); 7] = [
        (Sign::Button(Symbol::Weapon(hero.weapons()[0])), key!("tocco-azione")),
        (Sign::Pair([one, two]), key!("tocco-poteri")),
        (Sign::Button(Symbol::Dodge), key!("tocco-schiva")),
        (Sign::Button(Symbol::Weapon(hero.weapons()[1])), key!("tocco-armi")),
        (Sign::Button(Symbol::Flask), key!("tocco-linfa")),
        (Sign::Pair([Symbol::Map, Symbol::Sheet]), key!("tocco-pagine")),
        (Sign::Button(Symbol::Marker), key!("tocco-viaggio")),
    ];
    let halves = |page: &mut Parent| {
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(form.pick(20, 12)),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            for rows in [&forest[..], &glass[..]] {
                both.spawn(plate(Node {
                    width: form.pick(px(560), auto()),
                    flex_grow: form.pick(0.0, 1.0),
                    flex_basis: form.pick(auto(), px(0)),
                    padding: UiRect::axes(px(form.pick(20, 14)), px(10)),
                    ..column(0.0)
                }))
                .with_children(|half| {
                    for (sign, about) in rows {
                        gesture(half, form, *sign, *about);
                    }
                });
            }
        });
    };
    if form.is_small {
        small(sheet, slide, key!("comandi-titolo"), |page| {
            list(page, &facts.rolled, column(0.0), halves);
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("comandi-titolo"));
        halves(page);
    });
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
}

/// A small drawing of what a finger does or of what it touches.
#[derive(Clone, Copy)]
enum Sign {
    /// The thumb that has pushed the stick
    Stick,
    Finger,
    /// A finger, and arrows to both sides
    Drag,
    /// Two fingers that move apart
    Pinch,
    /// One of the round buttons of the display
    Button(Symbol),
    Pair([Symbol; 2]),
}

/// A round spot with a rim: a fingertip, a ring, or a button.
fn disc(parent: &mut Parent, size: f32, ground: Color, edge: Color, inside: Option<Symbol>) {
    let node = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(1.5)),
        border_radius: BorderRadius::all(percent(50)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let mut disc = parent.spawn((node, BackgroundColor(ground), BorderColor::all(edge), Pickable::IGNORE));
    if let Some(inside) = inside {
        disc.with_child(symbol(inside, 0.62 * size, GOLD));
    }
}

fn gesture(half: &mut Parent, form: Form, sign: Sign, about: Key) {
    let line = Node {
        min_height: px(form.pick(64, 62)),
        padding: UiRect::vertical(px(3)),
        ..row(14.0)
    };
    let tip = |parent: &mut Parent| disc(parent, 24.0, IVORY.with_alpha(0.75), IVORY, None);
    let arrow = |parent: &mut Parent, degrees: f32| {
        let turned = UiTransform::from_rotation(Rot2::degrees(degrees));
        parent.spawn((symbol(Symbol::Chevron, 15.0, GOLD), turned));
    };
    half.spawn((line, Pickable::IGNORE)).with_children(|line| {
        let place = Node {
            width: px(92),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            ..row(5.0)
        };
        line.spawn((place, Pickable::IGNORE)).with_children(|place| match sign {
            Sign::Stick => {
                let ring = Node {
                    width: px(50),
                    height: px(50),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(percent(50)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                };
                place
                    .spawn((ring, BorderColor::all(IVORY.with_alpha(0.5)), Pickable::IGNORE))
                    .with_children(tip);
            }
            Sign::Finger => {
                let ring = Node {
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(percent(50)),
                    padding: UiRect::all(px(5)),
                    ..default()
                };
                place
                    .spawn((ring, BorderColor::all(GOLD.with_alpha(0.7)), Pickable::IGNORE))
                    .with_children(tip);
            }
            Sign::Drag => {
                arrow(place, 180.0);
                tip(place);
                arrow(place, 0.0);
            }
            Sign::Pinch => {
                arrow(place, 180.0);
                tip(place);
                tip(place);
                arrow(place, 0.0);
            }
            Sign::Button(inside) => disc(place, 48.0, NIGHT, IVORY.with_alpha(0.4), Some(inside)),
            Sign::Pair(both) => {
                for inside in both {
                    disc(place, 42.0, NIGHT, IVORY.with_alpha(0.4), Some(inside));
                }
            }
        });
        let about_node = Node {
            flex_shrink: 1.0,
            ..default()
        };
        line.spawn((words(text(about), form.pick(17.0, 16.0), IVORY), about_node));
    });
}

/// The pointer on the left, the keys on the right: always those that the player has chosen himself.
pub fn controls(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    shade(sheet, 0.90);
    let settings = &facts.options.0;
    let on_mouse = |label: Key| vec![text(label).into_owned()];
    let pointer = [
        (on_mouse(keys::CLICK), key!("comando-corri")),
        (on_mouse(keys::CLICK), key!("comando-bersaglio")),
        (on_mouse(keys::CLICK), key!("comando-salta")),
        (on_mouse(keys::CLICK), key!("comando-scala")),
        (on_mouse(keys::CLICK), key!("comando-persona")),
        (on_mouse(keys::CLICK), key!("comando-lontano")),
        (on_mouse(key!("comandi-clic-destro")), key!("comando-schiva")),
        (on_mouse(keys::DRAG), key!("comando-visuale")),
        (on_mouse(key!("comandi-rotella")), key!("comando-zoom")),
    ];
    let all = |control: Control| keyboard::labels(settings, control);
    let one = |control: Control| keyboard::label(settings, control);
    let ways = [Control::Avanti, Control::Sinistra, Control::Indietro, Control::Destra];
    let mut walk = ways.map(one).to_vec();
    // The arrows do the same, until somebody needs one of them elsewhere.
    if ways.iter().all(|way| settings.control_of(way.usual()[1]) == Some(*way)) {
        walk.push(text(key!("comandi-frecce")).into_owned());
    }
    let pair = |controls: [Control; 2]| controls.map(one).to_vec();
    let board = [
        (all(Control::Azione), key!("comando-azione")),
        (all(Control::PotereUno), key!("comando-potere-uno")),
        (all(Control::PotereDue), key!("comando-potere-due")),
        (pair([Control::ArmaUno, Control::ArmaDue]), key!("comando-armi")),
        (all(Control::Schiva), key!("comando-schiva")),
        (all(Control::Cura), key!("comando-linfa")),
        (walk, key!("comando-muovi")),
        (all(Control::Viaggio), key!("comando-viaggio")),
        (pair([Control::Mappa, Control::Scheda]), key!("comando-mappa")),
        (all(Control::Pausa), key!("comando-pausa")),
        (all(Control::Schermo), key!("comando-schermo")),
    ];
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("comandi-titolo"));
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(20),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            let [left, right] = facts.fits([164.0, 200.0], [194.0, 216.0]);
            for (width, rows) in [(left, &pointer[..]), (right, &board[..])] {
                both.spawn(plate(Node {
                    width: px(570),
                    padding: UiRect::axes(px(20), px(8)),
                    justify_content: JustifyContent::SpaceBetween,
                    ..column(0.0)
                }))
                .with_children(|half| {
                    for (caps, about) in rows {
                        command(half, width, caps, *about);
                    }
                });
            }
        });
    });
    hints(sheet, *facts.form, None, Some(key!("aiuto-indietro")));
}

fn command(half: &mut Parent, width: f32, caps: &[String], about: Key) {
    let line = Node {
        min_height: px(47),
        ..row(14.0)
    };
    half.spawn((line, Pickable::IGNORE)).with_children(|line| {
        let place = Node {
            min_width: px(width),
            flex_shrink: 0.0,
            ..row(5.0)
        };
        line.spawn((place, Pickable::IGNORE)).with_children(|place| {
            for label in caps {
                place.spawn((blank_cap(14.0), children![strong(label, 14.0, IVORY)]));
            }
        });
        line.spawn((
            words(text(about), 16.5, IVORY),
            Node {
                flex_shrink: 1.0,
                ..default()
            },
        ));
    });
}

pub fn credits(sheet: &mut Parent, slide: Slide, facts: &Facts) {
    let form = *facts.form;
    shade(sheet, 0.90);
    // An app has no folder beside it that somebody could open.
    let engine = if cfg!(any(target_os = "android", target_os = "ios")) {
        key!("riconoscimenti-motore-app")
    } else {
        key!("riconoscimenti-motore-testo")
    };
    let thanks = [
        (key!("riconoscimenti-gioco"), key!("riconoscimenti-gioco-testo")),
        (key!("riconoscimenti-motore"), engine),
        (key!("riconoscimenti-superfici"), key!("riconoscimenti-superfici-testo")),
        (key!("riconoscimenti-corpi"), key!("riconoscimenti-corpi-testo")),
        (key!("riconoscimenti-lettere"), key!("riconoscimenti-lettere-testo")),
        // Both stores want it in the game itself.
        (key!("riconoscimenti-privacy"), key!("riconoscimenti-privacy-testo")),
    ];
    let ground = Node {
        width: form.pick(px(820), percent(100)),
        padding: UiRect::axes(px(form.pick(40, 24)), px(form.pick(26, 18))),
        align_items: AlignItems::Center,
        ..column(15.0)
    };
    let names = |list: &mut Parent| {
        for (title, about) in thanks {
            list.spawn((
                Node {
                    align_items: AlignItems::Center,
                    ..column(4.0)
                },
                Pickable::IGNORE,
                children![
                    strong(text(title), 21.0, GOLD),
                    (words(text(about), 18.0, IVORY), TextLayout::justify(Justify::Center)),
                ],
            ));
        }
        list.spawn(words(text(key!("riconoscimenti-grazie")), 18.0, MIST));
    };
    if form.is_small {
        small(sheet, slide, key!("riconoscimenti-titolo"), |page| {
            list(page, &facts.rolled, column(0.0), |list| {
                list.spawn(plate(ground)).with_children(names);
            });
        });
        return;
    }
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("riconoscimenti-titolo"));
        page.spawn(plate(ground)).with_children(names);
    });
    hints(sheet, form, None, Some(key!("aiuto-indietro")));
}
