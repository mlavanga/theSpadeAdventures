// The lean look of the forest: one sun with one shadow map, light from above and below, relief, moss, wetness, light through
// leaves, haze. Leaves are lit per vertex, everything else per pixel. The forest covers the picture several times over, so every
// instruction of a fragment shader counts: what changes evenly over a triangle comes from the vertices.
//
// FAR is the program for the meshes of the distance (`Coarse`). It leaves out what nobody sees there: single tufts of moss, the relief of the
// larger picture and soft edges of shadows. Nearby these are gone just before the distance begins, see `nearness` and `soft_shadow`.
//
// Only what is wet pays for the water on it: two more lookups and the light of the haze in the direction that it mirrors.
//
// WATER is the surface of floods and streams. It is drawn before the ground and hides it: one sees the picture of the ground through it, and at
// the shore that is the ground itself. So it needs no blending, and the ground below costs nothing.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::position_world_to_clip,
};
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import ts_materials::leaves::{from_afar, hang, has_fallen, is_twig, plant, stir, sway};
import ts_materials::light::{GAPS, Light, air_light, closed, footprint, glade, mist, shown, under_roof};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;
// rgb colour, a: coverage of leaves, or else the height of the relief from 0 to 1
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;
// r light through the roof of leaves, g patches, b height of moss, a the root of its brightness
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var pattern_sampler: sampler;
// How steep the relief is to the right and down: 128 is flat, 1 and 255 are STEEPEST heights per width of the picture. Of water: its ripples
@if(!FOLIAGE)
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var slope_texture: texture_2d<f32>;

// The wood in and around the water: see mirror.rs. A texel holds the metres to the east and south from its middle to the nearest trunk, the radius of
// that, and two numbers in one: before the point which thing lies nearby in the water, and behind it how far away the second trunk is, as a share of
// FARTHEST. The row below the map says where these things lie.
@if(WATER)
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var wood_texture: texture_2d<f32>;
// Texels per side of that map
@if(WATER)
const SIDE: f32 = 512.0;
@if(WATER)
const FARTHEST: f32 = 8.5;
// How a mirrored ray is followed over it: with at most so many lookups, at least so many metres from one to the next, and never beyond the last
// number, where the map may end.
@if(WATER)
const LOOKUPS: f32 = 10.0;
@if(WATER)
const LEAP: f32 = 0.8;
@if(WATER)
const LAST: f32 = 42.0;
// Metres between which the picture of a trunk fades, because beyond them a ray does not always get to it
@if(WATER)
const FADES: vec2<f32> = vec2(26.0, 46.0);
// Its edge is so soft to both sides, in metres for every metre to it.
@if(WATER)
const EDGE: f32 = 0.008;
// Nothing that lies in the water is higher than this, in metres.
@if(WATER)
const HIGHEST: f32 = 1.0;

// Like in photos.rs
@if(!FOLIAGE)
const STEEPEST: f32 = 128.0;

// Metres after which the hollows repeat in which water stands.
@if(!FOLIAGE && !GLOW && !POOL)
const HOLLOWS: f32 = 13.0;

// What water mirrors: metres from the ground to the roof of leaves, and after how many metres the roof and the trunks below it repeat.
@if(!FOLIAGE && !GLOW)
const ROOF: vec2<f32> = vec2(38.0, 28.0);

// Metres from the eye up to which the edges of shadows are soft.
@if(!FOLIAGE)
const SOFT: f32 = 14.0;

// Metres from the eye, at a reach of 1, beyond which the meshes of the distance begin: the first level in `assets/data/world.ron`.
@if(!FOLIAGE)
const COARSE: f32 = 16.0;

// The pattern without its marks: its smallest version, one texel.
@if(FAR)
const PLAIN: vec4<f32> = vec4(0.0, 0.5255, 0.5255, 0.5059);

// By how many of its smaller versions a picture is blurred there: then only the smallest is left, one texel.
@if(!FOLIAGE && !FAR)
const BLURRED: f32 = 10.0;

const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

// What the corners of the water say, like in `water.rs` of ts_flora: the depth that alpha 0 stands for, how much more alpha 1 is, and how much the
// normal leans for every metre per second of the current.
@if(WATER)
const LEAST: f32 = -0.85;
@if(WATER)
const RANGE: f32 = 1.785;
@if(WATER)
const LEAN: f32 = 0.1;
// By how many pictures water is moved to the right in the meshes of the distance.
@if(!FOLIAGE && !WATER)
const OPEN: f32 = 4096.0;

// Seconds that a ripple lives. Two pictures of them take turns, each of them begins anew while only the other one is seen. If one of them ran on
// for ever, the current, which is fast in the middle and slow at the bank, would tear it.
@if(WATER)
const LIVES: f32 = 2.6;

