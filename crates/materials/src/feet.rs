//! The ground is darker under everybody who stands on it. In the shade, where nobody throws a shadow, he would seem to float without it.
//! `air.wesl` draws it together with the air.

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use ts_contracts::{Body, MainCamera, Person, Realm};
use ts_quality::graphics;

use super::air::AirMaterial;
use super::coat::coats;

/// A floor counts as the ground below somebody up to this height above his soles, in metres.
const STEP: f32 = 0.3;
/// So many get a dark place: those who are nearest to the camera. `air.wesl` knows this number.
pub const MOST: usize = 8;

/// See `air.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Feet {
    places: [Vec4; MOST],
    ground: [Vec4; MOST],
}

/// What is below somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Below {
    height: f32,
    /// How much it rises per metre along x and z.
    slope: Vec2,
}

impl Below {
    fn new(realm: &Realm, soles: Vec3) -> Self {
        let ground = |x: f32, z: f32| realm.solids.ground(soles.x + x, soles.z + z);
        let terrain = Self {
            height: ground(0.0, 0.0),
            slope: vec2(
                ground(STEP, 0.0) - ground(-STEP, 0.0),
                ground(0.0, STEP) - ground(0.0, -STEP),
            ) / (2.0 * STEP),
        };
        let floors =
            realm.solids.floors().iter().filter(|floor| {
                floor.center.y < soles.y + STEP && floor.center.xz().distance(soles.xz()) < floor.radius
            });
        floors.fold(terrain, |below, floor| {
            if floor.center.y > below.height {
                Self {
                    height: floor.center.y,
                    slope: Vec2::ZERO,
                }
            } else {
                below
            }
        })
    }
}

/// How dark it is below somebody at this height above the ground, from 0 to 1.
fn darkness(above: f32) -> f32 {
    let contact = graphics().light.contact;
    contact.strength * (1.0 - above.max(0.0) / contact.high).max(0.0)
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, stand.run_if(resource_exists::<Realm>));
}

fn stand(
    realm: Res<Realm>,
    bodies: Query<(Option<&Body>, &Transform), Or<(With<Body>, With<Person>)>>,
    cameras: Query<&Transform, With<MainCamera>>,
    mut materials: ResMut<Assets<AirMaterial>>,
    mut last: Local<Feet>,
) {
    let Ok(eye) = cameras.single().map(|camera| camera.translation) else {
        return;
    };
    let mut nearest = [(f32::MAX, Vec3::ZERO, 0.0); MOST];
    for (body, place) in &bodies {
        let mut one = (
            eye.distance_squared(place.translation),
            place.translation,
            // The people of the village have no body, because nothing can hurt them.
            body.map_or(coats().figures.wide, |body| body.mover.shape.radius),
        );
        for other in &mut nearest {
            if one.0 < other.0 {
                std::mem::swap(&mut one, other);
            }
        }
    }
    let mut feet = Feet::default();
    let wide = graphics().light.contact.wide;
    for (index, (_, soles, radius)) in nearest.iter().enumerate().filter(|(_, one)| one.0 < f32::MAX) {
        let below = Below::new(&realm, *soles);
        feet.places[index] = soles.with_y(below.height).extend(radius * wide);
        feet.ground[index] = below.slope.extend(darkness(soles.y - below.height)).extend(0.0);
    }
    // A change makes the engine prepare the material again, which is only worth it when somebody has moved.
    if feet != *last {
        *last = feet;
        for (_, material) in materials.iter_mut() {
            material.numbers.feet = feet;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_leaves_the_ground_takes_his_dark_place_with_him() {
        assert!(darkness(0.0) > 0.3);
        assert!(darkness(0.0) > darkness(0.4) && darkness(0.4) > darkness(0.9));
        assert_eq!(darkness(30.0), 0.0);
        assert_eq!(darkness(-0.1), darkness(0.0), "soles that are a little in the ground");
    }
}
