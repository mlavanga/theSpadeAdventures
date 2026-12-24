// The light and the air of the forest, shared by all shaders of this crate. Everything here is cheap enough for every vertex.

// What every pixel needs comes first and close together, because graphics cards read the beginning of it faster.
struct Light {
    // xyz towards the sun, w: metres by which shadow lookups move off the surface
    to_sun: vec4<f32>,
    // rgb light of the sun, w: alpha below this is cut out
    sun: vec4<f32>,
    // How many times its size the picture is laid over itself, and how strongly, how often it repeats, 1 / its mean brightness
    grain: vec4<f32>,
    // rgb light from above, w: share of the haze under a closed roof of leaves
    sky: vec4<f32>,
    // rgb light from the ground, w: how often a metre of the mist halves what is seen through it, at its lowest height
    bounce: vec4<f32>,
    // rgb light of the haze, w: height in metres after which a third of the mist is left
    haze: vec4<f32>,
    // The coat of a surface: moss, gloss, relief in metres, sway in metres
    coat: vec4<f32>,
    // rgb light of its own, w: how much more light the side towards the sun gets in the shade, and the other one less
    glow: vec4<f32>,
    // rgb light of the haze with the sun behind the eye, w: haze per metre
    cool: vec4<f32>,
    // How much the colour changes from tree to tree, how dark it is at the foot, pixels by which stems grow in the distance, and the
    // height from which on there is less and less mist
    own: vec4<f32>,
    // rgb what the sun adds to the haze, w: how narrow that is
    glare: vec4<f32>,
    // rgb the sky between the leaves, w: share of the shafts, the pollen and the falling leaves
    zenith: vec4<f32>,
    // A surface that is quite wet: how much darker it is, its gloss, and up to which height of its relief water stands in it. w: how sharply the
    // larger picture lies on the smaller one where it is higher
    soak: vec4<f32>,
    // x: by how many of its smaller versions a picture is read sharper than its pixels are apart. The other three are free
    sharp: vec4<f32>,
}

// Where the light that reaches a point would meet height 0. All patterns of light are drawn there, so they follow the sun.
fn footprint(light: Light, point: vec3<f32>) -> vec2<f32> {
    return point.xz - light.to_sun.xz * (point.y / light.to_sun.y);
}

// Large sunny and shady parts of the forest: 0 where the roof of leaves is closed, 1 where it is open. Like `Light::open_above` in ts_quality.
fn glade(foot: vec2<f32>) -> f32 {
    let across = sin(foot.x * 0.083 + 1.7 * sin(foot.y * 0.047));
    let along = sin(foot.y * 0.071 + 1.3 * sin(foot.x * 0.059) + 2.1);
    return smoothstep(-0.95, 0.75, across + along);
}

// Metres after which the light through the leaves repeats.
const GAPS: f32 = 17.0;

// How much of the sun the roof of leaves lets through. `gaps`: the red of the pattern at `footprint` / GAPS. `open`: `glade` there. Where the
// roof is closed, only spots come through.
fn under_roof(gaps: f32, open: f32) -> f32 {
    return saturate(gaps * (0.30 + 1.5 * open) + (2.2 * open - 1.364));
}

// What the air between the eye and a point adds (rgb), and which share of the point is still seen (a).
fn haze(light: Light, eye: vec3<f32>, point: vec3<f32>, time: f32) -> vec4<f32> {
    let way = point - eye;
    return closed(light, mist(light, eye, point, time), glade(footprint(light, point)), dot(way, way) * light.cool.a * light.cool.a);
}

// `mist` together with the haze, like `haze`. `open`: how open the roof of leaves is at that point. `far`: the distance times the haze per
// metre, times itself.
fn closed(light: Light, mist: vec4<f32>, open: f32, far: f32) -> vec4<f32> {
    // Clear for longer than a plain fog, exp(-far (1 + 0.35 far)), and closed where the forest ends.
    let left = exp2(-far * (1.4427 + 0.50494 * far) - mist.a);
    // The sun shines into the haze where the roof is open. Where the forest ends, all haze is the same, or its end would show.
    let dark = (1.0 - light.sky.a) * (1.0 - open) * saturate(1.55 * left - 0.34);
    return vec4(mist.rgb * ((1.0 - dark) * (1.0 - left)), left);
}