// What is made like a leaf and is none: from this number of a picture on it has the colour of its corners, and from the other one on it glows in it
// as well. ts_flora counts the same way (geometry.rs).
@if(FOLIAGE)
const DYED: f32 = 32.0;
@if(FOLIAGE)
const GLOWS: f32 = 48.0;
// 1 / the colour of the spot of the picture that lies on all of it
@if(FOLIAGE)
const PLAIN: vec3<f32> = vec3(5.7, 3.8, 10.9);

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The place in the picture, zw: the place in the pattern of the light through the leaves
    @location(0) uv: vec4<f32>,
    // Where the shadow is looked up, a little off the surface, w: distance along the view direction
    @location(1) world: vec4<f32>,
    // Solid: rgb tint and baked shade. Leaves: the light in the shade times the tint. a: how open the roof of leaves is
    @location(2) tint: vec4<f32>,
    // rgb light of the haze, a: how much mist is in front of it
    @location(3) mist: vec4<f32>,
    // Solid: the normal, a: how well moss grows here. Leaves: the light of the sun times the tint, a: how much the wet leaf shines.
    // Water: metres per second to the east and south, z: how steep its ripples are
    @location(4) normal: vec4<f32>,
    // From here to the eye. Solid, w: how wet it is, and more than 1 on open water. Leaves, w: 1 on twigs, 0 on plants of the ground.
    // Water, w: how many metres deep it is
    @location(5) way: vec4<f32>,
    // Where a leaf passes the line from the eye to the hero, in metres to the right and up, z: how many metres before him
    @if(FOLIAGE)
    @location(6) sight: vec3<f32>,
    // Metres from the hero to the east and south, z: how steep the rings around him are, w: how high he rises above the water
    @if(WATER)
    @location(6) hero: vec4<f32>,
}

// Light in the shade on a surface with this normal: from above, from the ground, and more of it from where the sun is.
// `toward`: how much the surface faces the sun, from -1 to 1.
fn shade_on(normal: vec3<f32>, toward: f32) -> vec3<f32> {
    let side = light.glow.a * toward;
    return mix(light.bounce.rgb, light.sky.rgb, normal.y * 0.5 + 0.5) * (1.0 + side * vec3(1.15, 1.0, 0.80));
}

