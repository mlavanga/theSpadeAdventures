// What happens to the 3D image after it was drawn. `finish` does nearly all of it in one go, because every pass over the window costs about a
// millisecond: it smooths jagged edges, stretches the part of the target that was drawn over the whole of it, sharpens a little, adds the glow
// and grades contrast and colours. `pick` and `blur` make the glow, on small images.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finish {
    // Share of the target that was drawn
    share: vec2<f32>,
    // Size of a texel, and the centre of the last one that was drawn
    texel: vec2<f32>,
    last: vec2<f32>,
    // How strongly it sharpens
    sharpness: f32,
    // How strongly bright things glow
    glow: f32,
    // Size of a texel in the images of the glow, as a share of them
    small: vec2<f32>,
    // How bright something has to be for the eye before it glows
    glows_from: f32,
    // Share of the way that the measured brightness goes in this frame to that of the picture, and a number from 0 to 1 that differs in every
    // frame
    step: f32,
    noise: f32,
    // A dark and a bright picture: how bright each is on average, and what the contrast leaves as it is there
    scenes: vec4<f32>,
    // rgb tint of the dark parts, a: contrast
    shade: vec4<f32>,
    // rgb tint of the bright parts, a: how colourful everything is
    sunny: vec4<f32>,
}

// For `pick` and `finish` the 3D image, for `blur` what `pick` has drawn
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> finish_data: Finish;
// What `blur` has drawn. rgb light of the glow, a: how bright the picture is around here for the eye
@group(0) @binding(3) var glow_texture: texture_2d<f32>;

const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

fn pixel(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, bilinear, min(at, finish_data.last), 0.0).rgb;
}

fn brightness(color: vec3<f32>) -> f32 {
    return sqrt(dot(color, vec3(0.299, 0.587, 0.114)));
}

// The first pass: shrinks the image and keeps what is bright. One texel covers 7 x 7 pixels of an image with 720 lines and 14 x 14 of one with
// 1440, and each lookup blends four of them. The blur makes up for those that are left out.
@fragment
fn pick(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = finish_data.small * finish_data.share;
    var sum = vec4(0.0);
    for (var i = 0u; i < 9u; i++) {
        let color = pixel(in.uv * finish_data.share + (vec2(f32(i % 3u), f32(i / 3u)) - 1.0) / 3.0 * size);
        let bright = brightness(color);
        sum += vec4(color * saturate((bright - finish_data.glows_from) / (1.0 - finish_data.glows_from)), bright);
    }
    return sum / 9.0;
}

// Where the second pass looks across and down, in texels to each side. The images of both passes have the same size: at a whole number a lookup
// would see one texel and leave its neighbours out, and a spark would stand in a grid of dots. Between two texels it sees both. Exactly in the
// middle there would be a cross through every spark, so the places lie a little nearer to the texel that gets more light.
const PLACES: vec3<f32> = vec3(0.62, 2.32, 4.30);
// How much of the light gets so far: 1 / (1 + x * far * far) - y. Bright in the middle, with a long tail. After six texels nothing is left, so
// that it ends round and not as a square.
const FALL: vec2<f32> = vec2(0.25, 0.1);

fn place(i: u32) -> f32 {
    let far = PLACES[i / 2u];
    return select(far, -far, i % 2u == 0u);
}

// The second pass: spreads it over six texels to each side.
@fragment
fn blur(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var sum = vec4(0.0);
    var weights = 0.0;
    for (var i = 0u; i < 36u; i++) {
        let offset = vec2(place(i % 6u), place(i / 6u));
        let weight = max(1.0 / (1.0 + FALL.x * dot(offset, offset)) - FALL.y, 0.0);
        sum += weight * textureSampleLevel(source, bilinear, in.uv + offset * finish_data.small, 0.0);
        weights += weight;
    }
    let around = sum / weights;
    // The brightness is blended with that of the frames before, see `Step::Blur`. The last bit of the way is less than one of the 255 steps that
    // the image knows: some texels take it and others do not, so that together they arrive.
    let grain = fract(dot(in.position.xy, vec2(0.75488, 0.56984)) + finish_data.noise) - 0.5;
    return vec4(around.rgb, around.a + grain / (255.0 * finish_data.step));
}

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // What the contrast leaves as it is in this picture, 1 / that, and 1 / the rest up to white
    @location(1) @interpolate(flat, either) middle: vec3<f32>,
}

