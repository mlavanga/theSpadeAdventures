// Draws the forest into the shadow map: leaves and plants cut out, and moved by the same wind as the ones that are seen.

import bevy_pbr::{
    prepass::io::{FragmentOutput, Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};
import bevy_render::globals::Globals;
import ts_materials::leaves::{hang, plant, sway};
import ts_materials::light::Light;

// The shadow pass has it in another place than the main pass.
@group(0) @binding(1) var<uniform> globals: Globals;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    @if(FOLIAGE)
    world += vec4(sway(light.wind, light.gusts, world.xyz, hang(vertex.uv, vertex.color.a), globals.time), 0.0);

    var out: VertexOutput;
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
    @if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    @if(FOLIAGE)
    out.uv = plant(vertex.uv, vertex.color.a);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    @if(VERTEX_COLORS)
    out.color = vertex.color;
    return out;
}

// WebGL2 cannot leave the depth unclipped, so the engine asks the fragment shader to write it.
@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    @if(MAY_DISCARD) {
        if textureSample(base_texture, base_sampler, in.uv).a < light.sun.a {
            discard;
        }
    }
    var out: FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    @if(MAY_DISCARD) {
        if textureSample(base_texture, base_sampler, in.uv).a < light.sun.a {
            discard;
        }
    }
}
