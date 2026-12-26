//! The signs of light that tell a player what to do. The poses say the same, but in the shade of the forest and from afar he sees the light
//! first:
//!
//! - The yellow star before the eyes begins with every warning and flares up right before the blow: now is the moment to dodge.
//! - The azure star over the head shines as long as an enemy stands open: strike now, every blow counts double.
//! - A ring on the ground and a ray in the air show where the blow will come: do not stand there. They stop when the enemy no longer follows.

use std::f32::consts::PI;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use ts_ai::{LANDS, Mood};

/// Share of the warning after which it flares up.
const FLARE: f32 = 0.72;
/// Radius as a share of the distance to the camera, so that it is seen from everywhere, and its limits in metres.
const SPREAD: f32 = 0.055;
const SIZES: (f32, f32) = (0.22, 0.85);
/// Right before the eye the smallest star would still fill the picture and hide the hero. No star is larger than this share of the distance.
const LARGEST: f32 = 0.16;
/// So much farther from the middle of the body than the eyes, in metres: before the head, also when it looks to the side.
const BEFORE: f32 = 0.35;
/// Seen from behind it stands behind the back, so far from the middle as a multiple of the radius of the body: outside its longest part.
const BACK: f32 = 3.2;

/// The azure star: metres over the head, its size as above, and how high it stands in the picture at most, as a share of the distance. Whoever is
/// very tall or very near would carry it out of the picture.
const OVER: f32 = 0.35;
const OPEN_SPREAD: f32 = 0.06;
const OPEN_SIZES: (f32, f32) = (0.24, 0.95);
const HIGHEST: f32 = 0.30;

/// Share of a warning after which ring and ray stand still, as in `ts_ai`. From then on they are brighter: get out of there.
const FIXED: f32 = 0.8;
/// Linear light of ring and ray.
const DANGER: Vec3 = vec3(4.4, 0.46, 0.05);
const RAY: Vec3 = vec3(4.6, 0.16, 0.10);
const HOT: Vec3 = vec3(9.0, 4.2, 2.6);
/// Sides of a ring, metres by which it lies over the ground, and height of the curtain of light at its edge. Without that nobody would see it from
/// afar or between ferns.
const SIDES: u32 = 48;
const LIFT: f32 = 0.07;
const CURTAIN: f32 = 0.42;
/// Height of the crown of light when it breaks out of the ground.
const CROWN: f32 = 1.9;

/// A star of four long and four short rays, 1 m in radius. It is bright in the middle and black at the tips, which adds nothing.
pub fn mesh() -> Mesh {
    const RAYS: u32 = 8;
    let at = |step: u32, radius: f32| {
        let turn = PI * step as f32 / RAYS as f32;
        [radius * turn.sin(), radius * turn.cos(), 0.0]
    };
    let (mut places, mut colors, mut corners) = (vec![[0.0; 3]], vec![[1.0; 4]], Vec::new());
    for step in 0..2 * RAYS {
        // Tips on the even steps, the corners between them on the odd ones.
        let (radius, light) = match step % 4 {
            0 => (1.0, 0.0),
            2 => (0.42, 0.0),
            _ => (0.13, 0.35),
        };
        places.push(at(step, radius));
        colors.push([light, light, light, 1.0]);
        corners.extend([0, step + 1, (step + 1) % (2 * RAYS) + 1]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; places.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(corners))
}

/// The star of an opening: the same with a ring around it, like a target. So nobody has to tell yellow from azure.
pub fn open_mesh() -> Mesh {
    let mut canvas = Canvas::default();
    let mut star = mesh();
    if let (Some(VertexAttributeValues::Float32x3(places)), Some(VertexAttributeValues::Float32x4(colors))) = (
        star.attribute(Mesh::ATTRIBUTE_POSITION),
        star.attribute(Mesh::ATTRIBUTE_COLOR),
    ) {
        canvas.places.extend_from_slice(places);
        canvas.colors.extend_from_slice(colors);
    }
    if let Some(Indices::U32(corners)) = star.indices() {
        canvas.corners.extend_from_slice(corners);
    }
    let circle = |radius: f32| move |turn: Vec2| (turn * radius).extend(0.0);
    let glow = Vec3::splat(0.75);
    canvas.band(circle(0.54), Vec3::ZERO, circle(0.62), glow);
    canvas.band(circle(0.62), glow, circle(0.70), glow);
    canvas.band(circle(0.70), glow, circle(0.80), Vec3::ZERO);
    canvas.write(&mut star, Vec3::Z);
    star
}

pub fn material() -> StandardMaterial {
    light(vec3(5.0, 2.3, 0.55))
}

pub fn open_material() -> StandardMaterial {
    light(vec3(0.22, 1.75, 5.6))
}

/// Ring and ray bring their colours with them.
pub fn canvas_material() -> StandardMaterial {
    light(Vec3::ONE)
}

/// All signs are made of the same light, so they share one pipeline, and the first of them does not make the game wait.
fn light(color: Vec3) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgb(color.x, color.y, color.z),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        // It shines through the mist.
        fog_enabled: false,
        ..default()
    }
}

