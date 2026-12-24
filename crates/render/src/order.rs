//! Near things first. The engine draws what is solid by shader, material and number, so the trunk before the eye may come after everything
//! that it hides, and the graphics card has shaded all of that for nothing. Here the list is ordered once more: by rings around the camera,
//! inside a ring by shader and material as before, because every change of them costs time as well, and what looks alike from near to far.
//! No draw call is added, only their order changes.
//!
//! In the browser every mesh of the forest is in this list. On the desktop the graphics card takes many meshes with one call, in an order
//! that nobody can change from here; there everything stays as it is.

use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Opaque3dBatchSetKey};
use bevy::core_pipeline::prepass::OpaqueNoLightmap3dBatchSetKey;
use bevy::math::FloatOrd;
use bevy::pbr::{MeshInputUniform, MeshUniform, RenderMeshInstances, get_mesh_instance_world_from_local};
use bevy::prelude::*;
use bevy::render::batching::gpu_preprocessing::BatchedInstanceBuffers;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_phase::{
    BinnedPhaseItem, BinnedRenderPhase, DrawFunctionId, InputUniformIndex, RenderBin, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::CachedRenderPipelineId;
use bevy::render::sync_world::MainEntity;
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderSystems};
use ts_quality::graphics;

/// Metres from the camera, seen from above, at which the next ring begins. Without any the engine's order stays, which only measurements
/// ask for.
#[derive(Resource, Clone, Debug, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Rings(pub Vec<f32>);

impl Default for Rings {
    fn default() -> Self {
        Self(graphics().rings.clone())
    }
}

impl Rings {
    /// The number of the ring at this distance. The nearest one is 0.
    fn at(&self, distance: f32) -> usize {
        self.0.partition_point(|begin| *begin <= distance)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rings>()
        .add_plugins(ExtractResourcePlugin::<Rings>::default());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(
            Render,
            (
                nearest_first::<Opaque3d>.after(sort_binned_render_phase::<Opaque3d>),
                nearest_first::<AlphaMask3d>.after(sort_binned_render_phase::<AlphaMask3d>),
            )
                .in_set(RenderSystems::PhaseSort),
        );
    }
}

/// Shader and material. Meshes that share them are drawn one after the other without any change in between.
type Look = (CachedRenderPipelineId, DrawFunctionId, Option<u32>);

/// The part of the engine's key that says how a mesh looks.
trait HasLook {
    fn look(&self) -> Look;
}

impl HasLook for Opaque3dBatchSetKey {
    fn look(&self) -> Look {
        (self.pipeline, self.draw_function, self.material_bind_group_index)
    }
}

impl HasLook for OpaqueNoLightmap3dBatchSetKey {
    fn look(&self) -> Look {
        (self.pipeline, self.draw_function, self.material_bind_group_index)
    }
}

fn nearest_first<Item: BinnedPhaseItem<BatchSetKey: HasLook>>(
    rings: Res<Rings>,
    views: Query<&ExtractedView>,
    instances: Res<RenderMeshInstances>,
    places: Option<Res<BatchedInstanceBuffers<MeshUniform, MeshInputUniform>>>,
    mut phases: ResMut<ViewBinnedRenderPhases<Item>>,
    mut order: Local<Order>,
) {
    if rings.0.is_empty() {
        return;
    }
    for view in &views {
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        let eye = view.world_from_view.translation().xz();
        order.sort(phase, &rings, |entity, index| {
            // The origin of a mesh of the forest is in the middle of its cell or block, on the ground. Asking for the middle of the mesh
            // itself takes longer and saves no pixel more.
            let place = get_mesh_instance_world_from_local(entity, index, &instances, places.as_deref());
            place.translation.xz().distance(eye)
        });
    }
}

/// Orders lists. Its memory is used again and again.
#[derive(Default)]
struct Order {
    /// Ring, look, distance and old place of every entry, in the new order.
    wanted: Vec<(usize, Look, FloatOrd, usize)>,
    /// The new place of every entry.
    places: Vec<usize>,
    /// So many entries at the beginning of the list are where they belong.
    done: usize,
}

