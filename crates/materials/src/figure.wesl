// Heroes and people in the light of the forest: skin, hair, cloth, leather and metal. See figure.rs.
//
// The light is that of `surface.wesl`: one sun that comes through the gaps between the leaves, with one shadow map, light from above and from
// below in the shade, and the haze before all of it. What lies in a corner is already darker in the pictures, so here corners only mirror less.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::position_world_to_clip,
};
@if(SKINNED)
import bevy_pbr::render::skinning;
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import ts_materials::light::{GAPS, Light, air_light, closed, footprint, glade, mist, shown, under_roof};

struct Numbers {
    light: Light,
    // rgb by which the picture is multiplied, w: how strong the relief is
    tint: vec4<f32>,
    // rgb light of its own, w: how bright the soft edge of cloth is
    glow: vec4<f32>,
    // rgb how far the light goes around into the dark, w: how much it mirrors, 1 is as its picture says
    soft: vec4<f32>,
    // Factors for the roughness and the metal of the picture, how much the bright air behind somebody shines around his edges, and the metres
    // by which shadow lookups move off him
    finish: vec4<f32>,
    // How much of the light in the shade he gets where the roof of leaves is closed, and how much more where it is open. Then the share of the
    // sun that the ground throws back at him
    shade: vec4<f32>,
    // Where hair is in the picture: from this corner to that one
    hair: vec4<f32>,
    // The shine of hair: how strong the white one and the coloured one are, how narrow they are, and how far apart
    strands: vec4<f32>,
    // xyz where the lamp is
    lamp: vec4<f32>,
    // rgb its light one metre away
    lamp_light: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> numbers: Numbers;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var color_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var color_sampler: sampler;
// r light through the roof of leaves, g patches
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var pattern_sampler: sampler;
// r openness, g roughness, b metal
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var gloss_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var relief_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var glow_texture: texture_2d<f32>;

const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

struct Varying {
    @builtin(position) position: vec4<f32>,
    // zw: the place in the pattern of the light through the leaves
    @location(0) uv: vec4<f32>,
    // w: distance along the view direction
    @location(1) world: vec4<f32>,
    // w: how open the roof of leaves is
    @location(2) normal: vec4<f32>,
    @location(3) tangent: vec4<f32>,
    // rgb light of the haze, a: how much mist is in front of him
    @location(4) mist: vec4<f32>,
    // From here to the eye
    @location(5) way: vec3<f32>,
}

@vertex
fn vertex(packed: Vertex) -> Varying {
    let vertex = decompress_vertex(packed, packed.instance_index);
    @if(SKINNED)
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, packed.instance_index);
    @else
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0)).xyz;
    // Bodies are turned and made larger, but never stretched.
    let turn = mat3x3(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
    let foot = footprint(numbers.light, world);

    var out: Varying;
    out.position = position_world_to_clip(world);
    out.uv = vec4(vertex.uv, foot / GAPS);
    out.world = vec4(world, out.position.w);
    out.normal = vec4(turn * vertex.normal, glade(foot));
    @if(VERTEX_TANGENTS)
    out.tangent = vec4(turn * vertex.tangent.xyz, vertex.tangent.w);
    @else
    out.tangent = vec4(0.0);
    out.mist = mist(numbers.light, view.world_position, world, globals.time);
    out.way = view.world_position - world;
    return out;
}

// What the light falls on.
struct Skin {
    color: vec3<f32>,
    // The normal with its relief, and without
    normal: vec3<f32>,
    plain: vec3<f32>,
    to_eye: vec3<f32>,
    // How much it mirrors head-on, and at a flat angle how much more
    mirrors: vec3<f32>,
    rough: f32,
    openness: f32,
    is_hair: f32,
}

// How much light comes back from a sun or a lamp in this direction, for a light of 1.
fn answer(skin: Skin, to_light: vec3<f32>) -> vec3<f32> {
    let soft = numbers.soft.rgb;
    // Light spreads below the skin, the red the furthest: it sees the least of the pores, and goes the furthest around into the dark.
    let sharp = dot(skin.normal, to_light);
    let facing = mix(vec3(sharp), vec3(dot(skin.plain, to_light)), min(soft * 2.0, vec3(1.0)));
    let around = saturate((facing + soft) / (1.0 + soft));
    let spread = around * mix(vec3(1.0), around, min(soft * 2.0, vec3(1.0)));
    let half_way = normalize(to_light + skin.to_eye);
    if skin.is_hair > 0.5 {
        return skin.color * spread + strands(skin, half_way) * saturate(sharp * 2.0 + 0.5);
    }
    // The highlight: GGX, in the short form of Brian Karis for phones.
    let square = skin.rough * skin.rough;
    let close = saturate(dot(skin.normal, half_way));
    let flat = close * close * (square * square - 1.0) + 1.0;
    let shine = square * square / (flat * flat) * (0.25 * skin.rough + 0.25);
    let glance = 1.0 - saturate(dot(skin.to_eye, half_way));
    let mirrors = skin.mirrors + (1.0 - skin.mirrors) * (glance * glance * glance * glance * glance);
    return skin.color * spread + mirrors * (min(shine, 12.0) * saturate(sharp) * numbers.soft.a * skin.openness);
}

