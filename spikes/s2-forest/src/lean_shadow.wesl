// Draws the lean look into the shadow map: depth only, with the foliage cut out.

import bevy_pbr::prepass::io::{FragmentOutput, VertexOutput};

struct Lean {
    sun_direction: vec4<f32>,
    sun: vec4<f32>,
    sky: vec4<f32>,
    bounce: vec4<f32>,
    fog: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> lean: Lean;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;

fn cut_out(uv: vec2<f32>) {
    @if(MAY_DISCARD) {
        if textureSample(base_texture, base_sampler, uv).a < lean.sun.a {
            discard;
        }
    }
}

// WebGL2 cannot leave depth unclipped, so the engine asks the fragment shader to write it.
@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut_out(in.uv);
    var out: FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    cut_out(in.uv);
}
