// The sky between the leaves, shafts of light, pollen, falling leaves and fireflies, all in one mesh: see air.rs.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};
import ts_materials::leaves::gust;
import ts_materials::light::{Light, air_light, footprint, glade, haze, shown};

// Shafts of light: see beams.rs.
struct Beams {
    // Metres per side of the world, the lowest height on the map, and how many metres it holds above that. 0: there is no map
    size: f32,
    lowest: f32,
    heights: f32,
    strength: f32,
    // Metres above the ground between which a shaft fades: at its lower end and at its upper one
    low: vec2<f32>,
    high: vec2<f32>,
}

// Where somebody stands, little light reaches the ground: see feet.rs. xyz the point below him, w how wide it is, in metres
struct Feet {
    places: array<vec4<f32>, 8>,
    // xy how much the ground rises per metre along x and z, z how dark it is
    ground: array<vec4<f32>, 8>,
}

// One buffer for all of it: see air.rs.
struct Numbers {
    light: Light,
    beams: Beams,
    feet: Feet,
    // The hollow of the fireflies. xyz its middle on the ground, w how far from it they fly. 0: there is none
    hollow: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> numbers: Numbers;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var pattern_sampler: sampler;
// r height of the ground where the shaft through this point of height 0 meets it, g how far above that a trunk is in its way
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var beams_texture: texture_2d<f32>;

// The kinds: 0 is the sky, 4 a falling leaf.
const SHAFT: f32 = 1.0;
const POLLEN: f32 = 2.0;
const FOOT: f32 = 3.0;
const FIREFLY: f32 = 5.0;

// Edges of the boxes around the camera in metres.
const SHAFTS: f32 = 62.0;
const MOTES: f32 = 13.0;
const LEAVES: vec3<f32> = vec3(26.0, 15.0, 26.0);
// Metres per second by which the wind carries falling leaves along.
const CARRIED: f32 = 0.6;
// Metres above the ground between which fireflies fly, and metres to the eye between which they fade
const FLIES: vec2<f32> = vec2(0.5, 3.0);
const SEEN: vec2<f32> = vec2(32.0, 44.0);
// Change of the share in which a piece appears.
const FADING: f32 = 0.1;

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The sky: a direction. Others: xy place on the card from -1 to 1, z a random number
    @location(0) place: vec3<f32>,
    // rgb light, a: strength
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat, either) kind: f32,
    // A shaft: how far it is from both ends, from 0 where nothing of it is left to 1. It ends before a trunk would cut it off
    @location(3) ends: vec2<f32>,
}

// Brings something that stands still in the world into the box around `center`.
fn wrap(place: vec3<f32>, size: vec3<f32>, center: vec3<f32>) -> vec3<f32> {
    return center + (fract(place - center / size + 0.5) - 0.5) * size;
}

