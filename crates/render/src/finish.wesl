// The last pass over the 3D image, in one go because every pass over the window costs about a millisecond: smooths jagged edges,
// stretches the part of the target that was drawn over the whole of it, and sharpens a little.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finish {
    // Share of the target that was drawn
    share: vec2<f32>,
    // Size of a texel, and the centre of the last one that was drawn
    texel: vec2<f32>,
    last: vec2<f32>,
    // How strongly it sharpens
    sharpness: f32,
    unused: f32,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> finish: Finish;

fn pixel(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, bilinear, min(at, finish.last), 0.0).rgb;
}

fn brightness(color: vec3<f32>) -> f32 {
    return sqrt(dot(color, vec3(0.299, 0.587, 0.114)));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = in.uv * finish.share;
    let center = pixel(at);
    // Four neighbours at the corners, measured in pixels as they were drawn: only there the edges are steps.
    let first = pixel(at - finish.texel);
    let second = pixel(at + vec2(finish.texel.x, -finish.texel.y));
    let third = pixel(at + vec2(-finish.texel.x, finish.texel.y));
    let fourth = pixel(at + finish.texel);
    let own = brightness(center);
    let a = brightness(first);
    let b = brightness(second);
    let c = brightness(third);
    let d = brightness(fourth);
    let least = min(own, min(min(a, b), min(c, d)));
    let most = max(own, max(max(a, b), max(c, d)));
    let contrast = most - least;

    var color = center;
    if contrast > max(0.05, most * 0.14) {
        // An edge: blend along it. After FXAA by Timothy Lottes, in the short form for consoles.
        var along = vec2((c + d) - (a + b), (a + c) - (b + d));
        let flat = max((a + b + c + d) * 0.03125, 0.0078);
        along *= 1.0 / (min(abs(along.x), abs(along.y)) + flat);
        along = clamp(along, vec2(-8.0), vec2(8.0)) * finish.texel;
        let near = 0.5 * (pixel(at - along * 0.1667) + pixel(at + along * 0.1667));
        let wide = 0.5 * near + 0.25 * (pixel(at - along * 0.5) + pixel(at + along * 0.5));
        let result = brightness(wide);
        color = select(wide, near, result < least || result > most);
    }
    // Lifts what differs from its surroundings, but never beyond them, so that no edge gets a rim.
    let around = 0.25 * (first + second + third + fourth);
    let darkest = min(center, min(min(first, second), min(third, fourth)));
    let brightest = max(center, max(max(first, second), max(third, fourth)));
    let strength = finish.sharpness * (1.0 - 0.6 * saturate(contrast * 2.0));
    return vec4(clamp(color + (color - around) * strength, darkest, brightest), 1.0);
}
