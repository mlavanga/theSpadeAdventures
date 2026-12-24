// The sky between the leaves, shafts of light, pollen and falling leaves, all in one mesh: see air.rs.

import bevy_core_pipeline::tonemapping::{ACESFitted, screen_space_dither};
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};
import ts_materials::light::{Light, air_light, footprint, glade, haze};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var pattern_sampler: sampler;

// The kinds: 0 is the sky, 3 a falling leaf.
const SHAFT: f32 = 1.0;
const POLLEN: f32 = 2.0;

// Edges of the boxes around the camera in metres.
const SHAFTS: f32 = 62.0;
const MOTES: f32 = 13.0;
const LEAVES: vec3<f32> = vec3(26.0, 15.0, 26.0);
// Change of the share in which a piece appears.
const FADING: f32 = 0.1;

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The sky: a direction. Others: xy place on the card from -1 to 1, z a random number
    @location(0) place: vec3<f32>,
    // rgb light, a: strength
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat, either) kind: f32,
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
    if kind < 0.5 {
        out.position = position_world_to_clip(eye + vertex.position * 100.0);
        // Behind everything.
        out.position.z = 0.0;
        out.place = vertex.position;
        return out;
    }
    // Outside of the picture.
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    // Weak machines have less in the air. When the share changes, single pieces fade in and out.
    let present = saturate((light.zenith.a * (1.0 + FADING) - rank) / FADING);
    if present <= 0.0 {
        return out;
    }
    if kind == SHAFT {
        // It comes down along the light, so it hits the ground where the pattern of the light is.
        let foot = footprint(light, eye);
        let at = wrap(vertex.position, vec3(SHAFTS), vec3(foot.x, 0.0, foot.y));
        let axis = light.to_sun.xyz / light.to_sun.y;
        let lowest = -2.0;
        let highest = 30.0;
        let height = mix(lowest, highest, corner.y * 0.5 + 0.5);
        let on_axis = vec3(at.x, 0.0, at.z) + axis * height;
        let to_eye = eye - on_axis;
        let side = normalize(cross(light.to_sun.xyz, to_eye));
        let wide = mix(0.35, 1.7, chance * chance);
        let world = on_axis + side * (corner.x * wide);
        out.position = position_world_to_clip(world);
        // How far the light passes by the eye.
        let aside = length(cross(to_eye, light.to_sun.xyz));
        let near = smoothstep(1.0, 5.0, aside);
        let far = 1.0 - smoothstep(0.30, 0.48, length(at.xz - foot) / SHAFTS);
        let open = glade(vec2(at.x, at.z));
        // Dust throws most of the light forwards.
        let toward = saturate(dot(normalize(-to_eye), light.to_sun.xyz) * 0.5 + 0.5);
        let strength = present * near * far * open * open * (0.25 + 1.5 * toward * toward * toward) / (0.6 + 0.4 * wide);
        out.color = vec4(vec3(1.0, 0.82, 0.50) * (0.20 * strength), height);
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
        let sun = glade(footprint(light, world));
        let toward = saturate(dot((world - eye) / away, light.to_sun.xyz) * 0.5 + 0.5);
        let strength = present * sun * smoothstep(0.5, 1.6, away) * (1.0 - smoothstep(0.36 * MOTES, 0.5 * MOTES, away));
        let twinkle = 0.55 + 0.45 * sin(time * (1.0 + chance) + chance * 90.0);
        out.color = vec4(light.sun.rgb * (0.05 + 0.20 * toward * toward) * strength * twinkle, 1.0);
        return out;
    }
    let fall = time * (0.45 + 0.4 * chance);
    let turn = time * (1.1 + 1.6 * chance) + chance * 50.0;
    let swing = vec3(sin(turn * 0.7) * 0.5, -fall, cos(turn * 0.55) * 0.5);
    let world = wrap(vertex.position + swing / LEAVES, LEAVES, eye);
    // Two axes of the card that tumble.
    let along = normalize(vec3(cos(turn), 0.6 * sin(turn * 1.3), sin(turn)));
    let across = normalize(cross(along, vec3(0.3 * sin(turn * 0.9), 1.0, 0.4)));
    let offset = (along * corner.x + across * (corner.y * 0.42)) * (0.035 + 0.035 * fract(chance * 7.0));
    let away = length(world - eye);
    let at = world + offset;
    out.position = position_world_to_clip(at);
    let air = haze(light, eye, at, time);
    let sun = glade(footprint(light, world));
    let tone = mix(vec3(0.30, 0.13, 0.03), vec3(0.34, 0.30, 0.05), fract(chance * 13.0));
    let shine = abs(dot(cross(along, across), light.to_sun.xyz));
    let lit = tone * (light.sky.rgb + light.sun.rgb * (sun * (0.25 + 0.75 * shine)));
    let edge = present * (1.0 - smoothstep(0.38 * LEAVES.x, 0.49 * LEAVES.x, away));
    out.color = vec4(lit * (1.0 - air.a) + air.rgb, edge * smoothstep(0.7, 1.4, away));
    return out;
}

fn shown(color: vec3<f32>) -> vec3<f32> {
    @if(TONEMAP_IN_SHADER)
    return ACESFitted(color);
    @else
    return color;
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
        let air = air_light(light, direction);
        let leaves = air * vec3(0.70, 0.86, 0.68);
        let sky = mix(air, mix(leaves, light.zenith.rgb * 0.5 + air, gaps), above);
        return vec4(shown(sky) + screen_space_dither(in.position.xy), 1.0);
    }
    if in.kind == SHAFT {
        let across = 1.0 - in.place.x * in.place.x;
        let ends = smoothstep(-1.0, 7.0, in.color.a) * (1.0 - smoothstep(16.0, 30.0, in.color.a));
        let dusty = 0.45 + 0.9 * pattern.g;
        return vec4(in.color.rgb * (across * across * ends * dusty), 0.0);
    }
    if in.kind == POLLEN {
        let round = saturate(1.0 - dot(in.place.xy, in.place.xy));
        return vec4(in.color.rgb * (round * round), 0.0);
    }
    let edge = 1.0 - in.place.x * in.place.x;
    let is_leaf = step(abs(in.place.y), edge) * in.color.a;
    return vec4(shown(in.color.rgb) * is_leaf, is_leaf);
}