// Hair shines in bands across its strands, a white one and one in its own colour. After Kajiya and Kay. Strands hang down over the head.
fn strands(skin: Skin, half_way: vec3<f32>) -> vec3<f32> {
    let down = normalize(vec3(0.03, -1.0, 0.05) + skin.normal * skin.normal.y);
    let first = dot(normalize(down + skin.normal * numbers.strands.w), half_way);
    let second = dot(normalize(down - skin.normal * numbers.strands.w), half_way);
    let bands = pow(max(vec2(1.0) - vec2(first * first, second * second), vec2(0.0)), numbers.strands.z * vec2(1.0, 0.35));
    let own = skin.color / max(dot(skin.color, LUMA), 0.02);
    return (bands.x * numbers.strands.x + own * (bands.y * numbers.strands.y)) * skin.openness;
}

// What the gaps between the leaves and the things nearby let through of the sun.
fn sunlight(in: Varying, normal: vec3<f32>) -> f32 {
    let gaps = textureSample(pattern_texture, pattern_sampler, in.uv.zw).r;
    let roof = under_roof(gaps, in.normal.a);
    let cascade = &lights.directional_lights[0].cascades[0];
    let near = saturate(((*cascade).far_bound - in.world.w) * 0.12);
    if near == 0.0 || roof < 0.01 {
        return roof * 0.85;
    }
    // The projection of a sun has no perspective, so w stays 1.
    let to_world = (*cascade).clip_from_world;
    let off = in.world.xyz + (normal + numbers.light.to_sun.xyz) * numbers.finish.w;
    let clip = (to_world * vec4(off, 1.0)).xyz;
    let at = clip.xy * vec2(0.5, -0.5) + 0.5;
    let texel = 0.6 * (*cascade).texel_size * length(vec3(to_world[0].x, to_world[1].x, to_world[2].x));
    let lit = 0.25 * (sample_shadow_map_hardware(at + vec2(-0.4, -1.0) * texel, clip.z, 0)
        + sample_shadow_map_hardware(at + vec2(1.0, -0.4) * texel, clip.z, 0)
        + sample_shadow_map_hardware(at + vec2(0.4, 1.0) * texel, clip.z, 0)
        + sample_shadow_map_hardware(at + vec2(-1.0, 0.4) * texel, clip.z, 0));
    return roof * (0.85 + near * (lit - 0.85));
}

// What something smooth mirrors: haze and lit leaves between dark trunks, the gaps in the roof above, and the ground. The rougher, the more it
// blurs. Metal shows nothing else, so the light in the shade counts here as much as on skin and cloth (`share`): or Toro's hammer would be a
// black block as soon as he stands between the camera and the sun.
fn surroundings(in: Varying, direction: vec3<f32>, rough: f32, share: f32) -> vec3<f32> {
    let light = &numbers.light;
    let open = in.normal.a;
    let sky = (*light).sky.rgb * share;
    let at = direction.xz / (abs(direction.y) + 0.45) * 0.35 + in.world.xz * 0.02;
    let pattern = textureSampleLevel(pattern_texture, pattern_sampler, at, 2.5 + 3.5 * rough).rg;
    let between = mix(smoothstep(0.35, 0.65, pattern.g), 0.6, rough);
    // Under a closed roof the air hardly shines, but leaves and trunks still have half of their light from above.
    let air = air_light(numbers.light, direction) * ((0.25 + 0.75 * between) * mix((*light).sky.a, 1.0, open));
    let level = air + sky * ((0.12 + 0.55 * between) * mix(0.55, 1.0, open));
    let above = sky * 0.55 + (*light).zenith.rgb * ((0.25 + 0.75 * open) * saturate(1.8 * pattern.r + 0.15));
    let below = ((*light).bounce.rgb * share + (*light).sun.rgb * (0.10 * open)) * 0.8;
    let wide = 0.25 + 0.6 * rough;
    let up = mix(level, above, smoothstep(0.30 - wide, 0.30 + wide, direction.y));
    return mix(below, up, smoothstep(-wide, wide * 0.6, direction.y + 0.05));
}

// How thick the haze is, per metre: see `surface.wesl`.
fn haze() -> f32 {
    @if(DISTANCE_FOG)
    return fog.be.x;
    @else
    return numbers.light.cool.a;
}

