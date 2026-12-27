//! What the game takes of the graphics chip of a phone or a tablet: no more than a browser gives it. It is made for that and tested with it.

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{WgpuFeatures, WgpuLimits, WgpuSettings};

/// With everything that Vulkan offers the engine leaves the choice of what is drawn to the chip, and the driver of a Galaxy S26 Ultra (Adreno 840)
/// gives up three seconds after the start: `Device is lost`. On a virtual phone nothing of that is seen.
///
/// `other` is what one system wants besides. With [`WgpuLimits::unlimited`] it wants nothing.
pub fn modest(other: WgpuLimits) -> RenderPlugin {
    let settings = WgpuSettings {
        disabled_features: Some(WgpuFeatures::all() - WgpuFeatures::DEPTH_CLIP_CONTROL),
        constrained_limits: Some(limits(other)),
        ..default()
    };
    RenderPlugin {
        render_creation: settings.into(),
        ..default()
    }
}

/// The engine asks the chip for the worse one of its own limit and of this one.
fn limits(other: WgpuLimits) -> WgpuLimits {
    WgpuLimits {
        max_storage_buffers_per_shader_stage: 0,
        max_storage_textures_per_shader_stage: 0,
        max_dynamic_storage_buffers_per_pipeline_layout: 0,
        max_storage_buffer_binding_size: 0,
        max_compute_workgroup_storage_size: 0,
        max_compute_invocations_per_workgroup: 0,
        max_compute_workgroup_size_x: 0,
        max_compute_workgroup_size_y: 0,
        max_compute_workgroup_size_z: 0,
        max_compute_workgroups_per_dimension: 0,
        ..other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::settings::RenderCreation;

    /// What a system wants besides must not give the chip anything back, and a stricter grid of the memory has to survive.
    #[test]
    fn the_chip_is_asked_for_the_worse_of_both() {
        let chip = WgpuLimits {
            min_uniform_buffer_offset_alignment: 32,
            max_uniform_buffer_binding_size: 1 << 28,
            ..default()
        };
        let asked = |other| {
            let RenderCreation::Automatic(settings) = modest(other).render_creation else {
                panic!("the engine has to make its own way to the chip");
            };
            chip.clone().or_worse_values_from(&settings.constrained_limits.unwrap())
        };
        let plain = asked(WgpuLimits::unlimited());
        assert_eq!(plain.max_storage_buffers_per_shader_stage, 0);
        assert_eq!(plain.max_compute_workgroups_per_dimension, 0);
        assert_eq!(plain.min_uniform_buffer_offset_alignment, 32);
        assert_eq!(plain.max_uniform_buffer_binding_size, 1 << 28);
        let strict = asked(WgpuLimits {
            min_uniform_buffer_offset_alignment: 256,
            max_uniform_buffer_binding_size: 1 << 16,
            ..WgpuLimits::unlimited()
        });
        assert_eq!(strict.max_storage_buffers_per_shader_stage, 0);
        assert_eq!(strict.min_uniform_buffer_offset_alignment, 256);
        assert_eq!(strict.max_uniform_buffer_binding_size, 1 << 16);
    }
}
