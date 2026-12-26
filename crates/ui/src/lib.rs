//! `ts_ui` (engine): every screen except the display during the game: loading, title, menus, choice of the hero, options, lists,
//! questions, defeat and ending. All of it works with the keys alone, with the pointer alone, and with the fingers on a phone or a tablet.
//!
//! - The next screen: a value in [`flow::Page`], what it shows in `pages`, and an [`flow::Action`] that opens it. Keys, pointer, focus,
//!   sounds and the way back come by themselves. On a phone (`screen::Form::is_small`) there is less room, and a `fingers::list` scrolls.
//! - The next option: a value in `options::Choice`, the section where it stands, what it changes, and its texts. The next hero, power, rank,
//!   control or difficulty appears by itself.
//! - Larger texts, for players who want them: the display grows as a whole (`screen::fit`), and on the pages every word (`screen::enlarge`).
//!   Whatever is new has to fit in both sizes.
//! - Colours, letters, symbols: `look`. Texts: `assets/i18n/it/ui.ftl`.

mod bindings;
mod curtain;
mod figure;
mod fingers;
mod flow;
mod items;
mod loading;
pub mod look;
mod map;
mod options;
mod pages;
mod screen;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use ts_contracts::ShowSet;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        look::build(app);
        screen::build(app);
        loading::build(app);
        curtain::build(app);
        items::build(app);
        fingers::build(app);
        options::build(app);
        bindings::build(app);
        map::build(app);
        flow::build(app);
        app.add_systems(
            Update,
            // From what the player does to what is shown, all within one frame.
            (
                (screen::fit, bindings::settle).chain(),
                (items::use_keys, fingers::feel, fingers::roll).chain(),
                (flow::act, options::apply, bindings::leave).chain(),
                (flow::follow_game, flow::pause, flow::ask_about_conflict).chain(),
                (flow::choose_hero, map::paint, pages::show, pages::play).chain(),
                (pages::map::follow_the_view, items::shine, fingers::glow).chain(),
                (figure::present, curtain::draw, loading::draw, screen::enlarge).chain(),
            )
                .chain()
                .in_set(ShowSet::Interface),
        );
    }
}
