//! Mesh builders of the scene generator. They use scalar arithmetic and `libm` only, so every target gets the same bits.

use bevy::{
    asset::RenderAssetUsages,
    math::{Vec2, Vec3},
    mesh::{Indices, Mesh, PrimitiveTopology, VertexAttributeValues, VertexFormat},
};
use std::f32::consts::TAU;

/// Tint times baked occlusion. Alpha stays opaque because the stock material multiplies it into its cut-off.
pub type Tint = [u8; 4];

pub fn tint(color: Vec3, occlusion: f32) -> Tint {
    let byte = |value: f32| (value * occlusion * 255.0).clamp(0.0, 255.0) as u8;
    [byte(color.x), byte(color.y), byte(color.z), 255]
}

#[derive(Clone, Default)]
pub struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<Tint>,
    pub indices: Vec<u16>,
}

/// One cross-section of a tube.
#[derive(Clone, Copy)]
pub struct Ring {
    pub center: Vec3,
    pub radius: f32,
    /// Texture coordinate along the tube.
    pub v: f32,
}

impl Geometry {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, color: Tint) -> u16 {
        let index = self.positions.len();
        assert!(index < usize::from(u16::MAX), "a chunk mesh must fit 16-bit indices");
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.uvs.push(uv.to_array());
        self.colors.push(color);
        index as u16
    }

    /// A square height field around the origin.
    pub fn terrain(
        &mut self,
        quads: u16,
        size: f32,
        height: impl Fn(f32, f32) -> f32,
        color: impl Fn(f32, f32) -> Tint,
    ) {
        let first = self.positions.len() as u16;
        let step = size / f32::from(quads);
        for row in 0..=quads {
            for column in 0..=quads {
                let (x, z) = (
                    f32::from(column) * step - size / 2.0,
                    f32::from(row) * step - size / 2.0,
                );
                let slope_x = height(x + 0.5, z) - height(x - 0.5, z);
                let slope_z = height(x, z + 0.5) - height(x, z - 0.5);
                let normal = Vec3::new(-slope_x, 1.0, -slope_z).normalize();
                self.vertex(
                    Vec3::new(x, height(x, z), z),
                    normal,
                    Vec2::new(x, z) / 3.0,
                    color(x, z),
                );
            }
        }
        for row in 0..quads {
            for column in 0..quads {
                let a = first + row * (quads + 1) + column;
                let b = a + quads + 1;
                self.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }

    /// A round tube through `rings`. `shape` scales the radius by height and angle, `color` tints by position and normal.
    pub fn tube(
        &mut self,
        rings: &[Ring],
        sides: u16,
        repeat_u: f32,
        shape: impl Fn(Vec3, f32) -> f32,
        color: impl Fn(Vec3, Vec3) -> Tint,
    ) {
        let first = self.positions.len() as u16;
        let along =
            |i: usize| (rings[(i + 1).min(rings.len() - 1)].center - rings[i.saturating_sub(1)].center).normalize();
        let start = along(0);
        let helper = if start.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let mut side = start.cross(helper).normalize();
        for (i, ring) in rings.iter().enumerate() {
            let axis = along(i);
            side = (side - axis * side.dot(axis)).normalize();
            let other = axis.cross(side);
            for k in 0..=sides {
                let turn = f32::from(k) / f32::from(sides);
                let angle = turn * TAU;
                let normal = side * libm::cosf(angle) + other * libm::sinf(angle);
                let position = ring.center + normal * (ring.radius * shape(ring.center, angle));
                self.vertex(
                    position,
                    normal,
                    Vec2::new(turn * repeat_u, ring.v),
                    color(position, normal),
                );
            }
        }
        for i in 0..rings.len() as u16 - 1 {
            for k in 0..sides {
                let a = first + i * (sides + 1) + k;
                let d = a + sides + 1;
                self.indices.extend([a, a + 1, d + 1, a, d + 1, d]);
            }
        }
    }

    /// A flat card from its centre and half axes. `normal` is only for lighting: foliage is lit as part of its clump.
    pub fn card(&mut self, center: Vec3, right: Vec3, up: Vec3, normal: Vec3, bottom: Tint, top: Tint) {
        let a = self.vertex(center - right - up, normal, Vec2::new(0.0, 1.0), bottom);
        let b = self.vertex(center + right - up, normal, Vec2::new(1.0, 1.0), bottom);
        let c = self.vertex(center + right + up, normal, Vec2::new(1.0, 0.0), top);
        let d = self.vertex(center - right + up, normal, Vec2::new(0.0, 0.0), top);
        self.indices.extend([a, b, c, a, c, d]);
    }

    pub fn into_mesh(self, usage: RenderAssetUsages) -> Mesh {
        let mut packed_color = Mesh::ATTRIBUTE_COLOR;
        packed_color.format = VertexFormat::Unorm8x4;
        Mesh::new(PrimitiveTopology::TriangleList, usage)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(packed_color, VertexAttributeValues::Unorm8x4(self.colors))
            .with_inserted_indices(Indices::U16(self.indices))
    }

    /// Feeds every bit of the mesh into an FNV-1a hash.
    pub fn hash_into(&self, hash: &mut u64) {
        let mut word = |value: u32| *hash = (*hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01b3);
        self.positions
            .iter()
            .chain(&self.normals)
            .flatten()
            .for_each(|value| word(value.to_bits()));
        self.uvs.iter().flatten().for_each(|value| word(value.to_bits()));
        self.colors.iter().for_each(|&color| word(u32::from_le_bytes(color)));
        self.indices.iter().for_each(|&index| word(u32::from(index)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face_normal(geometry: &Geometry, triangle: usize) -> Vec3 {
        let corner = |i: usize| Vec3::from(geometry.positions[usize::from(geometry.indices[triangle * 3 + i])]);
        (corner(1) - corner(0)).cross(corner(2) - corner(0))
    }

    /// Front faces are counter-clockwise; a wrong winding would be culled and falsify the measurement.
    #[test]
    fn terrain_and_tubes_face_outwards() {
        let mut ground = Geometry::default();
        ground.terrain(4, 8.0, |x, z| 0.1 * x + 0.05 * z, |_, _| [255; 4]);
        assert_eq!(ground.triangles(), 32);
        assert!((0..32).all(|i| face_normal(&ground, i).y > 0.0));

        for direction in [Vec3::Y, Vec3::new(1.0, 0.3, -0.4), Vec3::NEG_Y] {
            let rings: Vec<Ring> = (0..4)
                .map(|i| Ring {
                    center: direction * i as f32,
                    radius: 0.5,
                    v: i as f32,
                })
                .collect();
            let mut tube = Geometry::default();
            tube.tube(&rings, 8, 1.0, |_, _| 1.0, |_, _| [255; 4]);
            assert_eq!(tube.triangles(), 3 * 8 * 2);
            for i in 0..tube.triangles() {
                let corner = usize::from(tube.indices[i * 3]);
                assert!(
                    face_normal(&tube, i).dot(Vec3::from(tube.normals[corner])) > 0.0,
                    "{direction} triangle {i}"
                );
            }
        }
    }

    #[test]
    fn a_mesh_keeps_its_data_with_byte_colours() {
        let mut geometry = Geometry::default();
        geometry.card(
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            tint(Vec3::ONE, 0.5),
            tint(Vec3::ONE, 2.0),
        );
        assert_eq!(geometry.colors[0], [127, 127, 127, 255]);
        assert_eq!(geometry.colors[3], [255; 4]);
        let mesh = geometry.into_mesh(RenderAssetUsages::default());
        assert_eq!(mesh.count_vertices(), 4);
        assert_eq!(mesh.get_vertex_size(), 12 + 12 + 8 + 4);
        assert_eq!(mesh.indices().map(Indices::len), Some(6));
    }
}
