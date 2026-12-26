//! `ts_ui` (engine): every screen except the display during the game: loading, title, menus, choice of the hero, options, lists,
//! questions, defeat and ending. All of it works with the keys alone, with the pointer alone, and with the fingers on a phone or a tablet.
//!
//! - The next screen: a value in [`flow::Page`], what it shows in `pages`, and an [`flow::Action`] that opens it. Keys, pointer, focus,
//!   sounds and the way back come by themselves. On a phone (`screen::Form::is_small`) there is less room, and a `fingers::list` scrolls.
//! - The next option: a value in `options::Choice`, what it changes, and its texts. The next hero, power or difficulty appears by itself.
//! - Colours, letters, symbols: `look`. Texts: `assets/i18n/it/ui.ftl`.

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
        map::build(app);
        flow::build(app);
        app.add_systems(
            Update,
            // From what the player does to what is shown, all within one frame.
            (
                (screen::fit, items::use_keys, fingers::feel, fingers::roll).chain(),
                (flow::act, options::apply).chain(),
                (flow::follow_game, flow::pause, flow::ask_about_conflict).chain(),
                (flow::choose_hero, map::paint, pages::show, pages::play).chain(),
                (pages::map::follow_the_view, items::shine, fingers::glow).chain(),
                (figure::present, curtain::draw, loading::draw).chain(),
            )
                .chain()
                .in_set(ShowSet::Interface),
        );
    }
}
