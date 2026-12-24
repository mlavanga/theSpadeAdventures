//! Meshes made in code: points with colour, finish and bones, and the simple parts that are put together from them.
//!
//! One enemy is one mesh with one material, so it costs one draw call. What differs from point to point is stored there: the
//! tint in the vertex colour, roughness, metal and glow in the second texture coordinate (`skin` has the texture for it).

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::maths;

/// What a surface looks like.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Linear colour.
    pub tint: Vec3,
    pub rough: f32,
    pub metal: f32,
    /// Above 0 it shines by itself. Roughness and metal do not count there.
    pub glow: f32,
}

impl Look {
    /// `tint` as in a painting program, from 0 to 255.
    pub fn new(tint: [u8; 3], rough: f32, metal: f32) -> Self {
        Self {
            tint: color(tint),
            rough,
            metal,
            glow: 0.0,
        }
    }

    pub fn glowing(tint: [u8; 3], glow: f32) -> Self {
        Self {
            glow,
            ..Self::new(tint, 0.2, 0.0)
        }
    }

    pub fn shaded(self, shade: f32) -> Self {
        Self {
            tint: self.tint * shade,
            ..self
        }
    }

    pub fn mix(self, other: Self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        Self {
            tint: self.tint.lerp(other.tint, share),
            rough: self.rough.lerp(other.rough, share),
            metal: self.metal.lerp(other.metal, share),
            glow: self.glow.lerp(other.glow, share),
        }
    }
}

/// Linear colour of an sRGB one.
pub fn color(tint: [u8; 3]) -> Vec3 {
    let linear = |part: u8| {
        let part = f32::from(part) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            maths::pow((part + 0.055) / 1.055, 2.4)
        }
    };
    Vec3::from(tint.map(linear))
}

/// Up to four bones and how much each of them moves a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    pub bones: [u16; 4],
    pub shares: [f32; 4],
}

impl Hold {
    pub fn by(bone: usize) -> Self {
        Self::between(bone, bone, 0.0)
    }

    /// Between two bones: `share` of the second one.
    pub fn between(one: usize, other: usize, share: f32) -> Self {
        Self {
            bones: [one as u16, other as u16, 0, 0],
            shares: [1.0 - share, share, 0.0, 0.0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub at: Vec3,
    pub normal: Vec3,
    pub look: Look,
    pub hold: Hold,
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub points: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}

/// A cross-section of a tube.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec3,
    pub radius: f32,
    pub hold: Hold,
}

impl Shape {
    pub fn point(&mut self, point: Point) -> u32 {
        self.points.push(point);
        self.points.len() as u32 - 1
    }

    /// Adds a triangle. Its front is where the normals of its corners point to, whatever their order.
    pub fn triangle(&mut self, [a, b, c]: [u32; 3]) {
        let [p, q, r] = [a, b, c].map(|i| self.points[i as usize]);
        let face = (q.at - p.at).cross(r.at - p.at);
        if face.length_squared() < 1e-14 {
            return;
        }
        let is_front = face.dot(p.normal + q.normal + r.normal) >= 0.0;
        self.triangles.push(if is_front { [a, b, c] } else { [a, c, b] });
    }

    pub fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        // The shorter diagonal bends less. In round and in square parts both are equally long, and there the last digit must not decide.
        let at = |i: u32| self.points[i as usize].at;
        if at(a).distance_squared(at(c)) <= 1.001 * at(b).distance_squared(at(d)) {
            self.triangle([a, b, c]);
            self.triangle([a, c, d]);
        } else {
            self.triangle([a, b, d]);
            self.triangle([b, c, d]);
        }
    }

    /// A tube through some rings. Both ends are closed.
    pub fn tube(&mut self, rings: &[Ring], sides: u32, look: impl Fn(Vec3, Vec3, f32) -> Look) {
        let mut before = Vec::with_capacity(sides as usize);
        let mut row = Vec::with_capacity(sides as usize);
        let mut across = Vec3::ZERO;
        let last = rings.len() - 1;
        for (index, ring) in rings.iter().enumerate() {
            let along = (rings[(index + 1).min(last)].at - rings[index.saturating_sub(1)].at).normalize_or(Vec3::Y);
            // Carried along from ring to ring, so that the tube does not twist.
            across = (across - along * across.dot(along))
                .try_normalize()
                .unwrap_or(along.any_orthonormal_vector());
            let other = along.cross(across);
            let share = index as f32 / last as f32;
            row.clear();
            for side in 0..sides {
                let turn = side as f32 / sides as f32 * TAU;
                let out = across * maths::cos(turn) + other * maths::sin(turn);
                let at = ring.at + out * ring.radius;
                row.push(self.point(Point {
                    at,
                    normal: out,
                    look: look(at, out, share),
                    hold: ring.hold,
                }));
            }
            for side in (0..sides as usize).filter(|_| index > 0) {
                let next = (side + 1) % sides as usize;
                self.quad([before[side], before[next], row[next], row[side]]);
            }
            if index == 0 || index == last {
                let normal = if index == 0 { -along } else { along };
                let tip = self.point(Point {
                    at: ring.at + normal * (0.35 * ring.radius),
                    normal,
                    look: look(ring.at, normal, share),
                    hold: ring.hold,
                });
                for side in 0..sides as usize {
                    self.triangle([row[side], row[(side + 1) % sides as usize], tip]);
                }
            }
            std::mem::swap(&mut before, &mut row);
        }
    }

    /// A pointed, curved horn: claw, tooth, fang, thorn. `bend` moves its middle aside.
    pub fn horn(&mut self, from: Vec3, to: Vec3, radius: f32, bend: Vec3, sides: u32, look: Look, hold: Hold) {
        // Small ones do not show their curve.
        let count = if sides > 4 { 5 } else { 3 };
        let rings: Vec<Ring> = (0..count)
            .map(|i| {
                let share = i as f32 / (count - 1) as f32;
                Ring {
                    at: from.lerp(to, share) + bend * (4.0 * share * (1.0 - share)),
                    radius: radius * maths::pow(1.0 - share, 0.8).max(0.04),
                    hold,
                }
            })
            .collect();
        self.tube(&rings, sides, |_, _, share| look.shaded(0.6 + 0.4 * share));
    }

    /// Turns an outline around an axis: `outline` holds distances along the axis and from it. Edges stay sharp.
    pub fn lathe(&mut self, place: Transform, outline: &[Vec2], sides: u32, hold: Hold, look: impl Fn(Vec3) -> Look) {
        for pair in outline.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let edge = to - from;
            // Points away from the axis on the left-hand side of the way.
            let slope = vec2(-edge.y, edge.x).normalize_or(Vec2::Y);
            let mut row = |distance: Vec2| -> Vec<u32> {
                (0..sides)
                    .map(|side| {
                        let turn = side as f32 / sides as f32 * TAU;
                        let out = vec3(maths::cos(turn), 0.0, maths::sin(turn));
                        let at = place * (out * distance.y + Vec3::Y * distance.x);
                        self.point(Point {
                            at,
                            normal: place.rotation * (out * slope.y + Vec3::Y * slope.x),
                            look: look(at),
                            hold,
                        })
                    })
                    .collect()
            };
            let (low, high) = (row(from), row(to));
            for side in 0..sides as usize {
                let next = (side + 1) % sides as usize;
                self.quad([low[side], low[next], high[next], high[side]]);
            }
        }
    }