@vertex
fn vertex(packed: Vertex) -> Varying {
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0)).xyz;
    // Meshes are only moved, never turned or scaled.
    var normal = vertex.normal;

    var out: Varying;
    @if(FOLIAGE) {
        let moved = sway(light.wind, light.gusts, world.xyz, hang(vertex.uv, vertex.color.a), globals.time);
        world += moved;
        // Leaves turn when they move, so one sees by their light how a gust runs through the crowns, also where the way itself is less than a pixel.
        normal = normalize(normal + moved * light.coat.w);
    } @elif(!WATER) {
        // Stems thinner than a pixel would break up into dashes. On a trunk nobody sees half a pixel.
        let ahead = -dot(world - view.world_position, view.world_from_view[2].xyz);
        let pixel = 2.0 * max(ahead, 0.0) / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
        world += normal * (light.own.z * pixel);
    }
    // Open water in the meshes of the distance lies in the ground, and in its picture it is so far to the right that no ground is there.
    @if(!FOLIAGE && !WATER)
    let is_water = vertex.uv.x > 0.5 * OPEN;
    @if(!FOLIAGE && !WATER)
    normal = select(normal, vec3(0.0, 1.0, 0.0), is_water);
    @if(WATER)
    normal = vec3(0.0, 1.0, 0.0);
    let toward = dot(normal, light.to_sun.xyz);
    let way = view.world_position - world;
    let foot = footprint(light, world);
    let open = glade(foot);
    out.position = position_world_to_clip(world);
    out.mist = mist(light, view.world_position, world, globals.time);
    @if(FOLIAGE) {
        out.uv = vec4(plant(vertex.uv, vertex.color.a), foot / GAPS);
        out.world = vec4(world + light.to_sun.xyz * (3.0 * light.to_sun.w), out.position.w);
        out.way = vec4(way, select(0.0, 1.0, is_twig(vertex.color.a)));
        // `sight.rs` of ts_render writes where the hero is: how many metres ahead, and to the right and up for each of them.
        let hero = view.color_grading.midtone_range;
        let line = vec2(floor(hero.y) / 512.0, fract(hero.y) * 4.0) - 2.0;
        let across = -vec2(dot(way, view.world_from_view[0].xyz), dot(way, view.world_from_view[1].xyz));
        out.sight = vec3(across - line * out.position.w, hero.x - out.position.w);
        let to_eye = normalize(way);
        // Seen against the sun a leaf glows, because the light comes through it, and that is yellower than what is thrown back.
        let against = saturate(0.45 - 0.75 * dot(to_eye, light.to_sun.xyz));
        let lit = saturate(toward * 0.65 + 0.35);
        // Below what has fallen there is no light that could come through.
        let through = select((0.16 + 1.15 * against * against) * min(lit * 4.0, 1.0), 0.0, has_fallen(vertex.color.a));
        // Some trees are fresher, others darker.
        let kind = sin(world.x * 0.19 + 1.3) * sin(world.z * 0.23) * 0.5 + 0.5;
        let dull = vec3(dot(vertex.color.rgb, vec3(0.30, 0.55, 0.15)));
        let green = mix(dull, vertex.color.rgb, 0.74) * mix(vec3(0.94, 1.12, 1.00), vec3(1.44, 1.30, 0.88), kind);
        let number = round(vertex.color.a * 255.0);
        let fresh = select(green, vertex.color.rgb * PLAIN, number >= DYED);
        // Bright air behind a leaf shines through it as well, or the crowns before the sun would be black wherever no sun gets to them. Behind what
        // one looks down at is the ground, and it is dark.
        let clear = select(light.sharp.z * saturate(1.0 - 1.5 * to_eye.y), 0.0, has_fallen(vertex.color.a));
        let behind = out.mist.rgb * vec3(0.75, 1.0, 0.25) * clear;
        // It breathes slowly, and its neighbour a little later.
        let breath = select(0.0, 0.85 + 0.15 * sin(0.9 * globals.time + 0.8 * world.x + 1.1 * world.z), number >= GLOWS);
        out.tint = vec4(fresh * (shade_on(normal, toward) * (0.95 + 0.22 * open) + behind + light.glow.rgb * breath), open);
        // What is no leaf has no wax on it.
        let wax = select(light.coat.y, 0.0, number >= DYED);
        let shine = wax * pow(saturate(dot(normal, normalize(to_eye + light.to_sun.xyz))), 9.0);
        // The shine is white, so it is measured against the light that it gets here.
        let sunny = fresh.g * (lit + 1.38 * through);
        out.normal = vec4(fresh * light.sun.rgb * (lit + through * vec3(1.02, 1.38, 0.36)), shine * lit / max(sunny, 0.05));
    } @else {
        // The leaves of the roof move in the wind, and so do the spots of light between their shadows.
        let spots = foot + stir(light.wind, light.gusts, foot.x, foot.y, globals.time);
        @if(WATER)
        out.uv = vec4(vertex.uv * light.grain.z, spots / GAPS);
        @else
        out.uv = vec4((vertex.uv - vec2(select(0.0, OPEN, is_water), 0.0)) * light.grain.z, spots / GAPS);
        out.world = vec4(world + (normal + light.to_sun.xyz) * light.to_sun.w, out.position.w);
        @if(WATER)
        out.way = vec4(way, vertex.color.a * RANGE + LEAST);
        // The first drops change a surface the most.
        @else
        out.way = vec4(way, select(1.0 - vertex.color.a * vertex.color.a, 30.0, is_water));
        // Every tree has a colour of its own, and so has every piece of ground.
        let kind = sin(world.x * 0.23 + 1.1) * sin(world.z * 0.19 + 0.4) * 0.5 + 0.5;
        let pale = sin(world.x * 0.131 + 2.0 * sin(world.z * 0.083));
        let tone = mix(vec3(1.16, 0.98, 0.80), vec3(0.82, 0.98, 1.12), kind) * (1.0 + 0.24 * pale);
        // Little light reaches the corner in which it begins.
        let corner = 1.0 - light.own.y * exp(-4.0 * max(vertex.uv.y, 0.0));
        out.tint = vec4(vertex.color.rgb * mix(vec3(1.0), tone, light.own.x) * corner, open);
        @if(WATER) {
            let flow = vertex.normal.xz / (vertex.normal.y * LEAN);
            let breeze = normalize(light.gusts.xy) * light.ripples.w;
            out.normal = vec4(flow + breeze, light.ripples.y + light.ripples.z * length(flow), 0.0);
            // One metre above his soles, see above. Without him it is 0 m ahead.
            let hero = view.color_grading.midtone_range;
            let line = vec2(floor(hero.y) / 512.0, fract(hero.y) * 4.0) - 2.0;
            let him = view.world_position + (view.world_from_view * vec4(line, -1.0, 0.0)).xyz * hero.x;
            let deep = world.y + 1.0 - him.y;
            let wades = smoothstep(0.02, 0.25, deep) * step(deep, 1.8) * step(0.1, hero.x);
            out.hero = vec4(world.xz - him.xz, light.murk.a * wades, select(0.0, 1.75 - deep, hero.x > 0.1 && deep > -0.6));
        } @else {
            // Moss grows where it is wet: on top, near the ground, in patches.
            let wet = light.coat.x * (0.40 + 0.60 * normal.y + 0.40 * exp(-max(world.y - light.own.w, 0.0) * 0.18));
            let patches = sin(world.x * 0.8 + 2.0 * sin(world.y * 0.55 + world.z * 0.3)) * sin(world.z * 0.7 + 1.3 * sin(world.x * 0.45));
            // As `fragment` needs it.
            out.normal = vec4(normal, select((wet + 0.32 * patches - 0.275) / 0.48, -9.0, is_water));
        }
    }
    return out;
}

// What the roof of leaves and the things nearby let through of the sun: 1 where nothing is in its way. `facing`: 0 where the surface looks
// away from the sun, so that nothing has to be looked up.
fn sunlight(in: Varying, facing: f32) -> f32 {
    let gaps = textureSample(pattern_texture, pattern_sampler, in.uv.zw).r;
    let roof = under_roof(gaps, in.tint.a) * step(0.001, facing);
    let cascade = &lights.directional_lights[0].cascades[0];
    let near = saturate(((*cascade).far_bound - in.world.w) * 0.12);
    // Half of all pixels get no sun anyway, and the lookups are what costs most.
    if near == 0.0 || roof < 0.01 {
        return roof * 0.85;
    }
    // The projection of a sun has no perspective, so w stays 1.
    let clip = ((*cascade).clip_from_world * vec4(in.world.xyz, 1.0)).xyz;
    let at = clip.xy * vec2(0.5, -0.5) + 0.5;
    @if(FOLIAGE)
    // Some light comes through the leaves above.
    return roof * (0.85 + near * (0.78 * sample_shadow_map_hardware(at, clip.z, 0) - 0.63));
    @elif(FAR)
    return roof * (0.85 + near * (sample_shadow_map_hardware(at, clip.z, 0) - 0.85));
    @else
    return roof * (0.85 + near * (soft_shadow(at, clip.z, in.world.w) - 0.85));
}