/// Where the gleam of an enemy is seen by a camera, in the space of the body like `eyes`, or `None` if it does not shine. `radius`: of the
/// body. `share`: how much of the warning is over.
///
/// It lies on the line from the camera to the eyes, and the body never covers it: an enemy that attacks from between the camera and the
/// hero warns as clearly as any other.
pub fn place(
    eyes: Vec3,
    radius: f32,
    mood: Mood,
    share: f32,
    body: &Transform,
    camera: &Transform,
) -> Option<Transform> {
    let Mood::Windup(_) = mood else { return None };
    let eyes = body.transform_point(eyes);
    let way = camera.translation - eyes;
    let far = way.length();
    let way = way / far.max(0.01);
    // Out of a ball around the middle of the body at the height of the eyes. From the front that is right before the eyes.
    let from = eyes - Vec3::new(body.translation.x, eyes.y, body.translation.z);
    let along = from.dot(way);
    let ball = from.length().max(BACK * radius * smooth(-along)) + BEFORE;
    let out = (along * along + ball * ball - from.length_squared()).sqrt() - along;
    let out = out.min(0.75 * far);
    let far = far - out;
    // It grows slowly at first. The flare lasts until the blow begins.
    let flare = ((share - FLARE) / (1.0 - FLARE)).clamp(0.0, 1.0);
    let size = (SPREAD * far).clamp(SIZES.0, SIZES.1) * (0.35 * (share / 0.2).min(1.0) + 1.0 * flare.sqrt());
    let size = size.min(LARGEST * far);
    let at = eyes + way * out;
    let back = body.rotation.inverse();
    Some(Transform {
        translation: back * (at - body.translation),
        rotation: back * camera.rotation * Quat::from_rotation_z(0.5 * share),
        scale: Vec3::splat(size.max(1e-3)),
    })
}

/// Where the azure star of an open enemy is seen by a camera, in the space of its body. `top`: height of the body, `left`: seconds until it has
/// got up again.
pub fn over((top, radius): (f32, f32), (age, left): (f32, f32), body: &Transform, camera: &Transform) -> Transform {
    let head = body.translation + Vec3::Y * (top + OVER);
    let mut seen = camera.rotation.inverse() * (head - camera.translation);
    seen.y = seen.y.min(HIGHEST * -seen.z.min(-0.5));
    let way = camera.rotation * -seen;
    let far = way.length();
    // Nearer than the body, or a tall one would hide what was moved down before it.
    let out = (1.6 * radius + 0.3).min(0.6 * far);
    let at = camera.translation - way * (1.0 - out / far.max(0.01));
    // It beats, and it shrinks when the time is nearly over. It is never too small to be seen before that.
    let beat = 1.0 + 0.14 * (age * 11.0).sin();
    let size = (OPEN_SPREAD * (far - out)).clamp(OPEN_SIZES.0, OPEN_SIZES.1);
    let size = size.min(LARGEST * (far - out)) * beat * (0.45 + (left / 0.3).min(1.0) * 0.55);
    let back = body.rotation.inverse();
    Transform {
        translation: back * (at - body.translation),
        rotation: back * camera.rotation * Quat::from_rotation_z(0.9 * age),
        scale: Vec3::splat(size),
    }
}

