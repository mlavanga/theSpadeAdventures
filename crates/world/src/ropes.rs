//! Draws the vines that can be grabbed. Only those near the camera have a mesh: there are hundreds in a large forest, and one needs 80 kB. Those
//! that are not very near have a simpler one.

use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use ts_contracts::{Detail, Surface, Vines};
use ts_flora::GrabVine;

use crate::stream::{Streamer, view_of};
use crate::{Woods, mesh_of};

/// For every vine in [`Vines`] its [`Rope`], if it has one at the moment, and how fine that is: 0 is the finest.
#[derive(Resource)]
pub(crate) struct Ropes(Vec<Option<(Entity, usize)>>);

impl Ropes {
    pub fn new(vines: &Vines) -> Self {
        Self(vec![None; vines.0.len()])
    }

    /// How fine the mesh of every vine is, if it has one.
    #[cfg(test)]
    pub fn versions(&self) -> impl Iterator<Item = Option<usize>> {
        self.0.iter().map(|hangs| hangs.map(|(_, far)| far))
    }
}

/// The mesh of a vine.
#[derive(Component)]
pub(crate) struct Rope {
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
/// Metres beyond that up to which a vine gets a mesh, and beyond which it gives it back: 95 and 120 m from the camera at a reach of 1.
const AHEAD: f32 = 13.0;
const BEHIND: f32 = 38.0;
/// Share of the view distance up to which vines get their finest mesh, and by how much more it is kept: 45 and 49 m. There a strand is two
/// or three pixels wide.
const FINE: f32 = 0.385;
const KEPT: f32 = 0.035;
/// Most vines that get a mesh in one frame while somebody watches.
const MOST: usize = 2;

/// Bends every vine that moves to its lower end, and hides those far away. The nearest ones that have no mesh yet get one.
#[expect(clippy::too_many_arguments, reason = "one system for all that happens to a vine")]
pub(crate) fn hang(
    mut commands: Commands,
    woods: Option<Res<Woods>>,
    streamer: Option<Res<Streamer>>,
    all: Option<ResMut<Ropes>>,
    vines: Res<Vines>,
    detail: Res<Detail>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ropes: Query<(&mut Rope, &Mesh3d, &mut Visibility)>,
) {
    let (Some(woods), Some(streamer), Some(mut all)) = (woods, streamer, all) else {
        return;
    };
    let view = view_of(&streamer, detail.reach);
    let seen = SEEN * view;
    let away = |index: usize| vines.0[index].anchor.xz().distance(streamer.eye());
    let look = |away: f32| {
        if away < seen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (index, (vine, hangs)) in vines.0.iter().zip(&mut all.0).enumerate() {
        let Some((entity, _)) = *hangs else {
            continue;
        };
        let away = away(index);
        if away > seen + BEHIND {
            commands.entity(entity).despawn();
            *hangs = None;
            continue;
        }
        let Ok((mut rope, mesh, mut visibility)) = ropes.get_mut(entity) else {
            continue;
        };
        visibility.set_if_neq(look(away));
        let tip = vine.shown();
        // Only one or two of them move at a time.
        if tip.distance_squared(rope.drawn) < 1e-6 {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
            continue;
        };
        bend(&mut rope, &mut mesh, vine.anchor, tip);
    }
    let most = if streamer.hurries() { usize::MAX } else { MOST };
    for _ in 0..most {
        // The nearest one that has no mesh, or not as fine a one as it should have.
        let near = all.0.iter().enumerate().filter_map(|(index, hangs)| {
            let away = away(index);
            let has = hangs.map(|(_, far)| far);
            let more = if has == Some(0) { KEPT } else { 0.0 };
            let far = usize::from(away > (FINE + more) * view);
            (away < seen + AHEAD && has != Some(far)).then_some((away, index, far))
        });
        let Some((away, index, far)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        let vine = &vines.0[index];
        let aside = vine.rungs.map(|rungs| rungs.aside.xz());
        let shape = GrabVine::new(vine.length, aside, woods.0.land.data.seed ^ index as u64, far);
        let mut mesh = mesh_of(&shape.geometry);
        let mut rope = Rope {
            vine: shape,
            drawn: vine.anchor - Vec3::Y * vine.length,
            corners: Vec::new(),
            points: Vec::new(),
        };
        let tip = vine.shown();
        if tip.distance_squared(rope.drawn) > 1e-6 {
            bend(&mut rope, &mut mesh, vine.anchor, tip);
        }
        let entity = commands.spawn((
            Surface::GrabVine,
            Mesh3d(meshes.add(mesh)),
            Transform::from_translation(vine.anchor),
            look(away),
            // Too thin for a shadow that is worth a draw call.
            NotShadowCaster,
            rope,
        ));
        if let Some((old, _)) = all.0[index].replace((entity.id(), far)) {
            commands.entity(old).despawn();
        }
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
    rope.drawn = tip;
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