impl Order {
    /// `distance`: metres from the camera to one instance of a mesh.
    fn sort<Item: BinnedPhaseItem<BatchSetKey: HasLook>>(
        &mut self,
        phase: &mut BinnedRenderPhase<Item>,
        rings: &Rings,
        distance: impl Fn(MainEntity, InputUniformIndex) -> f32,
    ) {
        // All instances of a mesh are drawn at once, so the nearest one counts.
        let nearest = |bin: &RenderBin| {
            let all = bin.entities().iter().map(|(entity, index)| distance(*entity, *index));
            all.fold(f32::MAX, f32::min)
        };
        let entries = phase.batchable_meshes.iter();
        self.find(rings, entries.map(|((set, _), bin)| (set.look(), nearest(bin))));
        while let Some((one, other)) = self.next_swap() {
            phase.batchable_meshes.swap_indices(one, other);
        }
    }

    /// Finds the new place of every entry of a list.
    fn find(&mut self, rings: &Rings, entries: impl Iterator<Item = (Look, f32)>) {
        self.wanted.clear();
        let wanted = |(index, (look, distance))| (rings.at(distance), look, FloatOrd(distance), index);
        self.wanted.extend(entries.enumerate().map(wanted));
        // A stable sort would take new memory in every frame. The old place makes the order clear.
        self.wanted.sort_unstable();
        self.places.resize(self.wanted.len(), 0);
        for (place, (.., index)) in self.wanted.iter().enumerate() {
            self.places[*index] = place;
        }
        self.done = 0;
    }

