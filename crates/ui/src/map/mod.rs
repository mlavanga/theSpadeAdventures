//! The map of the forest: a drawn sheet of paper that shows what the solid world knows, whatever its size. It is painted once per world, a few
//! milliseconds per frame as soon as the title is there, so that neither loading nor the game waits for it. `pages/map.rs` shows it.
//!
//! - The next place: an entry in `assets/data/map.ron`, if it is to have a colour or a sketch of its own.
//! - The next sketch: a value in [`style::Sketch`], and its strokes in `things.rs`.

mod chart;
mod drawing;
mod labels;
mod sheet;
mod style;
mod survey;
mod things;

use bevy::asset::RenderAssetUsages;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ts_contracts::{AppState, Phase, Realm, Vines};

use self::drawing::Drawing;
use self::style::{Style, style};

pub use self::chart::Chart;
pub use self::labels::{Badge, Name, Room, Spot, rooms_for, spread};

#[derive(Resource, Debug)]
pub struct Map {
    style: &'static Style,
    /// The finished picture of the forest.
    pub picture: Option<Handle<Image>>,
    /// The middles of the small drawings that no name should cover, as shares of its side.
    pub sketches: Vec<Vec2>,
    /// Whether a click on it sends the hero there.
    pub travels: bool,
}

pub fn build(app: &mut App) {
    app.insert_resource(Map::new())
        .init_resource::<crate::pages::map::View>();
}

impl Map {
    pub fn new() -> Self {
        Self::with(style())
    }

    fn with(style: &'static Style) -> Self {
        Self {
            style,
            picture: None,
            sketches: Vec::new(),
            travels: style.travels,
        }
    }

    /// How the map of this forest lies over it.
    pub fn chart(&self, realm: &Realm) -> Chart {
        Chart::new(realm.solids.terrain().scale().x, self.style)
    }
}

/// Colour of the empty paper and of the pen.
pub fn paper() -> Color {
    color(style().paper)
}

pub fn pen() -> Color {
    color(style().ink)
}

fn color((red, green, blue): style::Paint) -> Color {
    Color::srgb(red / 255.0, green / 255.0, blue / 255.0)
}

/// Goes on with the picture.
pub fn paint(
    realm: Option<Res<Realm>>,
    vines: Option<Res<Vines>>,
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    mut map: ResMut<Map>,
    mut images: ResMut<Assets<Image>>,
    mut work: Local<Option<Drawing<'static>>>,
) {
    let Some(realm) = realm else { return };
    if realm.is_changed() {
        *work = Some(Drawing::new(&realm, map.style));
    }
    let Some(drawing) = work.as_mut().filter(|_| *state.get() != AppState::Loading) else {
        return;
    };
    let nothing = Vines::default();
    let vines = vines.as_deref().unwrap_or(&nothing);
    // While somebody plays, the game needs its time. In front of the menus and at rest there is more of it.
    let is_playing = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    let (in_play, at_rest) = map.style.slices;
    let slice = if is_playing { in_play } else { at_rest };
    let began = Instant::now();
    while began.elapsed().as_secs_f32() * 1000.0 < slice {
        if drawing.go_on(&realm, vines) {
            continue;
        }
        if let Some(drawing) = work.take() {
            let (pixels, sketches) = drawing.finished();
            map.picture = Some(images.add(image(map.style.side, pixels)));
            map.sketches = sketches;
        }
        return;
    }
}

fn image(side: usize, pixels: Vec<u8>) -> Image {
    let size = Extent3d {
        width: side as u32,
        height: side as u32,
        depth_or_array_layers: 1,
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    // Nobody reads it again once the graphics card has it.
    Image::new(
        size,
        TextureDimension::D2,
        pixels,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
impl Map {
    pub const SMALL: u32 = 144;

    /// The same on a sheet of [`Self::SMALL`] pixels, for tests that are not about the picture.
    pub fn small() -> Self {
        Self::with(Box::leak(Box::new(Style {
            side: Self::SMALL as usize,
            rim: 4.0,
            ..style().clone()
        })))
    }
}
