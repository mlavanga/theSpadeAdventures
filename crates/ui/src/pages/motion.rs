//! Small movements of a page: it slides in, words breathe, darkness rises. And how long nobody can have read it.

use bevy::prelude::*;

use super::{Parent, full};
use crate::look::{approach, rim_of};

/// Comes in while the page appears.
#[derive(Component)]
#[require(UiTransform)]
pub struct Slide {
    /// The share of the way that is left
    left: f32,
    /// Where it comes from
    from: Vec2,
}

/// Pixels and seconds of that way.
const WAY: f32 = 34.0;
const SLIDES: f32 = 0.24;

impl Slide {
    /// From the left. A page that is only drawn again stays where it is.
    pub fn new(is_new: bool) -> Self {
        Self {
            left: if is_new { 1.0 } else { 0.0 },
            from: Vec2::NEG_X * WAY,
        }
    }

    /// From below
    pub fn up(self) -> Self {
        Self {
            from: Vec2::Y * WAY,
            ..self
        }
    }
}

/// On a page that has just been drawn, the seconds in which nobody can have read a word of it. Until then it takes neither keys nor clicks
/// (`items::Sight`), so that whoever presses twice skips nothing.
#[derive(Component)]
pub struct Glance(pub f32);

impl Glance {
    pub fn is_over(&self) -> bool {
        self.0 <= 0.0
    }
}

/// Words that breathe slowly.
#[derive(Component)]
pub struct Pulse;

/// Darkness that comes from the edges within so many seconds, for the two ends of a game.
#[derive(Component)]
pub struct Rise {
    /// How dark each stop of the gradient becomes
    full: [f32; 2],
    share: f32,
    seconds: f32,
}

/// Appears after so many seconds.
#[derive(Component)]
pub struct Later(f32);

/// Until everything that can be chosen is there, the page takes neither keys nor clicks (`items::Sight`).
pub fn later(seconds: f32) -> impl Bundle {
    let visibility = if seconds > 0.0 {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    (Later(seconds), visibility)
}

/// Colours in the middle and at the edge. A page that is only drawn again does not rise again.
pub fn rise(sheet: &mut Parent, middle: Color, edge: Color, seconds: f32) {
    let stops = [(middle, 5), (edge, 95)].map(|(color, place)| ColorStop::new(color.with_alpha(0.0), percent(place)));
    let gradient = RadialGradient {
        stops: stops.to_vec(),
        ..default()
    };
    let rise = Rise {
        full: [middle.alpha(), edge.alpha()],
        share: 0.0,
        seconds,
    };
    sheet.spawn((rise, full(), BackgroundGradient::from(gradient), Pickable::IGNORE));
}

pub fn play(
    time: Res<Time<Real>>,
    mut slides: Query<(&mut Slide, &mut UiTransform)>,
    mut glances: Query<&mut Glance>,
    mut pulses: Query<(&mut TextColor, &mut TextShadow), With<Pulse>>,
    mut rises: Query<(&mut Rise, &mut BackgroundGradient)>,
    mut laters: Query<(&mut Later, &mut Visibility)>,
) {
    let delta = time.delta_secs();
    for (mut slide, mut transform) in &mut slides {
        if slide.left > 0.0 {
            slide.left = (slide.left - delta / SLIDES).max(0.0);
            let way = slide.from * slide.left * slide.left;
            transform.translation = Val2::px(way.x, way.y);
        }
    }
    for mut glance in &mut glances {
        if !glance.is_over() {
            glance.0 -= delta;
        }
    }
    for (mut color, mut rim) in &mut pulses {
        let share = 0.72 + 0.28 * (time.elapsed_secs() * 2.2).sin();
        color.0.set_alpha(share);
        *rim = rim_of(share);
    }
    for (mut rise, mut gradient) in &mut rises {
        if rise.share < 1.0 {
            rise.share = approach(rise.share, 1.0, delta, rise.seconds);
            if let Some(Gradient::Radial(gradient)) = gradient.0.first_mut() {
                for (stop, full) in gradient.stops.iter_mut().zip(rise.full) {
                    stop.color.set_alpha(full * rise.share);
                }
            }
        }
    }
    for (mut later, mut visibility) in &mut laters {
        if later.0 > 0.0 {
            later.0 -= delta;
            if later.0 <= 0.0 {
                *visibility = Visibility::Inherited;
            }
        }
    }
}