// A triangle over the whole window, like that of the engine. It also sets the contrast to the picture, as an eye gets used to the dark.
@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varying {
    let scenes = finish_data.scenes;
    var mean = 0.5 * (scenes.x + scenes.z);
    @if(GLOW) {
        mean = 0.0;
        for (var i = 0u; i < 96u; i++) {
            let at = (vec2(f32(i % 12u), f32(i / 12u)) + 0.5) / vec2(12.0, 8.0);
            mean += textureSampleLevel(glow_texture, bilinear, at, 0.0).a / 96.0;
        }
    }
    let middle = mix(scenes.y, scenes.w, saturate((mean - scenes.x) / (scenes.z - scenes.x)));

    var out: Varying;
    out.uv = vec2(f32(index >> 1u), f32(index & 1u)) * 2.0;
    out.position = vec4(out.uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    out.middle = vec3(middle, 1.0 / middle, 1.0 / (1.0 - middle));
    return out;
}

// Contrast and colour: dark parts get darker and cooler, bright ones brighter and warmer. See `Grade::seen` in ts_quality.
fn graded(color: vec3<f32>, middle: vec3<f32>) -> vec3<f32> {
    let light = dot(color, LUMA);
    let seen = sqrt(light);
    let is_dark = seen < middle.x;
    // Two parabolas that meet in the middle. Unlike a power they never lie flat, so nothing drowns in black or white.
    let share = select((1.0 - seen) * middle.z, seen * middle.y, is_dark);
    let steeper = share * ((2.0 - finish_data.shade.a) + (finish_data.shade.a - 1.0) * share);
    let wanted = select(1.0 - (1.0 - middle.x) * steeper, middle.x * steeper, is_dark);
    let scaled = color * (wanted * wanted / max(light, 1.0e-5));
    let tint = mix(finish_data.shade.rgb, finish_data.sunny.rgb, wanted);
    return mix(vec3(wanted * wanted), scaled, finish_data.sunny.a) * tint;
}

@fragment
fn finish(in: Varying) -> @location(0) vec4<f32> {
    let at = in.uv * finish_data.share;
    let center = pixel(at);
    // Four neighbours at the corners, measured in pixels as they were drawn: only there the edges are steps.
    let first = pixel(at - finish_data.texel);
    let second = pixel(at + vec2(finish_data.texel.x, -finish_data.texel.y));
    let third = pixel(at + vec2(-finish_data.texel.x, finish_data.texel.y));
    let fourth = pixel(at + finish_data.texel);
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
        along = clamp(along, vec2(-8.0), vec2(8.0)) * finish_data.texel;
        let near = 0.5 * (pixel(at - along * 0.1667) + pixel(at + along * 0.1667));
        let wide = 0.5 * near + 0.25 * (pixel(at - along * 0.5) + pixel(at + along * 0.5));
        let result = brightness(wide);
        color = select(wide, near, result < least || result > most);
    }
    // Lifts what differs from its surroundings, but never beyond them, so that no edge gets a rim.
    let around = 0.25 * (first + second + third + fourth);
    let darkest = min(center, min(min(first, second), min(third, fourth)));
    let brightest = max(center, max(max(first, second), max(third, fourth)));
    let strength = finish_data.sharpness * (1.0 - 0.6 * saturate(contrast * 2.0));
    var seen = clamp(color + (color - around) * strength, darkest, brightest);
    // Light upon light, which never gets brighter than white
    @if(GLOW) {
        let glow = textureSampleLevel(glow_texture, bilinear, in.uv, 0.0).rgb;
        seen += (1.0 - seen) * (glow * finish_data.glow);
    }
    return vec4(graded(seen, in.middle), 1.0);
}