    pub fn ball(&mut self, center: Vec3, radius: f32, sides: u32, hold: Hold, look: impl Fn(Vec3) -> Look) {
        let half = sides / 2;
        let rows: Vec<Vec<u32>> = (0..=half)
            .map(|row| {
                let tilt = row as f32 / half as f32 * TAU / 2.0;
                (0..sides)
                    .map(|side| {
                        let turn = side as f32 / sides as f32 * TAU;
                        let out = vec3(
                            maths::sin(tilt) * maths::cos(turn),
                            maths::cos(tilt),
                            maths::sin(tilt) * maths::sin(turn),
                        );
                        self.point(Point {
                            at: center + out * radius,
                            normal: out,
                            look: look(out),
                            hold,
                        })
                    })
                    .collect()
            })
            .collect();
        for pair in rows.windows(2) {
            for side in 0..sides as usize {
                let next = (side + 1) % sides as usize;
                self.quad([pair[0][side], pair[0][next], pair[1][next], pair[1][side]]);
            }
        }
    }

    /// A box with bevelled edges. `taper` shrinks its front side (−Z) to this share.
    pub fn slab(
        &mut self,
        place: Transform,
        half: Vec3,
        bevel: f32,
        taper: Vec2,
        hold: Hold,
        look: impl Fn(Vec3) -> Look,
    ) {
        let inner = (half - Vec3::splat(bevel)).max(Vec3::splat(1e-3));
        let narrow = |at: Vec3| {
            let share = 0.5 - 0.5 * at.z / half.z;
            vec3(at.x * 1.0.lerp(taper.x, share), at.y * 1.0.lerp(taper.y, share), at.z)
        };
        // Every corner has one point per side that meets there.
        let mut corners = [[[0_u32; 3]; 2]; 4];
        for (index, corner) in corners.iter_mut().flatten().enumerate() {
            let sign = |bit: usize| if index >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let signs = vec3(sign(0), sign(1), sign(2));
            for (axis, id) in corner.iter_mut().enumerate() {
                let normal = Vec3::AXES[axis] * signs[axis];
                let at = narrow(inner * signs + normal * (half[axis] - inner[axis]));
                let at = place * at;
                *id = self.point(Point {
                    at,
                    normal: place.rotation * normal,
                    look: look(at),
                    hold,
                });
            }
        }
        let corner = |x: usize, y: usize, z: usize, axis: usize| {
            corners[(x | y << 1 | z << 2) >> 1][(x | y << 1 | z << 2) & 1][axis]
        };
        let pick = |axis: usize, side: usize, u: usize, v: usize, of: usize| match axis {
            0 => corner(side, u, v, of),
            1 => corner(u, side, v, of),
            _ => corner(u, v, side, of),
        };
        for axis in 0..3 {
            for side in 0..2 {
                self.quad([
                    pick(axis, side, 0, 0, axis),
                    pick(axis, side, 1, 0, axis),
                    pick(axis, side, 1, 1, axis),
                    pick(axis, side, 0, 1, axis),
                ]);
            }
        }
        // Edges run along one axis between the faces of the two others.
        for (one, other) in [(0, 1), (0, 2), (1, 2)] {
            for signs in 0..4_usize {
                let (s, t) = (signs & 1, signs >> 1);
                let at = |end: usize, of: usize| {
                    let mut bits = [end; 3];
                    bits[one] = s;
                    bits[other] = t;
                    corner(bits[0], bits[1], bits[2], of)
                };
                self.quad([at(0, one), at(1, one), at(1, other), at(0, other)]);
            }
        }
        for index in 0..8_usize {
            let of = |axis| corner(index & 1, index >> 1 & 1, index >> 2, axis);
            self.triangle([of(0), of(1), of(2)]);
        }
    }