// Four lookups that each blend four texels. From afar one is enough: nobody sees how soft the edge of a shadow is there. The meshes of the
// distance have only one, and if they begin early, it is the same just before them.
@if(!FOLIAGE && !FAR)
fn soft_shadow(at: vec2<f32>, depth: f32, away: f32) -> f32 {
    if away * max(1.0 / SOFT, haze() / (0.88 * COARSE * light.cool.a)) > 1.0 {
        return sample_shadow_map_hardware(at, depth, 0);
    }
    // The map is as many texels wide as the cascade has in the world.
    let cascade = &lights.directional_lights[0].cascades[0];
    let to_world = (*cascade).clip_from_world;
    let texel = 0.6 * (*cascade).texel_size * length(vec3(to_world[0].x, to_world[1].x, to_world[2].x));
    return 0.25 * (sample_shadow_map_hardware(at + vec2(-0.4, -1.0) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(1.0, -0.4) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(0.4, 1.0) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(-1.0, 0.4) * texel, depth, 0));
}

// Turns the normal by the slope of a relief: how many metres it rises over the width of the picture, to the right and down.
// After Morten Mikkelsen, "Bump Mapping Unparametrized Surfaces on the GPU". `way`: to the eye.
@if(!FOLIAGE)
fn tilt(normal: vec3<f32>, way: vec3<f32>, uv: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let across = dpdx(way);
    let down = dpdy(way);
    let first = cross(down, normal);
    let second = cross(normal, across);
    let area = dot(across, first);
    // How much it rises from this pixel to its neighbours
    let rise = vec2(dot(slope, dpdx(uv)), dot(slope, dpdy(uv))) * sign(area);
    return normalize(normal * max(abs(area), 1.0e-9) + rise.x * first + rise.y * second);
}

// How thick the haze is, per metre. It changes with the reach, so the camera knows it: if this were in the material, the engine would have to
// prepare every mesh of the forest again. The engine shows it only to the fragment shader.
fn haze() -> f32 {
    @if(DISTANCE_FOG)
    return fog.be.x;
    @else
    return light.cool.a;
}

// How far away something is for the haze: the metres from the eye times its thickness, times themselves. The meshes of the distance begin where
// this is `COARSE` times the haze at a reach of 1, times itself: they move with the reach, and the haze with them.
fn farness(way: vec3<f32>) -> f32 {
    return dot(way, way) * (haze() * haze());
}

// 1 near the eye, and less and less over the last three tenths of the way to the first meshes that wear the program for the distance. What it
// leaves out has faded there, so nobody sees where they begin.
@if(!FOLIAGE && !FAR)
fn nearness(far: f32) -> f32 {
    let begins = COARSE * light.cool.a;
    return saturate(1.96 - far * (1.96 / (begins * begins)));
}

// How much water stands here, from 0 to 1: where the relief is low, but not on a slope, and the wetter it is, the higher.
@if(!FOLIAGE && !GLOW && !POOL)
fn standing(in: Varying, height: f32) -> f32 {
    // Over one or two metres the ground lies lower here and higher there. Without that every puddle would be as small as a leaf.
    let hollow = textureSampleLevel(pattern_texture, pattern_sampler, in.world.xz * (1.0 / HOLLOWS), 2.0).g;
    return saturate(8.0 * (light.soak.z * in.way.w * in.normal.y * (0.2 + 1.6 * hollow) - height));
}

// What water mirrors. The haze is as bright as it is in the direction in which one sees it, so towards the sun it is warm. Trunks and stems stand
// dark in it, and higher up there is the roof of leaves with the sky in its gaps. One lookup shows both. At a flat angle all of it is equally far
// away, so that trunks are narrow and upright, and they pass by when the eye moves.
// `whole`: the direction that the whole surface mirrors, `bump`: the one that this bump mirrors. If every bump mirrored another trunk, it would
// glitter in every pixel. `calm`: 1 for standing water, which shows them clearly, 0 for wet leaves. `dark`: how bright a trunk is before the haze.
@if(!FOLIAGE && !GLOW)
fn mirrored_forest(in: Varying, whole: vec3<f32>, bump: vec3<f32>, calm: f32, dark: f32) -> vec3<f32> {
    let at = (in.world.xz + whole.xz * (ROOF.x / max(whole.y, 0.38))) * (1.0 / ROOF.y);
    let pattern = textureSampleLevel(pattern_texture, pattern_sampler, at, 4.5 - 2.5 * calm).rg;
    let between = saturate((pattern.g - 0.5 * pattern.r - 0.28) * (4.0 + 4.0 * calm));
    let gaps = saturate(2.2 * pattern.r - 0.35) * (0.3 + 0.7 * in.tint.a);
    let above = smoothstep(0.30, 0.75, whole.y);
    return air_light(light, bump) * mix(dark + (1.0 - dark) * between, 0.25, above) + light.zenith.rgb * (gaps * above * (0.3 + 0.7 * calm));
}

// What the air adds (rgb), and which share of the surface is still seen (a).
fn air_before(in: Varying, far: f32) -> vec4<f32> {
    return closed(light, in.mist, in.tint.a, far);
}