/// Everything that shows where a blow will come. All of it is one mesh, so it costs one draw call however many enemies warn at once.
#[derive(Default)]
pub struct Canvas {
    places: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    corners: Vec<u32>,
    /// In the world. All places are measured from here.
    center: Vec3,
}

impl Canvas {
    /// Begins anew around this place.
    pub fn begin(&mut self, center: Vec3) {
        self.places.clear();
        self.colors.clear();
        self.corners.clear();
        self.center = center;
    }

    pub fn is_empty(&self) -> bool {
        self.corners.is_empty()
    }

    pub fn center(&self) -> Vec3 {
        self.center
    }

    fn point(&mut self, at: Vec3, light: Vec3) -> u32 {
        self.places.push((at - self.center).to_array());
        self.colors.push(light.extend(1.0).to_array());
        self.places.len() as u32 - 1
    }

    fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        self.corners.extend([a, b, c, a, c, d]);
    }

    /// A band between two circles. They say where their point in a direction is.
    fn band(&mut self, inner: impl Fn(Vec2) -> Vec3, from: Vec3, outer: impl Fn(Vec2) -> Vec3, to: Vec3) {
        let first = self.places.len() as u32;
        for step in 0..SIDES {
            let turn = Vec2::from_angle(2.0 * PI * step as f32 / SIDES as f32);
            self.point(inner(turn), from);
            self.point(outer(turn), to);
        }
        for step in 0..SIDES {
            let (this, next) = (first + 2 * step, first + 2 * ((step + 1) % SIDES));
            self.quad([this, this + 1, next + 1, next]);
        }
    }

    /// Where something is about to break out of the ground, for an attack with this radius. A disc grows in the ring, and the blow comes when it
    /// fills it. `ground` knows the height at a place.
    pub fn ring(&mut self, mark: Vec3, radius: f32, mood: Mood, share: f32, ground: impl Fn(f32, f32) -> f32) {
        let (light, full, crown) = match mood {
            Mood::Windup(_) if share < FIXED => (0.75, share / FIXED * 0.85, 0.0),
            Mood::Windup(_) => (1.35, 0.85 + 0.15 * (share - FIXED) / (1.0 - FIXED), 0.0),
            Mood::Strike(_) if share < LANDS => (2.0, 1.0, 0.0),
            Mood::Strike(_) => {
                let over = (share - LANDS) / (1.0 - LANDS);
                // It shoots up and sinks back.
                ((1.0 - over).powi(2) * 2.2, 1.0, (over / 0.12).min(1.0) * (1.0 - over))
            }
            _ => return,
        };
        let middle = ground(mark.x, mark.z);
        // Heights are asked for once around the edge. A ring is small enough to be even in between.
        let mut edge = [middle; SIDES as usize];
        for (step, height) in edge.iter_mut().enumerate() {
            let at = Vec2::from_angle(2.0 * PI * step as f32 / SIDES as f32) * radius;
            *height = ground(mark.x + at.x, mark.z + at.y);
        }
        let index = |turn: Vec2| {
            let step = turn.y.atan2(turn.x) / (2.0 * PI) * SIDES as f32;
            (step.round() as i32).rem_euclid(SIDES as i32) as usize
        };
        let circle = |out: f32, up: f32| {
            let edge = &edge;
            move |turn: Vec2| {
                let height = middle + (edge[index(turn)] - middle) * (out / radius);
                vec3(mark.x + turn.x * out, height + LIFT + up, mark.z + turn.y * out)
            }
        };
        let light = DANGER * light;
        // The disc, with its front in the light.
        let front = radius * full;
        self.band(circle(0.0, 0.0), light * 0.05, circle(0.7 * front, 0.0), light * 0.10);
        self.band(circle(0.7 * front, 0.0), light * 0.10, circle(front, 0.0), light * 0.42);
        // The edge.
        let thin = 0.05 * radius;
        self.band(
            circle(radius - 2.4 * thin, 0.0),
            Vec3::ZERO,
            circle(radius - thin, 0.0),
            light,
        );
        self.band(circle(radius - thin, 0.0), light, circle(radius, 0.0), light);
        self.band(circle(radius, 0.0), light, circle(radius + 0.8 * thin, 0.0), Vec3::ZERO);
        // The curtain over it, and the crown when it breaks out.
        let spike = |turn: Vec2| {
            let step = index(turn) as f32;
            let high = 0.5 + 0.5 * (step * 2.4).sin() * (step * 5.1).cos();
            CURTAIN + CROWN * crown * high * if (step as u32).is_multiple_of(2) { 1.0 } else { 0.3 }
        };
        let top = |turn: Vec2| circle(radius * (1.0 + 0.12 * crown), spike(turn))(turn);
        self.band(circle(radius, 0.0), light * 0.55, top, Vec3::ZERO);
    }

    /// The way of a ray of this width: a thin line that aims while the enemy warns, and the ray itself from the moment of the blow.
    pub fn ray(&mut self, (from, to): (Vec3, Vec3), width: f32, mood: Mood, share: f32, eye: Vec3) {
        match mood {
            Mood::Windup(_) => {
                let light = if share < FIXED { 0.45 + 0.4 * share } else { 1.7 };
                let wide = |at: Vec3| 0.010 + 0.0022 * at.distance(eye);
                self.beam((from, to), (|at| 3.6 * wide(at), RAY * light * 0.22), eye);
                self.beam((from, to), (wide, RAY * light), eye);
                self.spot(to, 0.16 + 0.012 * to.distance(eye), RAY * light, eye);
            }
            Mood::Strike(_) if share >= LANDS => {
                // It is there at once and becomes thinner at the end.
                let over = (share - LANDS) / (1.0 - LANDS);
                let thick = width * (1.0 - over * over);
                self.beam((from, to), (|_| 1.25 * thick, RAY * 0.8), eye);
                self.beam((from, to), (|at| 0.5 * thick + 0.002 * at.distance(eye), HOT), eye);
                self.spot(from, 1.6 * thick, HOT * 0.8, eye);
                self.spot(to, 2.6 * thick, HOT, eye);
            }
            // Already fixed, about to burn.
            Mood::Strike(_) => self.ray((from, to), width, Mood::Windup(0), 1.0, eye),
            _ => {}
        }
    }

    /// A line of light that faces the eye. It is bright in the middle.
    fn beam(&mut self, (from, to): (Vec3, Vec3), (half, light): (impl Fn(Vec3) -> f32, Vec3), eye: Vec3) {
        const PIECES: u32 = 8;
        let along = (to - from).normalize_or(Vec3::Z);
        let first = self.places.len() as u32;
        for piece in 0..=PIECES {
            // Many pieces, or the width would be wrong where the line passes the eye.
            let at = from.lerp(to, piece as f32 / PIECES as f32);
            let side = along.cross(eye - at).try_normalize();
            let side = side.unwrap_or(along.any_orthonormal_vector()) * half(at);
            for (out, light) in [(-1.0, Vec3::ZERO), (0.0, light), (1.0, Vec3::ZERO)] {
                self.point(at + side * out, light);
            }
        }
        for piece in 0..PIECES {
            let at = first + 3 * piece;
            self.quad([at, at + 1, at + 4, at + 3]);
            self.quad([at + 1, at + 2, at + 5, at + 4]);
        }
    }

    /// A round light before whatever is there.
    fn spot(&mut self, at: Vec3, radius: f32, light: Vec3, eye: Vec3) {
        const ROUND: u32 = 12;
        let way = eye - at;
        let far = way.length();
        let toward = way / far.max(0.01);
        let at = at + toward * 0.45_f32.min(0.3 * far);
        let (right, up) = toward.any_orthonormal_pair();
        let middle = self.point(at, light);
        for step in 0..ROUND {
            let turn = Vec2::from_angle(2.0 * PI * step as f32 / ROUND as f32) * radius;
            self.point(at + right * turn.x + up * turn.y, Vec3::ZERO);
        }
        for step in 0..ROUND {
            self.corners
                .extend([middle, middle + 1 + step, middle + 1 + (step + 1) % ROUND]);
        }
    }

    /// Puts it into the mesh that is drawn. After the first times this needs no new memory.
    pub fn write(&self, mesh: &mut Mesh, normal: Vec3) {
        fn put<T: Clone>(all: &mut Vec<T>, new: &[T]) {
            all.clear();
            all.extend_from_slice(new);
        }
        if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
            normals.clear();
            normals.resize(self.places.len(), normal.to_array());
        }
        if let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            put(places, &self.places);
        }
        if let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
            put(colors, &self.colors);
        }
        if let Some(Indices::U32(corners)) = mesh.indices_mut() {
            put(corners, &self.corners);
        }
    }
}

