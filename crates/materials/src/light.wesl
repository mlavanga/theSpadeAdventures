// The light and the air of the forest, shared by all shaders of this crate. Everything here is cheap enough for every vertex.

struct Light {
    // xyz towards the sun, w: metres by which shadow lookups move off the surface
    to_sun: vec4<f32>,
    // rgb light of the sun, w: alpha below this is cut out
    sun: vec4<f32>,
    // rgb light from above, w: haze per metre
    sky: vec4<f32>,
    // rgb light from the ground, w: mist per metre at height 0
    bounce: vec4<f32>,
    // rgb light of the haze, w: height in metres after which a third of the mist is left
    haze: vec4<f32>,
    // rgb what the sun adds to the haze, w: how narrow that is
    glare: vec4<f32>,
    // rgb the sky between the leaves, w: share of the shafts, the pollen and the falling leaves
    zenith: vec4<f32>,
    // The coat of a surface: moss, gloss, relief in metres, sway in metres
    coat: vec4<f32>,
    // How many times its size the picture is laid over itself, and how strongly, how often it repeats, 1 / its mean brightness
    grain: vec4<f32>,
    // rgb light of its own
    glow: vec4<f32>,
}

// Where the light that reaches a point would meet height 0. All patterns of light are drawn there, so they follow the sun.
fn footprint(light: Light, point: vec3<f32>) -> vec2<f32> {
    return point.xz - light.to_sun.xz * (point.y / light.to_sun.y);
}

// Large sunny and shady parts of the forest: 0 where the roof of leaves is closed, 1 where it is open.
fn glade(foot: vec2<f32>) -> f32 {
    let across = sin(foot.x * 0.083 + 1.7 * sin(foot.y * 0.047));
    let along = sin(foot.y * 0.071 + 1.3 * sin(foot.x * 0.059) + 2.1);
    return smoothstep(-0.95, 0.75, across + along);
}

// What the air between the eye and a point adds (rgb) and hides (a).
fn haze(light: Light, eye: vec3<f32>, point: vec3<f32>, time: f32) -> vec4<f32> {
    return closed(mist(light, eye, point, time), distance(eye, point) * light.sky.a);
}

// What `mist` adds (rgb) and hides (a) together with the haze. `far`: the distance times the haze per metre.
fn closed(mist: vec4<f32>, far: f32) -> vec4<f32> {
    // Clear for longer than a plain fog, and closed where the forest ends.
    let hidden = 1.0 - exp(-far * far * (1.0 + 0.35 * far * far) - mist.a);
    return vec4(mist.rgb * hidden, hidden);
}

// The part of the haze that is the same at every reach: its light (rgb), and how much mist is between the eye and a point (a).
fn mist(light: Light, eye: vec3<f32>, point: vec3<f32>, time: f32) -> vec4<f32> {
    let way = point - eye;
    let distance = max(length(way), 0.001);
    let direction = way / distance;
    // Average density of the mist along the way, for one that falls off exponentially with the height.
    let rise = -way.y / light.haze.a;
    let slope = select((1.0 - exp(-rise)) / rise, 1.0, abs(rise) < 0.01);
    let density = exp(-max(point.y, 0.0) / light.haze.a) * slope;
    let banks = 1.0 + 0.55 * sin(point.x * 0.09 + time * 0.05) * sin(point.z * 0.075 - time * 0.04);
    return vec4(air_light(light, direction), light.bounce.a * distance * density * banks);
}

// Light that the haze sends towards the eye from this direction.
fn air_light(light: Light, direction: vec3<f32>) -> vec3<f32> {
    let toward = pow(saturate(dot(direction, light.to_sun.xyz) * 0.5 + 0.5), light.glare.a);
    let above = saturate(direction.y * 1.6);
    return light.haze.rgb + light.glare.rgb * toward + light.zenith.rgb * (0.22 * above);
}

// The picture of a leaf or a plant: `number` / 255, four in a row.
fn plant(uv: vec2<f32>, number: f32) -> vec2<f32> {
    let index = round(number * 255.0);
    let row = floor(index * 0.25);
    // Below every picture there is a free border.
    return (vec2(index - 4.0 * row, row) + uv * vec2(1.0, 0.9375)) * 0.25;
}

// How far the wind moves it: twigs as a whole, while the plants of the ground stand still at their foot.
fn hang(uv: vec2<f32>, number: f32) -> f32 {
    let index = round(number * 255.0);
    return select(1.0 - uv.y, 1.0, index == 0.0 || (index > 3.5 && index < 7.5));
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
