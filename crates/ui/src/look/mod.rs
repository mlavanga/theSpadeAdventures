//! How the interface looks: colours, letters, pictures of keys, symbols. This folder is compiled into `ts_ui` and into `ts_hud`, because
//! engine crates do not depend on each other.
//!
//! Sizes count for a screen of 1280 x 720. `ts_ui` scales everything with `UiScale`.

pub mod keyboard;
mod raster;
pub mod symbols;

use bevy::asset::uuid_handle;
use bevy::prelude::*;
use ts_i18n::{Key, key};

pub use symbols::{Dark, Symbol, dark, symbol};

pub const REGULAR: Handle<Font> = uuid_handle!("5b0c7c0e-3f0b-4f6e-9a57-6d5f0b8c2a01");
pub const BOLD: Handle<Font> = uuid_handle!("5b0c7c0e-3f0b-4f6e-9a57-6d5f0b8c2a02");

/// Accents and everything that is chosen.
pub const GOLD: Color = Color::srgb(0.96, 0.78, 0.40);
/// Text that has to be read.
pub const IVORY: Color = Color::srgb(0.96, 0.94, 0.88);
/// Text beside it.
pub const MIST: Color = Color::srgb(0.72, 0.75, 0.69);
/// Behind text.
pub const NIGHT: Color = Color::srgb(0.016, 0.032, 0.024);
pub const LIFE: Color = Color::srgb(0.80, 0.22, 0.17);
pub const ENERGY: Color = Color::srgb(0.20, 0.63, 0.72);
pub const DANGER: Color = Color::srgb(0.93, 0.36, 0.27);

/// Adds the letters and the symbols to the assets. It does no harm to call it from several crates.
pub fn build(app: &mut App) {
    let world = app.world_mut();
    if let Some(mut fonts) = world.get_resource_mut::<Assets<Font>>() {
        for (handle, letters) in [(REGULAR, ts_i18n::FONT_REGULAR), (BOLD, ts_i18n::FONT_BOLD)] {
            if !fonts.contains(&handle)
                && let Err(error) = fonts.insert(&handle, Font::from_bytes(letters.to_vec()))
            {
                error!("no letters: {error}");
            }
        }
    }
    if let Some(mut images) = world.get_resource_mut::<Assets<Image>>()
        && !images.contains(&symbols::ATLAS)
        && let Err(error) = images.insert(&symbols::ATLAS, symbols::atlas())
    {
        error!("no symbols: {error}");
    }
}

/// Words that only show and let the pointer through.
pub fn words(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    written(text.into(), REGULAR, size, color)
}

pub fn strong(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    written(text.into(), BOLD, size, color)
}

/// The size of some words for everybody who has not asked for larger ones.
#[derive(Component, Clone, Copy, Debug)]
pub struct Letters(pub f32);

/// Letters of this size are easy to read.
const READABLE: f32 = 24.0;

/// The size for players who want larger texts. What is small grows most, and nothing overtakes what was larger.
pub fn larger(size: f32) -> f32 {
    size + 0.4 * (READABLE - size).max(0.0)
}

/// Bold letters of exactly this size, for whoever has looked himself how large ones there is room for.
pub fn exact(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    plain(text.into(), BOLD, size, color)
}

fn written(text: String, font: Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (Letters(size), plain(text, font, size, color))
}

fn plain(text: String, font: Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font: font.into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Pickable::IGNORE,
    )
}

/// Dark rim that keeps words readable on any background.
pub fn rim() -> TextShadow {
    rim_of(1.0)
}

/// The rim of words that are visible only to this share. As dark as ever, it would stand there alone while they come and go.
pub fn rim_of(share: f32) -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::BLACK.with_alpha(0.75 * share),
    }
}

/// Ground and edge of a key.
pub const KEY: Color = Color::srgba(0.10, 0.12, 0.10, 0.92);
pub const KEY_EDGE: Color = Color::srgba(0.78, 0.74, 0.62, 0.85);

/// A picture of a key with what is written on it.
pub fn cap(label: Key, size: f32) -> impl Bundle {
    (blank_cap(size), children![strong(ts_i18n::text(label), size, IVORY)])
}

/// A picture of a key with nothing on it yet.
pub fn blank_cap(size: f32) -> impl Bundle {
    (
        cap_node(size),
        BackgroundColor(KEY),
        BorderColor::all(KEY_EDGE),
        Pickable::IGNORE,
    )
}

/// The shape of a key for letters of this size.
pub fn cap_node(size: f32) -> Node {
    Node {
        min_width: px(size * 1.9),
        height: px(size * 1.75),
        padding: UiRect::axes(px(size * 0.5), Val::ZERO),
        border: UiRect {
            bottom: px(3),
            ..UiRect::all(px(1.5))
        },
        border_radius: BorderRadius::all(px(size * 0.36)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        ..default()
    }
}

/// What is written on the keys of an Italian keyboard.
pub mod keys {
    use super::{Key, key};

    pub const ENTER: Key = key!("tasto-invio");
    pub const TAB: Key = key!("tasto-tab");
    pub const SHIFT: Key = key!("tasto-maiusc");
    pub const ESCAPE: Key = key!("tasto-esc");
    pub const SPACE: Key = key!("tasto-spazio");
    /// The primary button of the mouse, or a tap on the touchpad
    pub const CLICK: Key = key!("comandi-clic");
    /// Turns the view.
    pub const DRAG: Key = key!("comandi-trascina");
}

/// A colour between two others, both seen as light.
pub fn blend(from: Color, to: Color, share: f32) -> Color {
    from.mix(&to, share.clamp(0.0, 1.0))
}

/// Moves a value towards its goal, so that it takes `seconds` from 0 to 1.
pub fn approach(value: f32, goal: f32, delta: f32, seconds: f32) -> f32 {
    value + (goal - value).clamp(-delta / seconds, delta / seconds)
}