fn finish(color: vec3<f32>, position: vec4<f32>, air: vec4<f32>) -> vec4<f32> {
    let seen = color * air.a + air.rgb;
    @if(TONEMAP_IN_SHADER)
    return vec4(shown(seen, position.xy), 1.0);
    @else
    return vec4(seen, 1.0);
}

// How much is left of a twig: it lies on a flat card, and from its edge that is a long green streak. `square`: metres to the eye, times
// themselves.
@if(FOLIAGE)
fn turned(way: vec4<f32>, square: f32) -> f32 {
    let flat = cross(dpdx(way.xyz), dpdy(way.xyz));
    let ahead = dot(flat, way.xyz);
    let facing = ahead * ahead / max(dot(flat, flat) * square, 1.0e-20);
    return max(smoothstep(0.006, 0.09, facing), max(from_afar(square), 1.0 - way.w));
}

// Whether a leaf before the hero is drawn at this pixel: they open around him, as wide and as high as he is with his weapon, and thin out
// towards the opening.
@if(FOLIAGE)
fn aside(in: Varying) -> f32 {
    let at = in.sight.xy * ((in.sight.z + in.world.w) / in.world.w) * vec2(1.05, 0.72);
    let left = max(smoothstep(0.30, 1.25, dot(at, at)), 1.0 - smoothstep(0.1, 0.45, in.sight.z));
    return step(fract(dot(vec2(171.0, 231.0), in.position.xy) * (1.0 / 71.0)), left);
}

@if(FOLIAGE)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, in.uv.xy);
    let square = dot(in.way.xyz, in.way.xyz);
    var left = base.a * turned(in.way, square);
    // Most leaves are behind him.
    if in.sight.z > 0.1 {
        left *= aside(in);
    }
    // Right before the eye a fern would cover half of the picture: it thins out over the last metre and a bit.
    let grain = fract(dot(vec2(171.0, 231.0), in.position.xy) * (1.0 / 71.0));
    if left < light.sun.a || square < 1.0 + 4.0 * grain {
        discard;
    }
    let sun = sunlight(in, 1.0);
    // Leaves that lie on top are brighter in the photograph, so they also get more of the light. In the distance, where a leaf is smaller than a pixel,
    // that would only glitter.
    let top = mix(min(dot(base.rgb, LUMA) * light.grain.w, 2.5), 1.0, min(square * light.sharp.y, 1.0));
    let color = base.rgb * (0.45 + 0.55 * top) * (in.tint.rgb + in.normal.rgb * sun)
        + in.normal.rgb * (sun * in.normal.a * top * top);
    return finish(color, in.position, air_before(in, farness(in.way.xyz)));
}

// The ripples at this place: how steep the water rises to the east and to the south.
@if(WATER)
fn ripples(in: Varying) -> vec2<f32> {
    let begun = globals.time / LIVES;
    let ages = fract(vec2(begun, begun + 0.5));
    // Each of them is seen best in the middle of its life.
    let other = abs(2.0 * ages.x - 1.0);
    let first_at = (in.world.xz - in.normal.xy * (LIVES * ages.x)) * light.ripples.x + 0.37 * floor(begun);
    let other_at = (in.world.xz - in.normal.xy * (LIVES * ages.y)) * (1.37 * light.ripples.x) + 0.61 * floor(begun + 0.5);
    let first = textureSample(slope_texture, base_sampler, first_at).rg - 128.0 / 255.0;
    // The other one is turned, or one would see twice the same.
    let turned = textureSample(slope_texture, base_sampler, vec2(0.8 * other_at.x - 0.6 * other_at.y, 0.6 * other_at.x + 0.8 * other_at.y)).rg
        - 128.0 / 255.0;
    let second = vec2(0.8 * turned.x + 0.6 * turned.y, 0.8 * turned.y - 0.6 * turned.x);
    // Where both are seen they cancel each other out a little. 6 of the picture are the usual slope.
    let mixed = mix(first, second, other) * (6.0 * in.normal.z * inverseSqrt(other * other + (1.0 - other) * (1.0 - other)));
    let away = length(in.hero.xy);
    return mixed + in.hero.xy * (in.hero.z * sin(11.0 * away - 8.0 * globals.time) * exp2(-1.3 * away) / max(away, 0.3));
}

// How much of the pixel of a mirrored ray is filled by the log with this number, which lies in the water. It counts as a cylinder.
// `way`: the ray seen from above, `rise`: how many metres it rises for each of them.
@if(WATER)
fn lying_ahead(place: vec2<f32>, way: vec2<f32>, rise: f32, number: i32) -> f32 {
    let middle = textureLoad(wood_texture, vec2(2 * number - 2, i32(SIDE)), 0);
    // xy: from the middle to an end, z: the radius, w: how high the axis is above the water
    let form = textureLoad(wood_texture, vec2(2 * number - 1, i32(SIDE)), 0);
    let to = light.trunks.xy + (middle.xy + 0.5) * light.trunks.w + middle.zw - place;
    let long = length(form.xy);
    let axis = form.xy / long;
    // How fast the ray runs along the axis and across it, and how far it is to the middle in both directions
    let along = vec2(dot(way, axis), dot(to, axis));
    let across = vec2(way.x * axis.y - way.y * axis.x, to.x * axis.y - to.y * axis.x);
    // Seen in the direction of its axis it is a disc: how closely the ray passes the middle of that, where it does so, and how far before and after
    // that place it is still inside.
    let speed = across.x * across.x + rise * rise;
    let beside = abs(across.y * rise - form.w * across.x) * inverseSqrt(speed);
    let closest = (across.x * across.y + rise * form.w) / speed;
    let within = sqrt(max(form.z * form.z - beside * beside, 0.0) / speed);
    let ends = (along.y + vec2(-long, long)) / select(along.x, 1.0e-4, abs(along.x) < 1.0e-4);
    let enters = max(max(closest - within, min(ends.x, ends.y)), 0.0);
    let leaves = min(closest + within, max(ends.x, ends.y));
    return smoothstep(0.0, 0.03, form.z - beside) * saturate(10.0 * (leaves - enters));
}