    /// Adds another shape in this size at a place. One bone holds all of it.
    pub fn add(&mut self, other: &Shape, center: Vec3, size: f32, hold: Hold) {
        let first = self.points.len() as u32;
        self.points.extend(other.points.iter().map(|point| Point {
            at: center + point.at * size,
            hold,
            ..*point
        }));
        self.triangles
            .extend(other.triangles.iter().map(|corners| corners.map(|i| first + i)));
    }

    /// The triangles by the side from which the painted surface is laid on them: along X, Y or Z, whichever they face the most. So no part needs
    /// a layout of its own.
    pub fn sides(&self) -> Sides {
        let mut sides = Sides::default();
        for corners in &self.triangles {
            let normal: Vec3 = corners.iter().map(|i| self.points[*i as usize].normal).sum();
            let facing = normal.abs();
            // The end of a square spike faces all three equally, and the last digit must not decide: the first one that is about as good as the
            // best gets it. No triangle of the bodies lies near this limit.
            let enough = 0.993 * facing.max_element();
            let side = (0..3).find(|side| facing[*side] > enough);
            sides[side.unwrap_or(0)].push(*corners);
        }
        sides
    }
}

/// Triangles that the surface is laid on along X, along Y and along Z.
pub type Sides = [Vec<[u32; 3]>; 3];

/// The mesh with everything that the material needs. `grain` is how often the surface repeats per metre. A point between two sides becomes two
/// corners. `None` if there are more of them than one enemy may have.
pub fn mesh(points: &[Point], sides: &Sides, grain: f32) -> Option<Mesh> {
    let count = points.len() * 5 / 4;
    let (mut positions, mut normals, mut colors) = (
        Vec::with_capacity(count),
        Vec::with_capacity(count),
        Vec::with_capacity(count),
    );
    let (mut uvs, mut finishes, mut tangents) = (
        Vec::with_capacity(count),
        Vec::with_capacity(count),
        Vec::with_capacity(count),
    );
    let (mut bones, mut shares) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut indices = Vec::with_capacity(3 * sides.iter().map(Vec::len).sum::<usize>());
    // Right and up in the picture.
    let layouts = [(Vec3::Z, Vec3::Y), (Vec3::X, Vec3::Z), (Vec3::X, Vec3::Y)];
    for (triangles, (right, up)) in sides.iter().zip(layouts) {
        let mut seen = vec![u16::MAX; points.len()];
        for corner in triangles.iter().flatten() {
            let known = &mut seen[*corner as usize];
            if *known == u16::MAX {
                *known = u16::try_from(positions.len()).ok().filter(|index| *index < u16::MAX)?;
                let point = &points[*corner as usize];
                let normal = point.normal.normalize_or(Vec3::Y);
                let level = right - normal * right.dot(normal);
                let tangent = if level.length_squared() > 1e-6 {
                    level.normalize()
                } else {
                    up
                };
                // Around 0 the last digit must not decide.
                let hand = if normal.cross(tangent).dot(up) > -1e-3 {
                    1.0
                } else {
                    -1.0
                };
                let look = &point.look;
                positions.push(point.at.to_array());
                normals.push(normal.to_array());
                uvs.push([point.at.dot(right) * grain, -point.at.dot(up) * grain]);
                finishes.push(crate::skin::finish(look).to_array());
                tangents.push(tangent.extend(hand).to_array());
                colors.push([look.tint.x, look.tint.y, look.tint.z, 1.0]);
                bones.push(point.hold.bones);
                shares.push(point.hold.shares);
            }
            indices.push(*known);
        }
    }
    // Only the graphics chip needs it. The engine keeps the bounds.
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, finishes);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(bones));
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, shares);
    mesh.insert_indices(Indices::U16(indices));
    Some(mesh)
}
