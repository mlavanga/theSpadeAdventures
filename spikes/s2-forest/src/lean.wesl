// The lean forest look: one sun with one shadow sample, sky and bounce light, baked occlusion and tint in the vertex
// colours, alpha cut-out, height and distance fog. Light is computed per vertex, texture and shadow per pixel.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{lights, view},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::position_world_to_clip,
};

struct Lean {
    // xyz towards the sun, w: metres by which shadow lookups move along the normal
    sun_direction: vec4<f32>,
    // rgb light, a: alpha below this is cut out
    sun: vec4<f32>,
    // rgb light from above, a: distance fog per metre
    sky: vec4<f32>,
    // rgb light from below, a: ground fog per metre at height 0
    bounce: vec4<f32>,
    // rgb light scattered by the fog, a: height in metres after which the ground fog is down to a third
    fog: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> lean: Lean;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) direct: vec3<f32>,
    // a: share of the fog
    @location(2) ambient: vec4<f32>,
    // World position, moved off the surface against self-shadowing. w: distance along the view direction
    @if(SHADOW)
    @location(3) shadow: vec4<f32>,
}

@vertex
fn vertex(packed: Vertex) -> Varying {
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    // Chunks are only moved, never turned or scaled.
    let normal = vertex.normal;
    let facing = dot(normal, lean.sun_direction.xyz);

    var out: Varying;
    out.position = position_world_to_clip(world.xyz);
    out.uv = vertex.uv;
    @if(FOLIAGE)
    // Leaves let light through, so the shaded side is not dark.
    let lit = saturate(facing * 0.6 + 0.4);
    @else
    let lit = saturate(facing);
    out.direct = vertex.color.rgb * lean.sun.rgb * lit;

    let to_camera = view.world_position - world.xyz;
    let distance = length(to_camera);
    // Average fog density along the view ray for a density that falls off exponentially with height.
    let rise = to_camera.y / lean.fog.a;
    let depth = exp(-max(world.y, 0.0) / lean.fog.a);
    let slope = select((1.0 - exp(-rise)) / rise, 1.0, abs(rise) < 0.01);
    let fog = 1.0 - exp(-distance * (lean.sky.a + lean.bounce.a * depth * slope));
    let ambient = mix(lean.bounce.rgb, lean.sky.rgb, normal.y * 0.5 + 0.5);
    out.ambient = vec4(vertex.color.rgb * ambient, fog);

    // The view distance is what the w of the clip position holds.
    @if(SHADOW)
    out.shadow = vec4(world.xyz + (normal + lean.sun_direction.xyz) * lean.sun_direction.w, out.position.w);
    return out;
}

// 1 in the sun, 0 in the shade.
@if(SHADOW)
fn sunlight(position: vec4<f32>) -> f32 {
    let cascade = &lights.directional_lights[0].cascades[0];
    let reach = saturate(((*cascade).far_bound - position.w) * 0.25);
    if reach == 0.0 {
        return 1.0;
    }
    // The projection of a sun has no perspective, so w stays 1.
    let clip = ((*cascade).clip_from_world * vec4(position.xyz, 1.0)).xyz;
    let sun = sample_shadow_map_hardware(clip.xy * vec2(0.5, -0.5) + 0.5, clip.z, 0);
    return mix(1.0, sun, reach);
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, in.uv);
    @if(FOLIAGE) {
        if base.a < lean.sun.a {
            discard;
        }
    }
    @if(SHADOW)
    let sun = sunlight(in.shadow);
    @else
    let sun = 1.0;
    let lit = base.rgb * (in.direct * sun + in.ambient.rgb);
    let color = mix(lit, lean.fog.rgb, in.ambient.a);
    // Without HDR there is no tone mapping pass, so the curve (Reinhard) is applied here.
    @if(TONEMAP_IN_SHADER)
    return vec4(color / (1.0 + color), 1.0);
    @else
    return vec4(color, 1.0);
}