// How much of the pixel of a mirrored ray is filled by wood: by trunks, as clearly as the haze shows them, and by what lies in the water. `way` and
// `rise` as above.
// Every texel says exactly where its nearest trunk stands, so it does not matter how thin that is, nor whether the ray has just leapt over it. When
// the distance itself was on the map, small trees got lost between the texels. A trunk that the ray passes no longer holds it up either: from there
// it may go as far as to the second one.
@if(WATER)
fn wood_ahead(place: vec2<f32>, way: vec2<f32>, rise: f32) -> f32 {
    let start = (place - light.trunks.xy) * light.trunks.z;
    var gone = 0.0;
    // How much of the pixel is still free, how far away the last trunk was, and which thing was the last one
    var free = 1.0;
    var last = 0.0;
    var known = 0.0;
    for (var lookup = 0; lookup < i32(LOOKUPS); lookup += 1) {
        let at = start + way * (gone * light.trunks.z);
        let texel = floor(at);
        let near = textureLoad(wood_texture, vec2<i32>(texel), 0);
        let number = floor(near.w);
        if number != known && gone * rise < HIGHEST {
            known = number;
            if number > 0.0 {
                free *= 1.0 - lying_ahead(place, way, rise, i32(number));
            }
        }
        let to = near.xy - (at - texel - 0.5) * light.trunks.w;
        // Counted from the beginning of the ray, so it is the same for the same trunk, and each of them counts once.
        let along = gone + dot(to, way);
        if along > 0.0 && abs(along - last) > 0.05 {
            last = along;
            let beside = abs(to.x * way.y - to.y * way.x) - near.z;
            let fills = 1.0 - smoothstep(-EDGE, EDGE, beside / max(along, 0.1));
            if fills > 0.0 {
                // The haze before it, see `closed`
                let far = along * along * (haze() * haze());
                free *= 1.0 - fills * exp2(-far * (1.4427 + 0.50494 * far)) * (1.0 - smoothstep(FADES.x, FADES.y, along));
                // Whatever is behind it stays hidden.
                if fills == 1.0 {
                    break;
                }
            }
        }
        gone += max((near.w - number) * FARTHEST, LEAP);
        if gone > LAST {
            break;
        }
    }
    return 1.0 - free;
}

@if(WATER)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let square = dot(in.way.xyz, in.way.xyz);
    let nearby = inverseSqrt(square);
    let to_eye = in.way.xyz * nearby;
    let ripple = ripples(in);
    let normal = normalize(vec3(-ripple.x, 1.0, -ripple.y));

    // The bottom. The light bends on its way out of the water, so it seems to lie higher, and the ripples shake it.
    let deep = max(in.way.w, 0.0);
    let bottom_at = in.uv.xy - (to_eye.xz * 0.95 + ripple * 0.6) * (deep * light.grain.z / 3.5);
    let base = textureSample(base_texture, base_sampler, bottom_at);
    let again = textureSample(base_texture, base_sampler, bottom_at * light.grain.x + 0.37);
    let over = saturate(light.soak.w * (again.a - base.a));
    let height = mix(base.a, again.a, over);
    let varied = mix(base.rgb * mix(1.0, dot(again.rgb, LUMA) * light.grain.w, light.grain.y), again.rgb, over);
    // Water stands in the hollows of the wet ground, see `standing`, and rises from there: single leaves still look out of it at the shore.
    let hollow = textureSampleLevel(pattern_texture, pattern_sampler, in.world.xz * (1.0 / HOLLOWS), 2.0).g;
    let under = saturate(8.0 * (light.soak.z * (0.2 + 1.6 * hollow) + in.way.w * light.swallow.w - height));

    let facing = light.to_sun.y;
    let sun = sunlight(in, 1.0);
    let sunny = light.sun.rgb * (facing * sun);
    let ambient = shade_on(vec3(0.0, 1.0, 0.0), facing) * (0.95 + 0.22 * in.tint.a);
    let dark = 1.0 - light.soak.x * saturate(1.3 - 1.5 * dot(varied, LUMA)) * max(0.55 + 0.45 * facing * sun, under);
    let bottom = varied * in.tint.rgb * dark * (sunny + ambient * (0.55 + 0.60 * height));
    let left = exp2(-light.swallow.rgb * deep);
    let body = mix(light.murk.rgb * (sunny + ambient), bottom, left);

    let edge = 1.0 - saturate(dot(normal, to_eye));
    let share = (0.03 + 0.97 * edge * edge * edge * edge) * under;
    // Long waves bend the trunks in it, and each ripple mirrors another part of the haze.
    let calm = normalize(vec3(-0.3 * ripple.x, 1.0, -0.3 * ripple.y));
    let whole = 2.0 * dot(calm, to_eye) * calm - to_eye;
    let bump = 2.0 * dot(normal, to_eye) * normal - to_eye;
    // What stands farther away than the map can say is pale.
    var mirrored = mirrored_forest(in, whole, bump, 0.4, 0.72);
    let flat = max(length(whole.xz), 0.01);
    let ahead = whole.xz / flat;
    if light.trunks.z > 0.0 {
        let wood = wood_ahead(in.world.xz, ahead, max(whole.y / flat, 0.01));
        // One sees the side of it that looks here: against the sun that is the dark one.
        let bark = (0.45 - 0.55 * dot(whole.xz, light.to_sun.xz)) * (0.5 + 0.9 * in.tint.a);
        mirrored = mix(mirrored, light.sky.rgb * vec3(0.150, 0.125, 0.075) * bark, wood);
    }
    // The hero, as wide as his shoulders: how far away the ray passes him, and at which height.
    if in.hero.w > 0.0 {
        let along = -dot(in.hero.xy, ahead);
        let beside = length(in.hero.xy + ahead * along);
        let head = in.hero.w - along * whole.y / flat;
        let him = (1.0 - smoothstep(0.20, 0.34, beside)) * step(0.0, along) * smoothstep(-0.05, 0.15, head);
        mirrored = mix(mirrored, light.sky.rgb * vec3(0.110, 0.085, 0.070), him);
    }
    // The sun is small in water, and therefore bright.
    let close = saturate(dot(bump, light.to_sun.xyz));
    let close_4 = close * close * close * close;
    let close_16 = close_4 * close_4 * close_4 * close_4;
    let close_64 = close_16 * close_16 * close_16 * close_16;
    let spark = light.sun.rgb * (4.2 * close_64 * close_64 * under * sun);
    return finish(body * (1.0 - share) + mirrored * share + spark, in.position, air_before(in, farness(in.way.xyz)));
}

