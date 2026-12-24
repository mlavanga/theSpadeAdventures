//! The shade of the forest.
//!
//! While the camera moves, blocks change their level of detail. If their shade changed with them, spots of sunlight would jump around
//! the hero. So the picture and the shade are kept apart: what throws shade are twins that only the sun sees, and a block can be drawn
//! at one level and throw the shade of another. Which level that is, the data say (see `ts_worldgen::Level`). The leaves always throw
//! that of the same level, whose twins are cards of their own ([`ts_flora::Cover`]). All that is solid has one twin together, of nothing but
//! places ([`ts_flora::Parts::solid`]), because every one costs a draw call. A twin is there only while its shade can fall on something in
//! view.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::light::CascadeShadowConfig;
use bevy::prelude::*;
use ts_contracts::{MainCamera, SHADE_LAYER};
use ts_flora::Layer;
use ts_worldgen::Level;

use crate::stream::Streamer;

/// Sine of the lowest angle above the horizon at which the sun is followed. Shade would come from too far away. A lower sun gets to
/// see all twins that are there.
const LOWEST: f32 = 0.2;
/// Metres by which more is taken for visible than there is.
const MARGIN: f32 = 1.0;

/// What throws its shade together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Caster {
    /// All that is solid.
    Solid,
    Leaves,
}

impl Caster {
    pub const ALL: [Self; 2] = [Self::Solid, Self::Leaves];

    /// Whether it throws shade at a level of detail.
    pub fn casts(self, level: &Level) -> bool {
        match self {
            Self::Solid => Layer::ALL.iter().any(|layer| layer.casts(level)),
            Self::Leaves => level.shade.is_some(),
        }
    }
}

/// A mesh that only the sun sees.
#[derive(Component, Clone, Copy, Debug)]
#[require(RenderLayers::layer(SHADE_LAYER))]
pub(crate) struct Shade {
    pub block: usize,
    pub level: usize,
    pub caster: Caster,
}

/// Where shade is seen, and from where it falls there.
#[derive(Resource, Default)]
pub(crate) struct Sunlight {
    /// How far towards the sun something is that throws its shade here, for every metre of its height.
    pub slope: Vec2,
    /// Distance from the camera up to which shade is seen. 0 without a sun.
    pub reach: f32,
    seen: Seen,
}

/// The part of the view in which shade is drawn: its extent along a few directions. All but the last one are at right angles to the
/// light, so a thing and its shade have the same place along them. The last one points to the sun.
#[derive(Default)]
struct Seen([Extent; AXES]);

const AXES: usize = 10;

#[derive(Clone, Copy, Default)]
struct Extent {
    along: Vec3,
    from: f32,
    to: f32,
}

impl Seen {
    /// A pyramid from the eye to four corners, as far as it is above the lowest ground.
    fn new(eye: Vec3, corners: [Vec3; 4], to_sun: Vec3, lowest: f32) -> Self {
        let next = |i: usize| corners[(i + 1) % 4];
        let sides: [(Vec3, Vec3); 8] = std::array::from_fn(|i| {
            if i < 4 {
                (eye, corners[i])
            } else {
                (corners[i - 4], next(i - 4))
            }
        });
        let directions = [
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            corners[0] - eye,
            corners[1] - eye,
            corners[2] - eye,
            corners[3] - eye,
            corners[1] - corners[0],
            corners[2] - corners[1],
        ];
        let mut extents = [Extent::default(); AXES];
        for (i, extent) in extents.iter_mut().enumerate() {
            let across = directions.get(i).map(|way| way.cross(to_sun).normalize_or_zero());
            extent.along = across.unwrap_or(to_sun);
            (extent.from, extent.to) = (f32::MAX, f32::MIN);
        }
        for (a, b) in sides {
            let (high, low) = if a.y > b.y { (a, b) } else { (b, a) };
            if high.y <= lowest {
                continue;
            }
            // Where this side goes into the ground.
            let share = if low.y < lowest {
                (high.y - lowest) / (high.y - low.y)
            } else {
                1.0
            };
            for point in [high, high.lerp(low, share)] {
                for extent in &mut extents {
                    let at = extent.along.dot(point);
                    extent.from = extent.from.min(at - MARGIN);
                    extent.to = extent.to.max(at + MARGIN);
                }
            }
        }
        // Whatever is nearer to the sun throws its shade there, however far away it is.
        extents[AXES - 1].to = f32::MAX;
        Self(extents)
    }
}

impl Sunlight {
    /// Whether the shade of a box can fall on something in view. Never wrong when it says no.
    fn reaches(&self, center: Vec3, half: Vec3) -> bool {
        self.seen.0.iter().all(|extent| {
            let (middle, wide) = (extent.along.dot(center), extent.along.abs().dot(half));
            middle + wide >= extent.from && middle - wide <= extent.to
        })
    }
}

