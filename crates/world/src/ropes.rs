//! Draws the vines that can be grabbed.

use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use ts_contracts::{Detail, Surface, Vines};
use ts_flora::{Forest, GrabVine};

use crate::mesh_of;
use crate::stream::{Streamer, view_of};

/// The vine with this index in [`Vines`].
#[derive(Component)]
pub(crate) struct Rope {
    index: usize,
    vine: GrabVine,
    /// Where its lower end is drawn at the moment.
    drawn: Vec3,
    /// The points of its triangles, since it has moved for the first time: see [`bend`].
    corners: Vec<usize>,
    /// All points after the last bend.
    points: Vec<[f32; 3]>,
}

/// Share of the view distance up to which vines are drawn. Farther away they are thinner than a pixel.
const SEEN: f32 = 0.7;

pub(crate) fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, forest: &Forest, vines: &Vines) {
    let swings = forest.routes.swings.iter().map(|_| None);
    let rungs = forest.routes.ladders.iter().map(|ladder| Some(ladder.out.perp()));
    for (index, (vine, rungs)) in vines.0.iter().zip(swings.chain(rungs)).enumerate() {
        let shape = GrabVine::new(vine.length, rungs, forest.land.data.seed ^ index as u64, 0);
        commands.spawn((
            Surface::GrabVine,
            Mesh3d(meshes.add(mesh_of(&shape.geometry))),
            Transform::from_translation(vine.anchor),
            // Too thin for a shadow that is worth a draw call.
            NotShadowCaster,
            Rope {
                index,
                vine: shape,
                drawn: vine.anchor - Vec3::Y * vine.length,
                corners: Vec::new(),
                points: Vec::new(),
            },
        ));
    }
}

/// Bends every vine that moves to its lower end, and hides those far away.
pub(crate) fn hang(
    vines: Res<Vines>,
    detail: Res<Detail>,
    streamer: Option<Res<Streamer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ropes: Query<(&mut Rope, &Mesh3d, &Transform, &mut Visibility)>,
) {
    let Some(streamer) = streamer else {
        return;
    };
    let reach = SEEN * view_of(&streamer, detail.reach);
    for (mut rope, mesh, transform, mut visibility) in &mut ropes {
        let away = transform.translation.xz().distance(streamer.eye());
        visibility.set_if_neq(if away < reach {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(vine) = vines.0.get(rope.index) else {
            continue;
        };
        let tip = vine.shown();
        // Only one or two of them move at a time.
        if tip.distance_squared(rope.drawn) < 1e-6 {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
            continue;
        };
        bend(&mut rope, &mut mesh, vine.anchor, tip);
        rope.drawn = tip;
    }
}

/// Bends the mesh of a vine to its lower end.
///
/// The first time it takes the list of corners away from the mesh, so that every triangle has points of its own. In a browser all meshes
/// share one buffer for their lists of corners, and a mesh that changes is written there again. After every such change Firefox checks the
/// lists of the whole forest: 18 ms for every frame, from the first swing on. Without a list nothing is written there.
fn bend(rope: &mut Rope, mesh: &mut Mesh, anchor: Vec3, tip: Vec3) {
    let Rope {
        vine, corners, points, ..
    } = rope;
    if let Some(indices) = mesh.indices() {
        *corners = indices.iter().collect();
        points.resize(mesh.count_vertices(), [0.0; 3]);
        mesh.duplicate_vertices();
    }
    let frames = vine.frames(anchor, tip);
    let write = |values: Option<&mut VertexAttributeValues>, points: &[[f32; 3]]| {
        if let Some(VertexAttributeValues::Float32x3(values)) = values {
            for (value, corner) in values.iter_mut().zip(&*corners) {
                *value = points[*corner];
            }
        }
    };
    vine.bend_positions(&frames, points);
    write(mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION), points);
    vine.bend_normals(&frames, points);
    write(mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL), points);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vine_that_moves_leaves_the_buffer_of_all_corners_alone() {
        let vine = GrabVine::new(9.0, None, 7, 0);
        let still = mesh_of(&vine.geometry);
        let (anchor, tip) = (Vec3::new(3.0, 20.0, 1.0), Vec3::new(8.0, 12.6, 1.0));
        let mut expected = vine.geometry.positions.clone();
        vine.bend_positions(&vine.frames(anchor, tip), &mut expected);
        let corners: Vec<usize> = still
            .indices()
            .expect("a vine at rest shares its points")
            .iter()
            .collect();
        let mut mesh = still.clone();
        let mut rope = Rope {
            index: 0,
            vine,
            drawn: anchor,
            corners: Vec::new(),
            points: Vec::new(),
        };
        let places = |mesh: &Mesh| match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(places)) => places.clone(),
            _ => panic!("a mesh without places"),
        };
        // Twice, because the first time is special.
        for tip in [tip + Vec3::Z, tip] {
            bend(&mut rope, &mut mesh, anchor, tip);
            assert!(mesh.indices().is_none());
            assert_eq!(mesh.count_vertices(), corners.len());
        }
        let shown = places(&mesh);
        for (place, corner) in shown.iter().zip(&corners) {
            assert_eq!(*place, expected[*corner]);
        }
        let before = places(&still);
        let far = |(place, corner): (&[f32; 3], &usize)| Vec3::from(*place).distance(before[*corner].into());
        let farthest = shown.iter().zip(&corners).map(far).fold(0.0, f32::max);
        assert!(farthest > 3.0, "its lower end moved by {farthest} m only");
    }
}