@if(!FOLIAGE && !WATER)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let far = farness(in.way.xyz);
    @if(FAR)
    let near = 0.0;
    @else
    let near = nearness(far);
    // At a flat angle a picture blurs, so near the eye it is read a little sharper. That costs less than more samples.
    let clear = -light.sharp.x * near;
    let base = textureSampleBias(base_texture, base_sampler, in.uv.xy, clear);
    let again_uv = in.uv.xy * light.grain.x + 0.37;
    let again = textureSampleBias(base_texture, base_sampler, again_uv, clear);
    let pattern_uv = in.uv.xy * (4.7 / light.grain.z);
    @if(FAR)
    let pattern = PLAIN;
    @elif(GLOW || POOL)
    let pattern = textureSample(pattern_texture, pattern_sampler, pattern_uv);
    @else
    let pattern = textureSampleBias(pattern_texture, pattern_sampler, pattern_uv, BLURRED * (1.0 - near));

    // Where the larger picture is higher, it lies on the small one and on the moss, so that its leaves and clods stay whole. Few of them lie
    // where moss grows.
    let over = saturate(light.soak.w * (again.a - base.a - 0.25 * in.normal.a));
    let height = mix(base.a, again.a, over);
    var under = 0.0;
    @if(!GLOW && !POOL) {
        if in.way.w > 0.0 {
            under = standing(in, height);
        }
    }

    // Moss begins in the cracks and closes over them, here more and there less: a smooth step from 0.14 to 0.62 of
    // `wet` + 0.45 (again - 0.5) + 0.62 (0.5 - base) + 0.22 (patches + height of moss - 1).
    let grow = saturate(in.normal.a + 0.9375 * again.a - 1.2917 * base.a + 0.4583 * (pattern.g + pattern.b));
    let moss = grow * grow * (3.0 - 2.0 * grow) * (1.0 - over);
    // Moss lies soft over the relief, and water is flat. Of the large picture there is less where it does not lie on top.
    let steep = STEEPEST * 255.0 / 127.0 * light.coat.z;
    var slopes = (1.0 - over) * (textureSample(slope_texture, base_sampler, in.uv.xy).rg - 128.0 / 255.0);
    @if(!FAR)
    let share = 0.8 * mix(min(light.grain.x, 1.0), 1.0, over);
    @if(GLOW || POOL)
    slopes += share * (textureSample(slope_texture, base_sampler, again_uv).rg - 128.0 / 255.0);
    @elif(!FAR)
    slopes += share * (textureSampleBias(slope_texture, base_sampler, again_uv, BLURRED * (1.0 - near)).rg - 128.0 / 255.0);
    let slope = slopes * ((steep - 0.6 * steep * moss) * (1.0 - under));
    let normal = tilt(in.normal.xyz, in.way.xyz, in.uv.xy, slope);

    // The large picture over the small one hides that both repeat.
    let varied = mix(base.rgb * mix(1.0, dot(again.rgb, LUMA) * light.grain.w, light.grain.y), again.rgb, over);
    let below = min(dot(varied, LUMA) * light.grain.w, 2.0);
    // Moss is soft: its cushions differ less than what lies below. The photograph shows through where it is thin.
    let tuft = 0.45 + 2.3 * pattern.a * pattern.a;
    let shade = dot(in.tint.rgb, vec3(0.3, 0.5, 0.2));
    let green = mix(vec3(0.064, 0.064, 0.019), vec3(0.122, 0.132, 0.030), pattern.b)
        * (tuft * (0.50 + 0.50 * below) * (0.35 + 1.2 * shade));
    var color = mix(varied * in.tint.rgb, green, moss * 0.92);

    let toward = dot(normal, light.to_sun.xyz);
    let facing = saturate(toward);
    let sun = sunlight(in, facing);
    let ambient = shade_on(normal, toward) * ((0.55 + 0.60 * height) * (0.95 + 0.22 * in.tint.a));

    // Wet things shine: the sun as a highlight, the sky at a flat angle.
    let square = dot(in.way.xyz, in.way.xyz);
    // A vine that has been let go swings back, often through the camera. The one in his hands is farther away.
    @if(GLOW) {
        if square < 0.8 + 2.0 * fract(dot(vec2(171.0, 231.0), in.position.xy) * (1.0 / 71.0)) {
            discard;
        }
    }
    let nearby = inverseSqrt(square);
    let to_eye = in.way.xyz * nearby;
    let faced = dot(normal, to_eye);
    @if(POOL)
    // Water stands where the mud lies low.
    let gloss = light.coat.y * (1.0 - 0.85 * smoothstep(0.30, 0.55, base.a));
    @else
    let gloss = light.coat.y * (1.0 - moss) * (1.1 - 0.5 * height);
    // How close the mirrored sun is to the eye
    let close = saturate(2.0 * faced * toward - dot(to_eye, light.to_sun.xyz));
    let close_4 = close * close * close * close;
    let close_16 = close_4 * close_4 * close_4 * close_4;
    var spark = 1.1 * close_16 * gloss;
    let edge = 1.0 - saturate(faced);
    let fresnel = (0.04 + 0.96 * edge * edge * edge * edge) * (normal.y * 0.5 + 0.5);
    @if(POOL)
    var mirrored = vec3(0.0);
    @else
    var mirrored = light.haze.rgb * (fresnel * gloss);
    @if(!GLOW && !POOL) {
        let wet = min(in.way.w, 1.0);
        if wet > 0.0 {
            // Water darkens what is dark already more than what is bright, and all colours get stronger. In the shade, where little shines on it,
            // it takes away less, or one would see a black hole and nothing wet.
            color *= 1.0 - wet * light.soak.x * saturate(1.3 - 1.5 * dot(varied, LUMA)) * max(0.55 + 0.45 * facing * sun, under);
            color = max(mix(vec3(dot(color, LUMA)), color, 1.0 + 0.12 * wet), vec3(0.0));
            // It lies on the surface like a second, clear coat. What the surface mirrors itself stays, and the water adds its own, so nothing gets
            // duller when it gets wet. Only what lies on top shines: the cracks see little of the forest, unless there is water in them.
            let on_top = mix(1.9 * height * height * height, 1.0, under);
            let film = max(wet * light.soak.y * (1.0 - 0.6 * moss), under) * on_top;
            // The sun is small in water, and therefore bright: single leaves glint, and not half the ground. Where a leaf is smaller than a pixel it
            // would flicker, so from 10 m on only standing water shows the sun.
            let close_64 = close_16 * close_16 * close_16 * close_16;
            spark += 4.2 * close_64 * close_64 * film * max(saturate(1.5 * nearby - 0.15), under);
            // Many leaves lie in one pixel there, and few of them mirror the same part of the forest.
            let alike = max(clamp(1.5 * nearby, 0.25, 0.6), under);
            let share = (0.03 + 0.97 * edge * edge * edge * edge * alike) * (normal.y * 0.5 + 0.5) * film;
            let whole = 2.0 * dot(in.normal.xyz, to_eye) * in.normal.xyz - to_eye;
            mirrored += mirrored_forest(in, whole, 2.0 * faced * normal - to_eye, under, 0.10) * share;
            color *= 1.0 - share;
        }
    }
    @if(POOL) {
        // The trunks stand in it upside down. It is thick and does not shake them.
        let whole = 2.0 * dot(in.normal.xyz, to_eye) * in.normal.xyz - to_eye;
        mirrored = mirrored_forest(in, whole, 2.0 * faced * normal - to_eye, 0.6, 0.10) * (fresnel * gloss);
    }
    var lit = color * (light.sun.rgb * (facing * sun) + ambient) + light.sun.rgb * (spark * sun) + mirrored;
    let air = air_before(in, far);
    @if(GLOW) {
        let pulse = 0.8 + 0.2 * sin(globals.time * 2.2 - in.world.y * 1.4);
        // Leaves and fibres glow green, and a petal in its own colour: with green light on it, red looks like dry wood.
        let petal = saturate(6.0 * (in.tint.r - in.tint.g) - 1.2);
        let own = in.tint.rgb * (dot(light.glow.rgb, vec3(1.0)) / max(dot(in.tint.rgb, vec3(1.0)), 0.1));
        // It reaches through the haze.
        lit += mix(light.glow.rgb, own, petal) * ((0.35 + 0.65 * base.a) * pulse * (0.6 + 0.8 * edge)) * (2.5 - 1.5 * air.a);
    }
    return finish(lit, in.position, air);
}