@fragment
fn fragment(in: Varying, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let light = &numbers.light;
    let open = in.normal.a;
    let color = textureSample(color_texture, color_sampler, in.uv.xy).rgb * numbers.tint.rgb;
    let gloss = textureSample(gloss_texture, color_sampler, in.uv.xy).rgb;
    let relief = textureSample(relief_texture, color_sampler, in.uv.xy).rgb * 2.0 - 1.0;
    let glow = textureSample(glow_texture, color_sampler, in.uv.xy).rgb * numbers.glow.rgb;

    let square = dot(in.way, in.way);
    let to_eye = in.way * inverseSqrt(square);
    // The inside of a sleeve looks the other way.
    let side = select(-1.0, 1.0, is_front);
    let plain = normalize(in.normal.xyz) * side;
    let along = cross(in.normal.xyz, in.tangent.xyz) * in.tangent.w;
    let tilted = in.tangent.xyz * (relief.x * numbers.tint.a) + along * (relief.y * numbers.tint.a) + in.normal.xyz * relief.z;
    let normal = normalize(select(tilted * side, plain, numbers.tint.a == 0.0));

    let metal = gloss.b * numbers.finish.y;
    let in_hair = step(numbers.hair.xy, in.uv.xy) * step(in.uv.xy, numbers.hair.zw);
    var skin: Skin;
    skin.normal = normal;
    skin.plain = plain;
    skin.to_eye = to_eye;
    skin.rough = clamp(gloss.g * numbers.finish.x, 0.12, 1.0);
    skin.openness = gloss.r;
    skin.mirrors = mix(vec3(0.04), color, metal);
    skin.color = color * (1.0 - metal);
    skin.is_hair = in_hair.x * in_hair.y;

    // The sun
    let sun = (*light).sun.rgb * sunlight(in, plain);
    var lit = answer(skin, (*light).to_sun.xyz) * sun;

    // The shade: light from above and below, more of it from where the sun is, and where the sun shines on the ground, that shines back.
    let toward = dot(normal, (*light).to_sun.xyz);
    let sides = 1.0 + (*light).glow.a * toward * vec3(1.15, 1.0, 0.80);
    let share = numbers.shade.x + numbers.shade.y * open;
    let ambient = mix((*light).bounce.rgb, (*light).sky.rgb, normal.y * 0.5 + 0.5) * sides * share
        + (*light).sun.rgb * (numbers.shade.z * open * (0.5 - 0.5 * normal.y));
    lit += skin.color * ambient;

    // The bright air behind him shines around his edges, and most of all on the soft hairs of cloth. What grazes an edge comes from behind and from
    // the side to which the edge looks. The light comes down through the air, so below the sun it is bright as well: whoever stands before it
    // has a warm outline.
    let faced = saturate(dot(normal, to_eye));
    let edge = 1.0 - faced;
    let against = saturate(-dot(to_eye, normalize((*light).to_sun.xyz * vec3(1.0, 0.4, 1.0))));
    let behind = (air_light(numbers.light, normalize(normal - to_eye)) + (*light).glare.rgb * (against * against))
        * mix((*light).sky.a, 1.0, open) + (*light).sky.rgb * 0.5;
    // The sides of brows and lashes are thinner than a pixel, so the normal turns in one step. They lie in the middle of the face, where no bright air
    // is behind them: there this light would be a row of white dots.
    let turns = fwidth(dot(plain, to_eye));
    let wide = select(1.0, saturate(1.6 - 2.0 * turns), skin.is_hair > 0.5);
    let rim = edge * edge * (0.35 + 0.65 * edge) * saturate(0.65 + 0.5 * normal.y) * skin.openness * wide;
    lit += (0.8 * color + 0.08) * behind * (rim * numbers.finish.z);
    let fuzz = edge * edge * numbers.glow.a * skin.openness;
    lit += mix(color, vec3(dot(color, LUMA)), 0.3) * (ambient + sun * saturate(toward + 0.3)) * fuzz;

    // What it mirrors, after the short form of Dimitar Lazarov.
    if skin.is_hair > 0.5 {
        // The light from above lies on hair like a ring.
        lit += strands(skin, normalize(vec3(0.0, 1.0, 0.0) + to_eye)) * (*light).sky.rgb * (0.5 * share);
    } else {
        let terms = skin.rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
        let part = min(terms.x * terms.x, exp2(-9.28 * faced)) * terms.x + terms.y;
        let scale = vec2(-1.04, 1.04) * part + terms.zw;
        let mirrored = surroundings(in, reflect(-to_eye, normal), skin.rough, share);
        lit += mirrored * (skin.mirrors * scale.x + scale.y) * (numbers.soft.a * skin.openness);
    }

    if numbers.lamp_light.g > 0.0 {
        let to_lamp = numbers.lamp.xyz - in.world.xyz;
        let far = dot(to_lamp, to_lamp);
        lit += answer(skin, to_lamp * inverseSqrt(far)) * numbers.lamp_light.rgb / far;
    }
    lit += glow;

    let air = closed(numbers.light, in.mist, open, square * (haze() * haze()));
    let seen = lit * air.a + air.rgb;
    @if(TONEMAP_IN_SHADER)
    return vec4(shown(seen, in.position.xy), 1.0);
    @else
    return vec4(seen, 1.0);
}
