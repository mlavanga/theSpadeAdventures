// Leaves: which picture a card shows, and how the wind moves it. A leaf and its shadow come from two shaders, and both ask here.
//
// The tests compile this very file as Rust, see leaves.rs. So it keeps to what both languages have in common: no imports, no `var`, and the parts of a
// vector only one by one.

// Below this part of a picture, measured from above, nothing moves: there a twig sits on its bough, and a plant or a frond on its stem.
const STILL: f32 = 0.92;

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

// Twigs lie on flat cards, and seen from its edge a card is a long streak, so it is not drawn. From afar nobody sees that, and the trees need every
// leaf: up to 20 m nothing changes, from 40 m on a twig is drawn however it is turned, and from 47 m on this half more closes the holes between its
// leaves, through which the dark forest would show as single black pixels. Even more would draw a pale rim around it, because its smallest pictures
// are blurred. `square`: metres to the eye, times themselves.
fn from_afar(square: f32) -> f32 {
    return min(square * (1.0 / 1200.0) - 0.33, 1.5);
}

// How much of the wind a corner of a card gets: nothing at its foot, all of it at the tips of a twig. Plants of the ground stand in the lee of the
// trees and are shorter, above all the cushion, which is number 13. What has fallen lies still.
fn hang(uv: vec2<f32>, number: f32) -> f32 {
    let low = select(0.55, 0.2, round(number * 255.0) == 13.0);
    let most = select(select(low, 1.0, is_twig(number)), 0.0, has_fallen(number));
    return most * max(1.0 - uv.y * (1.0 / STILL), 0.0);
}

// How strong the wind is at a place, where 1 is the middle of a gust. Gusts run through the forest like waves, and none is like the last one.
// `gusts`: see `Light`. All movements come round within the hour after which `time` begins anew.
fn gust(gusts: vec4<f32>, x: f32, z: f32, time: f32) -> f32 {
    let front = x * gusts.x + z * gusts.y - gusts.z * time;
    let across = z * gusts.x - x * gusts.y;
    let swell = 0.5 + 0.5 * sin(front + 1.2 * sin(0.375 * front + 1.7 * across));
    return mix(gusts.w, 1.0, swell * swell);
}

// Metres by which the wind moves something at a point. `share`: how much of the wind it gets. `wind`, `gusts`: see `Light`.
fn sway(wind: vec4<f32>, gusts: vec4<f32>, point: vec3<f32>, share: f32, time: f32) -> vec3<f32> {
    let strength = share * gust(gusts, point.x, point.z, time);
    // A bough swings slowly, and its neighbour a little later. The wind bends it over, and between two gusts it comes back.
    let place = 0.35 * point.x + 0.50 * point.y + 0.27 * point.z;
    let ahead = 0.40 + 0.45 * sin(wind.y * time + place);
    let aside = sin(1.37 * wind.y * time + 1.7 * place);
    let bough = strength * wind.x;
    // Every leaf trembles for itself.
    let leaf = strength * wind.z * sin(wind.w * time + 9.0 * point.x + 11.0 * point.y + 7.0 * point.z);
    // The way of the gusts, one metre long
    let unit = inverseSqrt(gusts.x * gusts.x + gusts.y * gusts.y);
    let east = gusts.x * unit;
    let south = gusts.y * unit;
    return vec3(
        bough * (ahead * east - 0.42 * aside * south) + 0.5 * leaf,
        bough * (0.30 * aside) + 0.7 * leaf,
        bough * (ahead * south + 0.42 * aside * east) - 0.5 * leaf,
    );
}

// Metres by which a spot of light moves on the ground: as much as the leaves above it that let it through, but it does not tremble.
fn stir(wind: vec4<f32>, gusts: vec4<f32>, x: f32, z: f32, time: f32) -> vec2<f32> {
    let boughs = sway(vec4(wind.x, wind.y, 0.0, 0.0), gusts, vec3(x, 0.0, z), 1.0, time);
    return vec2(boughs.x, boughs.z);
}