/// Finds out where shade is seen, and lets every sun see the twins.
pub(crate) fn follow(
    mut commands: Commands,
    mut sunlight: ResMut<Sunlight>,
    streamer: Option<Res<Streamer>>,
    suns: Query<(&Transform, &DirectionalLight, &CascadeShadowConfig)>,
    blind: Query<Entity, (With<DirectionalLight>, Without<RenderLayers>)>,
    camera: Query<(&Transform, &Projection), With<MainCamera>>,
) {
    for sun in &blind {
        commands
            .entity(sun)
            .insert(RenderLayers::from_layers(&[0, SHADE_LAYER]));
    }
    let suns = suns.iter().filter(|(_, light, _)| light.shadow_maps_enabled);
    let mut suns = suns.filter_map(|(place, _, shadow)| Some((*place.back(), *shadow.bounds.last()?)));
    let sun = suns.find(|(to_sun, _)| to_sun.y > LOWEST);
    let (Some(streamer), Some((to_sun, depth)), Ok((eye, projection))) = (streamer, sun, camera.single()) else {
        *sunlight = Sunlight::default();
        return;
    };
    let [.., a, b, c, d] = projection.get_frustum_corners(0.0, -depth);
    let corners = [a, b, c, d].map(Vec3::from);
    *sunlight = Sunlight {
        slope: to_sun.xz() / to_sun.y,
        reach: corners.map(Vec3::length).into_iter().fold(0.0, f32::max),
        seen: Seen::new(
            eye.translation,
            corners.map(|corner| eye.transform_point(corner)),
            to_sun,
            streamer.lowest(),
        ),
    };
}

/// Shows the sun what it needs to see.
pub(crate) fn show_twins(
    streamer: Option<Res<Streamer>>,
    sunlight: Res<Sunlight>,
    mut twins: Query<(&Shade, &Aabb, &Transform, &mut Visibility)>,
) {
    let Some(streamer) = streamer else {
        return;
    };
    for (shade, bounds, place, mut visibility) in &mut twins {
        let center = place.translation + Vec3::from(bounds.center);
        let is_seen = streamer.level_of_shade(shade.block, shade.caster) == Some(shade.level)
            && sunlight.reaches(center, bounds.half_extents.into());
        visibility.set_if_neq(if is_seen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_core::Rng;

    /// Rays from everywhere in view to the sun: whatever box they meet has to be among those that are shown to the sun.
    #[test]
    fn nothing_that_throws_shade_into_the_view_is_left_out() {
        let mut rng = Rng::new(3, "shade");
        let (mut met, mut left_out) = (0, 0);
        for _ in 0..300 {
            let eye = Transform::from_xyz(rng.range(-50.0, 50.0), rng.range(1.0, 20.0), rng.range(-50.0, 50.0))
                .looking_to(rng.heading() + Vec3::Y * rng.range(-0.8, 0.5), Vec3::Y);
            let to_sun = (rng.heading() + Vec3::Y * rng.range(0.3, 3.0)).normalize();
            let corners = [(36.0, -20.0), (36.0, 20.0), (-36.0, 20.0), (-36.0, -20.0)];
            let corners = corners.map(|(x, y)| eye.transform_point(Vec3::new(x, y, -36.0)));
            let sunlight = Sunlight {
                seen: Seen::new(eye.translation, corners, to_sun, 0.0),
                ..default()
            };
            for _ in 0..200 {
                let half = Vec3::new(rng.range(1.0, 16.0), rng.range(1.0, 28.0), rng.range(1.0, 16.0));
                let center = Vec3::new(rng.range(-120.0, 120.0), half.y, rng.range(-120.0, 120.0));
                let is_shown = sunlight.reaches(center, half);
                left_out += usize::from(!is_shown);
                for _ in 0..40 {
                    // A place in view, and what is there between it and the sun.
                    let far = corners[0]
                        .lerp(corners[1], rng.unit())
                        .lerp(corners[3].lerp(corners[2], rng.unit()), rng.unit());
                    let place = eye.translation.lerp(far, rng.unit());
                    let above = place + to_sun * rng.range(0.0, 120.0);
                    if place.y >= 0.0 && (above - center).abs().cmple(half).all() {
                        assert!(is_shown, "the box at {center} with {half} shades {place}");
                        met += 1;
                    }
                }
            }
        }
        assert!(met > 500, "{met} rays met a box");
        assert!(left_out > 20_000, "only {left_out} of 60000 boxes are left out");
    }
}