@vertex
fn vertex(packed: Vertex) -> Varying {
    let vertex = decompress_vertex(packed, packed.instance_index);
    let rank = vertex.normal.x;
    let chance = vertex.normal.y;
    let kind = vertex.normal.z;
    let corner = vertex.uv;
    let eye = view.world_position;
    let time = globals.time;

    var out: Varying;
    out.kind = kind;
    out.place = vec3(corner, chance);
    out.ends = vec2(0.0);
    if kind < 0.5 {
        out.position = position_world_to_clip(eye + vertex.position * 100.0);
        // Behind everything.
        out.position.z = 0.0;
        out.place = vertex.position;
        return out;
    }
    // Outside of the picture.
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    if kind == FOOT {
        let number = u32(rank);
        let place = numbers.feet.places[number];
        let ground = numbers.feet.ground[number];
        if ground.z > 0.0 {
            let offset = corner * place.w;
            let world = place.xyz + vec3(offset.x, dot(offset, ground.xy) + 0.02, offset.y);
            out.position = position_world_to_clip(world);
            // A little nearer than the ground, which is not as flat as this.
            out.position.z *= 1.015;
            out.color = vec4(vec3(0.0), ground.z * haze(numbers.light, eye, world, time).a);
        }
        return out;
    }
    // They are there on weak machines as well: the hollow has its name from them.
    if kind == FIREFLY {
        let hollow = numbers.hollow;
        if distance(eye, hollow.xyz) > hollow.w + SEEN.y || hollow.w == 0.0 {
            return out;
        }
        // Each has a place of its own, around which it drifts slowly.
        let turn = 6.2832 * vertex.position.x;
        let slow = time * (0.20 + 0.13 * vertex.position.y);
        let drift = vec2(
            sin(slow + chance * 40.0) + 0.45 * sin(2.7 * slow + chance * 91.0),
            cos(1.13 * slow + chance * 70.0) + 0.45 * sin(2.3 * slow + chance * 23.0),
        );
        let at = hollow.xz + vec2(cos(turn), sin(turn)) * (sqrt(vertex.position.z) * hollow.w) + 1.3 * drift;
        // The map says how high the ground is where the light that passes this point of height 0 meets it.
        let axis = numbers.light.to_sun.xz / numbers.light.to_sun.y;
        let map = textureSampleLevel(beams_texture, pattern_sampler, (at - axis * hollow.y) / max(numbers.beams.size, 1.0) + 0.5, 0.0).r;
        let ground = numbers.beams.lowest + numbers.beams.heights * map;
        let rise = 0.5 + 0.35 * sin(1.7 * slow + chance * 57.0) + 0.15 * sin(4.1 * slow + chance * 13.0);
        let world = vec3(at.x, ground + mix(FLIES.x, FLIES.y, rise), at.y);
        let away = distance(world, eye);
        // Most of the card is its faint glow. Its core is never smaller than two pixels.
        let size = max(0.16, away * 0.0095);
        out.position = position_world_to_clip(world);
        out.position += view.clip_from_view * vec4(corner * size, 0.0, 0.0);
        // Each one has a rhythm of its own, and is dark for nearly half of the time.
        let pulse = smoothstep(-0.25, 0.80, sin(time * (0.8 + 0.9 * vertex.position.y) + chance * 90.0));
        let strength = pulse * smoothstep(0.5, 1.5, away) * (1.0 - smoothstep(SEEN.x, SEEN.y, away));
        out.color = vec4(vec3(1.0, 0.52, 0.11) * (strength * haze(numbers.light, eye, world, time).a), 1.0);
        return out;
    }
    // Weak machines have less in the air. When the share changes, single pieces fade in and out.
    let present = saturate((numbers.light.zenith.a * (1.0 + FADING) - rank) / FADING);
    if present <= 0.0 {
        return out;
    }
    if kind == SHAFT {
        // It comes down along the light, so it hits the ground where the pattern of the light is.
        let foot = footprint(numbers.light, eye);
        let at = wrap(vertex.position, vec3(SHAFTS), vec3(foot.x, 0.0, foot.y));
        let axis = numbers.light.to_sun.xyz / numbers.light.to_sun.y;
        let map = textureSampleLevel(beams_texture, pattern_sampler, at.xz / max(numbers.beams.size, 1.0) + 0.5, 0.0).rg;
        let ground = numbers.beams.lowest + numbers.beams.heights * map.r;
        let top = select(min(numbers.beams.high.y, numbers.beams.heights * map.g - 1.0), numbers.beams.high.y, numbers.beams.heights == 0.0);
        if top < 3.0 {
            return out;
        }
        let height = top * (corner.y * 0.5 + 0.5);
        out.ends = vec2(
            (height - numbers.beams.low.y) / (numbers.beams.low.x - numbers.beams.low.y),
            (top - height) / (top - min(numbers.beams.high.x, top * 0.35)),
        );
        let on_axis = vec3(at.x, 0.0, at.z) + axis * (ground + height);
        let to_eye = eye - on_axis;
        let side = normalize(cross(numbers.light.to_sun.xyz, to_eye));
        let wide = mix(0.35, 1.7, chance * chance);
        let world = on_axis + side * (corner.x * wide);
        out.position = position_world_to_clip(world);
        // How far the light passes by the eye.
        let aside = length(cross(to_eye, numbers.light.to_sun.xyz));
        let near = smoothstep(1.0, 5.0, aside);
        let far = 1.0 - smoothstep(0.30, 0.48, length(at.xz - foot) / SHAFTS);
        let open = glade(vec2(at.x, at.z));
        // Dust throws most of the light forwards.
        let toward = saturate(dot(normalize(-to_eye), numbers.light.to_sun.xyz) * 0.5 + 0.5);
        let strength = present * near * far * open * open * (0.25 + 1.5 * toward * toward * toward) / (0.6 + 0.4 * wide);
        out.color = vec4(vec3(1.0, 0.84, 0.56) * (numbers.beams.strength * strength), height);
        return out;
    }
    if kind == POLLEN {
        let drift = vec3(sin(time * 0.21 + chance * 40.0), -0.25 * time * (0.4 + chance), cos(time * 0.17 + chance * 70.0));
        let world = wrap(vertex.position + drift / MOTES * vec3(0.7, 0.35, 0.7), vec3(MOTES), eye);
        let depth = max(dot(world - eye, view.world_from_view[2].xyz * -1.0), 0.1);
        // At least a little larger than a pixel.
        let size = max(0.004 + 0.007 * chance, depth * 0.0011);
        let away = length(world - eye);
        out.position = position_world_to_clip(world);
        out.position += view.clip_from_view * vec4(corner * size, 0.0, 0.0);
        let sun = glade(footprint(numbers.light, world));
        let toward = saturate(dot((world - eye) / away, numbers.light.to_sun.xyz) * 0.5 + 0.5);
        let strength = present * sun * smoothstep(0.5, 1.6, away) * (1.0 - smoothstep(0.36 * MOTES, 0.5 * MOTES, away));
        let twinkle = 0.55 + 0.45 * sin(time * (1.0 + chance) + chance * 90.0);
        out.color = vec4(numbers.light.sun.rgb * (0.05 + 0.20 * toward * toward) * strength * twinkle, 1.0);
        return out;
    }
    let fall = time * (0.45 + 0.4 * chance);
    let turn = time * (1.1 + 1.6 * chance) + chance * 50.0;
    let swing = vec3(sin(turn * 0.7) * 0.5, -fall, cos(turn * 0.55) * 0.5);
    // The wind takes it along, in a gust faster than between two of them.
    let gusts = numbers.light.gusts;
    let ahead = vec3(gusts.x, 0.0, gusts.y) * inverseSqrt(dot(gusts.xy, gusts.xy));
    var world = wrap(vertex.position + (swing + ahead * (CARRIED * time)) / LEAVES, LEAVES, eye);
    world += ahead * (CARRIED * gust(gusts, world.x, world.z, time));
    // Two axes of the card that tumble.
    let along = normalize(vec3(cos(turn), 0.6 * sin(turn * 1.3), sin(turn)));
    let across = normalize(cross(along, vec3(0.3 * sin(turn * 0.9), 1.0, 0.4)));
    let offset = (along * corner.x + across * (corner.y * 0.42)) * (0.035 + 0.035 * fract(chance * 7.0));
    let away = length(world - eye);
    let at = world + offset;
    out.position = position_world_to_clip(at);
    let air = haze(numbers.light, eye, at, time);
    let sun = glade(footprint(numbers.light, world));
    let tone = mix(vec3(0.30, 0.13, 0.03), vec3(0.34, 0.30, 0.05), fract(chance * 13.0));
    let shine = abs(dot(cross(along, across), numbers.light.to_sun.xyz));
    let lit = tone * (numbers.light.sky.rgb + numbers.light.sun.rgb * (sun * (0.25 + 0.75 * shine)));
    let edge = present * (1.0 - smoothstep(0.38 * LEAVES.x, 0.49 * LEAVES.x, away));
    out.color = vec4(lit * air.a + air.rgb, edge * smoothstep(0.7, 1.4, away));
    return out;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    // Outside of every branch, because the graphics card compares neighbouring pixels to choose the size of the picture.
    let direction = normalize(in.place);
    let roof = direction.xz / (abs(direction.y) + 0.22);
    let dust = vec2(in.place.x * 0.06 + in.place.z * 7.0, in.color.a * 0.045 - globals.time * 0.006);
    let pattern = textureSample(pattern_texture, pattern_sampler, select(dust, roof * 0.9, in.kind < 0.5));

    if in.kind < 0.5 {
        // Far leaves close the view upwards, with bright gaps between them.
        let above = smoothstep(0.12, 0.75, direction.y);
        let gaps = smoothstep(0.50, 0.80, 0.6 * pattern.g + 0.4 * pattern.b);
        let air = air_light(numbers.light, direction);
        let leaves = air * vec3(0.70, 0.86, 0.68);
        let sky = mix(air, mix(leaves, numbers.light.zenith.rgb * 0.5 + air, gaps), above);
        @if(TONEMAP_IN_SHADER)
        return vec4(shown(sky, in.position.xy), 1.0);
        @else
        return vec4(sky, 1.0);
    }
    if in.kind == SHAFT {
        let across = 1.0 - in.place.x * in.place.x;
        let ends = saturate(in.ends) * saturate(in.ends) * (3.0 - 2.0 * saturate(in.ends));
        let dusty = 0.45 + 0.9 * pattern.g;
        return vec4(in.color.rgb * (across * across * ends.x * ends.y * dusty), 0.0);
    }
    if in.kind == POLLEN {
        let round = saturate(1.0 - dot(in.place.xy, in.place.xy));
        return vec4(in.color.rgb * (round * round), 0.0);
    }
    if in.kind == FIREFLY {
        let round = saturate(1.0 - dot(in.place.xy, in.place.xy));
        let wide = round * round;
        let core = wide * wide * wide * wide;
        return vec4(in.color.rgb * (0.24 * wide * round + 3.6 * core * wide), 0.0);
    }
    if in.kind == FOOT {
        // Wide and faint, and dark right below the feet, where no light gets in.
        let away = dot(in.place.xy, in.place.xy);
        let wide = saturate(1.0 - away);
        let core = saturate(1.0 - 3.2 * away);
        return vec4(vec3(0.0), min(in.color.a * (0.6 * wide * wide + 0.9 * core * core), 1.0));
    }
    let edge = 1.0 - in.place.x * in.place.x;
    let is_leaf = step(abs(in.place.y), edge) * in.color.a;
    @if(TONEMAP_IN_SHADER)
    return vec4(shown(in.color.rgb, in.position.xy) * is_leaf, is_leaf);
    @else
    return vec4(in.color.rgb * is_leaf, is_leaf);
}