// The part of the haze that is the same at every reach: its light (rgb), and how often the mist between the eye and a point halves what is
// seen (a).
fn mist(light: Light, eye: vec3<f32>, point: vec3<f32>, time: f32) -> vec4<f32> {
    let way = point - eye;
    let distance = max(length(way), 0.001);
    let direction = way / distance;
    // Average density of the mist along the way, for one that falls off exponentially with the height.
    let rise = -way.y / light.haze.a;
    let slope = select((1.0 - exp(-rise)) / rise, 1.0, abs(rise) < 0.01);
    let density = exp(-max(point.y - light.own.a, 0.0) / light.haze.a) * slope;
    let banks = 1.0 + 0.55 * sin(point.x * 0.09 + time * 0.05) * sin(point.z * 0.075 - time * 0.04);
    return vec4(air_light(light, direction), light.bounce.a * distance * density * banks);
}

// Light that the haze sends towards the eye from this direction: warm towards the sun, cool on the other side.
fn air_light(light: Light, direction: vec3<f32>) -> vec3<f32> {
    let along = dot(direction, light.to_sun.xyz);
    let toward = pow(saturate(along * 0.5 + 0.5), light.glare.a);
    let above = saturate(direction.y * 1.6);
    return mix(light.cool.rgb, light.haze.rgb, smoothstep(-0.75, 0.55, along)) + light.glare.rgb * toward
        + light.zenith.rgb * (0.22 * above);
}

// The tone curve ACESFitted of the engine, which heroes and enemies have, and its dither. The fraction is divided out and the constant parts
// are added up, which saves a fifth of the instructions. Without HDR every material applies it, because there is no pass for it.
fn shown(color: vec3<f32>, position: vec2<f32>) -> vec3<f32> {
    let film = color * mat3x3(0.59719, 0.35458, 0.04823, 0.07600, 0.90834, 0.01566, 0.02840, 0.13383, 0.83777);
    let below_white = (0.415532 * film + 0.242109) / (film * (0.983729 * film + 0.432951) + 0.238081);
    let noise = fract(dot(vec2(171.0, 231.0), position) * vec3(1.0 / 103.0, 1.0 / 71.0, 1.0 / 97.0));
    let curve = below_white * mat3x3(1.60475, -0.53108, -0.07367, -0.10208, 1.10813, -0.00605, -0.00327, -0.07276, 1.07602);
    // 1.016540 is where the curve ends, and the noise lies around 0.
    return (1.016540 - 0.5 / 255.0) - curve + noise * (1.0 / 255.0);
}

// The picture of a leaf or a plant: `number` / 255, four in a row. It repeats, so 16 to 31 show the same leaves once more: these have fallen.
fn plant(uv: vec2<f32>, number: f32) -> vec2<f32> {
    let index = round(number * 255.0);
    let row = floor(index * 0.25);
    // Below every picture there is a free border.
    return (vec2(index - 4.0 * row, row) + uv * vec2(1.0, 0.9375)) * 0.25;
}

// Whether it is a picture of a twig, and not one of a plant on the ground.
fn is_twig(number: f32) -> bool {
    let index = round(number * 255.0);
    return index == 0.0 || (index > 3.5 && index < 7.5);
}

// Whether it is a leaf that lies on the ground.
fn has_fallen(number: f32) -> bool {
    return number > 15.5 / 255.0;
}

// How far the wind moves it: twigs as a whole, while the plants of the ground stand still at their foot, and what has fallen lies still.
fn hang(uv: vec2<f32>, number: f32) -> f32 {
    return select(select(1.0 - uv.y, 1.0, is_twig(number)), 0.0, has_fallen(number));
}

// Wind: where leaves that hang here are at the moment.
fn sway(point: vec3<f32>, amount: f32, time: f32) -> vec3<f32> {
    let phase = point.x * 0.35 + point.z * 0.27;
    let gust = 0.65 + 0.35 * sin(time * 0.43 + phase * 0.21);
    let swing = vec3(
        sin(time * 1.31 + phase + point.y * 0.5),
        0.4 * sin(time * 2.17 + phase * 1.7),
        cos(time * 1.13 + phase * 1.3),
    );
    return swing * (amount * gust);
}
