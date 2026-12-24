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
        let frames = rope.vine.frames(vine.anchor, tip);
        if let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            rope.vine.bend_positions(&frames, positions);
        }
        if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
            rope.vine.bend_normals(&frames, normals);
        }
        rope.drawn = tip;
    }
}