/// The mesh that a [`Canvas`] is written into, again and again. Until then it has one point, as the engine complains about empty ones.
pub fn canvas_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32; 3]])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]])
        .with_inserted_indices(Indices::U32(vec![0; 3]))
}

/// From 0 to 1 while an enemy turns its back to the camera. `turned`: metres by which the eyes are farther from the camera than the middle
/// of the body.
fn smooth(turned: f32) -> f32 {
    let share = (turned / 0.3 + 0.5).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_is_seen_from_afar_and_tells_the_moment_of_the_blow() {
        let body = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        let eyes = vec3(0.0, 0.7, -0.7);
        for far in [4.0, 12.0, 20.0] {
            let camera = body.translation + body.forward() * far + Vec3::Y * 2.0;
            let camera = Transform::from_translation(camera).looking_at(body.translation, Vec3::Y);
            let shown = |share: f32| {
                let place = place(eyes, 0.55, Mood::Windup(0), share, &body, &camera);
                body * place.unwrap_or_else(|| panic!("no warning"))
            };
            let (early, late) = (shown(0.3), shown(0.98));
            assert!(late.scale.x > 2.5 * early.scale.x, "no flare");
            // Radius on a picture of 720 lines with a view of 60 degrees.
            let distance = late.translation.distance(camera.translation);
            let lines = 360.0 * late.scale.x / (30.0_f32.to_radians().tan() * distance);
            assert!((20.0..90.0).contains(&lines), "{lines:.0} lines from {far} m");
            // It looks at the player and stands before the eyes.
            assert!(late.forward().dot(*camera.forward()) > 0.999);
            let eyes = body.transform_point(eyes);
            assert!(late.translation.distance(eyes) < 0.4 && distance < eyes.distance(camera.translation) - 0.3);
        }
        // From every side it is outside the body, and in the picture always right at the eyes.
        for step in 0..72 {
            let around = Quat::from_rotation_y(PI * step as f32 / 36.0) * vec3(0.0, 2.2, 5.0);
            let camera = Transform::from_translation(body.translation + around).looking_at(body.translation, Vec3::Y);
            let star =
                body * place(eyes, 0.55, Mood::Windup(0), 0.9, &body, &camera).unwrap_or_else(|| panic!("no warning"));
            let from = star.translation - body.translation;
            let is_behind = around.dot(*body.forward()) < -3.0;
            assert!(
                from.length() > if is_behind { 1.9 } else { 1.05 },
                "inside the body at step {step}: {from}"
            );
            let [seen, eyes] =
                [star.translation, body.transform_point(eyes)].map(|at| (at - camera.translation).normalize());
            assert!(seen.dot(eyes) > 0.99999, "beside the eyes at step {step}");
        }
        for mood in [Mood::Chase, Mood::Strike(0), Mood::Reel] {
            assert_eq!(place(eyes, 0.55, mood, 0.5, &body, &Transform::default()), None);
        }
    }

    #[test]
    fn the_star_of_an_opening_is_in_the_picture_and_before_the_body_from_every_side() {
        let body = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        for (top, radius) in [(0.9, 0.55), (2.3, 0.6), (4.2, 1.5)] {
            for far in [3.0, 4.0, 12.0, 20.0] {
                for step in 0..24 {
                    // As the player sees it: from a little above the hero, looking slightly down.
                    let around = Quat::from_rotation_y(PI * step as f32 / 12.0) * vec3(0.0, 2.1, far);
                    let camera = body.translation + around;
                    let camera =
                        Transform::from_translation(camera).looking_at(body.translation + Vec3::Y * 1.2, Vec3::Y);
                    let star = body * over((top, radius), (0.7, 0.5), &body, &camera);
                    let seen = camera.rotation.inverse() * (star.translation - camera.translation);
                    let high = (seen.y + star.scale.x) / -seen.z;
                    assert!(
                        seen.z < -0.5 && high < 30_f32.to_radians().tan(),
                        "out of the picture: {seen}"
                    );
                    let out = (star.translation - body.translation).with_y(0.0).length();
                    let height = star.translation.y - body.translation.y;
                    assert!(
                        height > top + 0.05 || out > radius,
                        "in the body at {far} m, {height} m high and {out} m from its middle"
                    );
                    // Radius on a picture of 720 lines with a view of 60 degrees.
                    let lines = 360.0 * star.scale.x / (30_f32.to_radians().tan() * -seen.z);
                    assert!((24.0..120.0).contains(&lines), "{lines:.0} lines from {far} m");
                }
            }
        }
        // It never vanishes before the time is over.
        let camera = Transform::from_xyz(0.0, 2.0, 12.0);
        let size = |left: f32| over((2.0, 0.6), (0.0, left), &Transform::IDENTITY, &camera).scale.x;
        assert!(size(0.001) > 0.2 && size(0.001) < 0.6 * size(1.0));
    }

    #[test]
    fn right_before_the_eye_no_star_hides_the_hero() {
        // Somebody between the camera and the hero.
        for far in [0.8, 1.5, 2.5] {
            let camera = Transform::from_xyz(0.0, 1.6, far).looking_at(vec3(0.0, 1.0, -4.0), Vec3::Y);
            for turn in 0..12 {
                let body = Transform::from_rotation(Quat::from_rotation_y(PI * turn as f32 / 6.0));
                let warning = place(vec3(0.0, 0.7, -0.6), 0.55, Mood::Windup(0), 1.0, &body, &camera);
                let opening = over((0.9, 0.55), (0.143, 0.5), &body, &camera);
                for star in [warning.unwrap_or_else(|| panic!("no warning")), opening] {
                    let star = body * star;
                    // Radius on a picture of 720 lines with a view of 60 degrees.
                    let distance = star.translation.distance(camera.translation);
                    let lines = 360.0 * star.scale.x / (30_f32.to_radians().tan() * distance);
                    assert!((20.0..120.0).contains(&lines), "{lines:.0} lines from {far} m");
                }
            }
        }
    }

    /// Everything with some light in it, in the world: place and brightness.
    fn lit(canvas: &Canvas) -> Vec<(Vec3, f32)> {
        assert!(
            canvas
                .corners
                .iter()
                .all(|corner| (*corner as usize) < canvas.places.len())
        );
        canvas
            .places
            .iter()
            .zip(&canvas.colors)
            .map(|(at, light)| (Vec3::from_array(*at) + canvas.center, light[0]))
            .filter(|(_, light)| *light > 0.0)
            .collect()
    }

    #[test]
    fn a_ring_lies_on_the_ground_around_the_mark_and_fills_until_the_blow() {
        let ground = |x: f32, z: f32| 0.6 * (0.5 * x).sin() + 0.4 * (0.6 * z).cos();
        let mark = vec3(40.0, ground(40.0, -7.0), -7.0);
        let radius = 1.6;
        let mut canvas = Canvas::default();
        let mut draw = |mood: Mood, share: f32| {
            canvas.begin(vec3(39.0, 0.0, -9.0));
            canvas.ring(mark, radius, mood, share, ground);
            lit(&canvas)
        };
        let mut last = (0.0, 0.0);
        for share in [0.05, 0.3, 0.6, 0.79, 0.85, 1.0] {
            let all = draw(Mood::Windup(0), share);
            for (at, _) in &all {
                let up = at.y - ground(at.x, at.z);
                let out = at.distance(mark.with_y(at.y));
                assert!((0.0..0.2).contains(&up), "{up} m over the ground");
                assert!(out < radius + 0.01, "{out} m from the mark");
            }
            // The brightest line is the edge of the danger.
            let brightest = all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).expect("a ring");
            let edge = brightest.0.distance(mark.with_y(brightest.0.y));
            assert!((edge - radius).abs() < 0.1, "the edge is {edge} m from the mark");
            // Inside of it a disc grows.
            let outs = all.iter().map(|(at, _)| at.distance(mark.with_y(at.y)));
            let disc = outs.filter(|out| *out < 0.94 * radius).fold(0.0, f32::max);
            let full = if share > 0.9 { radius } else { disc };
            assert!(full >= last.0 && brightest.1 >= last.1, "it shrinks at {share}");
            last = (full, brightest.1);
        }
        let highest = |all: &[(Vec3, f32)]| all.iter().map(|(at, _)| at.y - mark.y).fold(0.0, f32::max);
        assert!(highest(&draw(Mood::Strike(0), 0.2)) < 0.7);
        assert!(
            draw(Mood::Strike(0), 0.999).iter().all(|(_, light)| *light < 0.01),
            "it is still there"
        );
        for mood in [Mood::Chase, Mood::Recover, Mood::Reel] {
            assert!(draw(mood, 0.5).is_empty(), "{mood:?}");
        }
    }

    #[test]
    fn a_ray_aims_as_a_thin_line_and_burns_as_wide_as_it_hits() {
        let (from, to, eye) = (vec3(0.0, 1.5, 0.0), vec3(3.0, 0.9, -14.0), vec3(4.0, 2.4, -18.0));
        let width = 0.35;
        let mut canvas = Canvas::default();
        // How far from the line the light reaches at most, and how bright it is.
        let mut draw = |mood: Mood, share: f32| {
            canvas.begin(from);
            canvas.ray((from, to), width, mood, share, eye);
            let all = lit(&canvas);
            for end in [from, to] {
                let near = all.iter().map(|(at, _)| at.distance(end)).fold(f32::MAX, f32::min);
                assert!(all.is_empty() || near < 0.01, "it ends {near} m from {end}");
            }
            let along = (to - from).normalize();
            let wide = canvas.places.iter().map(|at| {
                let at = Vec3::from_array(*at);
                (at - along * at.dot(along)).length()
            });
            // Without the light at the end.
            let line = wide.take(27).fold(0.0, f32::max);
            (line, all.iter().map(|(_, light)| *light).fold(0.0, f32::max))
        };
        let (aims, fixed) = (draw(Mood::Windup(0), 0.5), draw(Mood::Windup(0), 0.9));
        assert!(aims.0 < 0.25 && fixed.0 < 0.25 && fixed.1 > 1.5 * aims.1);
        assert_eq!(draw(Mood::Strike(0), 0.2).1, fixed.1, "it burns before the blow");
        let burns = draw(Mood::Strike(0), 0.4);
        assert!(burns.0 > width && burns.0 < 2.0 * width && burns.1 > fixed.1);
        assert!(draw(Mood::Strike(0), 0.99).0 < 0.2, "it does not go out");
        assert_eq!(draw(Mood::Recover, 0.1).1, 0.0);
    }

    #[test]
    fn a_canvas_is_drawn_again_without_new_memory() {
        let (mut canvas, mut mesh) = (Canvas::default(), canvas_mesh());
        let mut draw = |share: f32| {
            canvas.begin(Vec3::ZERO);
            canvas.ring(Vec3::X, 1.6, Mood::Windup(0), share, |_, _| 0.0);
            canvas.write(&mut mesh, Vec3::Y);
            assert_eq!(mesh.count_vertices(), canvas.places.len());
            let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("no places");
            };
            (places.as_ptr(), places.len())
        };
        let first = draw(0.1);
        assert_eq!(first, draw(0.9));
        let star = open_mesh();
        assert!(star.count_vertices() > 17 && star.indices().is_some());
    }
}