    /// The next two entries that change places, until all are where they belong. Every time one of them gets there for good.
    fn next_swap(&mut self) -> Option<(usize, usize)> {
        while let Some(&place) = self.places.get(self.done) {
            if place != self.done {
                self.places.swap(self.done, place);
                return Some((self.done, place));
            }
            self.done += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::uuid::Uuid;
    use bevy::core_pipeline::core_3d::Opaque3dBinKey;
    use bevy::render::batching::gpu_preprocessing::GpuPreprocessingMode;
    use bevy::render::mesh::allocator::MeshSlabs;
    use bevy::render::render_phase::BinnedRenderPhaseType;
    use bevy::render::view::RetainedViewEntity;
    use ts_core::Rng;

    fn rings() -> Rings {
        Rings(vec![16.0, 32.0, 64.0])
    }

    /// As the engine has them: two materials for each shader.
    fn look(material: usize) -> Look {
        let pipeline = CachedRenderPipelineId::new(material / 2);
        (pipeline, DrawFunctionId(0), Some(material as u32))
    }

    /// Orders a made-up list of things with a material and a distance.
    fn ordered<Name: Clone>(order: &mut Order, list: &[(Name, usize, f32)]) -> Vec<Name> {
        let mut names: Vec<Name> = list.iter().map(|(name, ..)| name.clone()).collect();
        let entries = list.iter().map(|(_, material, distance)| (look(*material), *distance));
        order.find(&rings(), entries);
        while let Some((one, other)) = order.next_swap() {
            names.swap(one, other);
        }
        names
    }

    #[test]
    fn a_ring_ends_where_the_next_one_begins() {
        let distances = [0.0, 15.9, 16.0, 63.9, 64.0, 1e9];
        assert_eq!(distances.map(|distance| rings().at(distance)), [0, 0, 1, 2, 3, 3]);
        assert_eq!(Rings(Vec::new()).at(50.0), 0);
    }

    #[test]
    fn near_things_come_first_and_alike_ones_stay_together() {
        let list = [
            ("trunk far away", 0, 90.0),
            ("trunk behind the hero", 0, 15.9),
            ("trunk before the eye", 0, 3.0),
            ("ground on the horizon", 1, 110.0),
            ("ground under the hero", 1, 1.0),
            ("ground ahead", 1, 16.0),
            ("vine at hand", 2, 2.0),
            ("vine ahead", 2, 31.0),
            ("vine beside it", 2, 31.0),
        ];
        let wanted = [
            "trunk before the eye",
            "trunk behind the hero",
            "ground under the hero",
            "vine at hand",
            "ground ahead",
            "vine ahead",
            "vine beside it",
            "trunk far away",
            "ground on the horizon",
        ];
        assert_eq!(ordered(&mut Order::default(), &list), wanted);
        assert!(ordered(&mut Order::default(), &list[..0]).is_empty());
        assert_eq!(ordered(&mut Order::default(), &list[..1]), ["trunk far away"]);
    }

    #[test]
    fn every_entry_is_kept_once_and_the_material_changes_rarely() {
        const MATERIALS: usize = 8;
        let (mut rng, mut order) = (Rng::new(7, "rings"), Order::default());
        for _ in 0..500 {
            let list: Vec<(usize, usize, f32)> = (0..rng.below(300))
                .map(|index| (index, rng.below(MATERIALS), rng.range(0.0, 120.0)))
                .collect();
            let new = ordered(&mut order, &list);
            let mut found = new.clone();
            found.sort_unstable();
            assert!(found.into_iter().eq(0..list.len()), "every entry once");
            let of = |index: &usize| {
                let (_, material, distance) = list[*index];
                (rings().at(distance), material, FloatOrd(distance))
            };
            assert!(
                new.is_sorted_by_key(of),
                "rings in their order, and alike things from near to far"
            );
            let changes = new.windows(2).filter(|pair| of(&pair[0]).1 != of(&pair[1]).1).count();
            assert!(changes < MATERIALS * 4, "{changes} changes in four rings");
        }
    }

    type Key = (Opaque3dBatchSetKey, Opaque3dBinKey);

    /// The key of a mesh in the engine's list.
    fn key(material: usize, mesh: u128) -> Key {
        let (pipeline, draw_function, material_bind_group_index) = look(material);
        let set = Opaque3dBatchSetKey {
            pipeline,
            draw_function,
            material_bind_group_index,
            slabs: MeshSlabs::default(),
            lightmap_slab: None,
        };
        let asset_id = AssetId::<Mesh>::from(Uuid::from_u128(mesh)).into();
        (set, Opaque3dBinKey { asset_id })
    }

    /// The list of the engine itself: meshes come and go, the camera moves, and in every frame the engine sorts it before this does.
    #[test]
    fn the_list_of_the_engine_stays_whole_and_no_frame_takes_new_memory() {
        let entity = |index: u32| MainEntity::from(Entity::from_raw_u32(index).unwrap());
        let view = RetainedViewEntity::new(entity(0), None, 0);
        let mut phases = ViewBinnedRenderPhases::<Opaque3d>::default();
        // As in the browser
        phases.prepare_for_new_frame(view, GpuPreprocessingMode::None);
        let phase = phases.get_mut(&view).unwrap();
        let add = |phase: &mut BinnedRenderPhase<Opaque3d>, index: u32, key: &Key| {
            let instance = (Entity::PLACEHOLDER, entity(index));
            let kind = BinnedRenderPhaseType::BatchableMesh;
            phase.add(
                key.0.clone(),
                key.1.clone(),
                instance,
                InputUniformIndex::default(),
                kind,
            );
        };
        let mut rng = Rng::new(1, "phase");
        let mut meshes: Vec<(u32, Key)> = (1..=200)
            .map(|index| (index, key(rng.below(7), u128::from(index))))
            .collect();
        for (index, key) in &meshes {
            add(phase, *index, key);
        }
        // The first mesh is drawn twice, once far away and once near.
        const TWIN: u32 = 500;
        add(phase, TWIN, &meshes[0].1);

        let (mut order, mut memory) = (Order::default(), None);
        for frame in 0..100 {
            // One goes and another one comes.
            let (gone, old) = meshes.swap_remove(1 + rng.below(meshes.len() - 1));
            phase.remove(entity(gone));
            assert!(!phase.batchable_meshes.contains_key(&old));
            let new = (1000 + frame, key(rng.below(7), 1000 + u128::from(frame)));
            add(phase, new.0, &new.1);
            meshes.push(new);

            let distance = |entity: MainEntity, _: InputUniformIndex| match entity.id().index_u32() {
                1 => 100.0,
                TWIN => 5.0,
                index => ((index * 7 + frame) % 120) as f32,
            };
            // As the engine does it
            phase.batchable_meshes.sort_unstable_keys();
            order.sort(phase, &rings(), distance);

            let place = |(key, bin): (&Key, &RenderBin)| {
                let all = bin.entities().iter().map(|(entity, index)| distance(*entity, *index));
                let nearest = all.fold(f32::MAX, f32::min);
                (rings().at(nearest), key.0.look(), FloatOrd(nearest))
            };
            assert_eq!(phase.batchable_meshes.len(), 200);
            assert!(phase.batchable_meshes.iter().map(place).is_sorted());
            let twins = phase.batchable_meshes.get_key_value(&meshes[0].1).unwrap();
            assert_eq!(place(twins).0, 0, "the nearer one counts");
            for (index, key) in &meshes {
                let bin = phase.batchable_meshes.get(key).unwrap();
                assert!(
                    bin.entities().contains_key(&entity(*index)),
                    "every mesh is found by its key"
                );
            }
            let used = (
                order.wanted.as_ptr(),
                order.places.as_ptr(),
                phase.batchable_meshes.capacity(),
            );
            assert_eq!(*memory.get_or_insert(used), used, "frame {frame}: no new memory");
        }
    }
}
