// Stretches the part of the target that the main pass has filled over the whole target.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Upscale {
    // Filled share of the target
    share: vec2<f32>,
    // Centre of the last but one filled texel. Filtering must not read the empty part, and FXAA has mixed it into the last one
    last: vec2<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> upscale: Upscale;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(source, bilinear, min(in.uv * upscale.share, upscale.last), 0.0);
}
