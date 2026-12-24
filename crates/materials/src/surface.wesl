// The lean look of the forest: one sun with one shadow map, light from above and below, relief, moss, wetness, light through
// leaves, haze. Leaves are lit per vertex, everything else per pixel.

import bevy_core_pipeline::tonemapping::{ACESFitted, screen_space_dither};
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{directional_shadow_textures, globals, lights, view},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::position_world_to_clip,
};
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import ts_materials::light::{Light, air_light, closed, footprint, glade, hang, mist, plant, sway};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;
// rgb colour, a: coverage of leaves, or else the height of the relief from 0 to 1
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;
// r light through the roof of leaves, g patches, b fibres of moss, a fine grain
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var pattern_sampler: sampler;
// How steep the relief is to the right and down: 128 is flat, 1 and 255 are STEEPEST heights per width of the picture
@if(!FOLIAGE)
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var slope_texture: texture_2d<f32>;

// Like in photos.rs
const STEEPEST: f32 = 128.0;

// Metres after which the light through the leaves repeats.
const GAPS: f32 = 17.0;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // World position, w: distance along the view direction
    @location(1) world: vec4<f32>,
    // rgb tint and baked shade, a: how open the roof of leaves is
    @location(2) tint: vec4<f32>,
    // rgb light of the haze, a: how much mist is in front of it
    @location(3) mist: vec4<f32>,
    // Solid: the normal, a: how well moss grows here. Leaves: light of the sun, a: how much of it comes through
    @location(4) normal: vec4<f32>,
    @if(FOLIAGE)
    @location(5) ambient: vec3<f32>,
}

@vertex
fn vertex(packed: Vertex) -> Varying {
    let vertex = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0)).xyz;
    // Meshes are only moved, never turned or scaled.
    let normal = vertex.normal;

    var out: Varying;
    out.uv = vertex.uv * light.grain.z;
    @if(FOLIAGE) {
        world += sway(world, light.coat.w * hang(vertex.uv, vertex.color.a), globals.time);
        out.uv = plant(vertex.uv, vertex.color.a);
    }
    out.position = position_world_to_clip(world);
    out.world = vec4(world, out.position.w);
    out.mist = mist(light, view.world_position, world, globals.time);
    out.tint = vec4(vertex.color.rgb, glade(footprint(light, world)));
    @if(FOLIAGE) {
        let to_eye = normalize(view.world_position - world);
        // Seen against the sun a leaf glows, because the light comes through it.
        let against = saturate(0.45 - 0.75 * dot(to_eye, light.to_sun.xyz));
        let lit = saturate(dot(normal, light.to_sun.xyz) * 0.65 + 0.35);
        out.normal = vec4(light.sun.rgb * lit, (0.12 + 1.0 * against * against) / max(lit, 0.25));
        // Some trees are fresher, others darker.
        let kind = sin(world.x * 0.19 + 1.3) * sin(world.z * 0.23) * 0.5 + 0.5;
        let dull = vec3(dot(out.tint.rgb, vec3(0.30, 0.55, 0.15)));
        let fresh = mix(dull, out.tint.rgb, 0.74) * mix(vec3(0.95, 1.15, 1.25), vec3(1.42, 1.32, 0.98), kind);
        out.tint = vec4(fresh, out.tint.a);
        out.ambient = mix(light.bounce.rgb, light.sky.rgb, normal.y * 0.5 + 0.5) * (0.72 + 0.45 * out.tint.a);
    } @else {
        // Moss grows where it is wet: on top, near the ground, in patches.
        let wet = light.coat.x * (0.62 + 0.38 * normal.y + 0.45 * exp(-max(world.y, 0.0) * 0.18));
        let patches = sin(world.x * 0.8 + 2.0 * sin(world.y * 0.55 + world.z * 0.3)) * sin(world.z * 0.7 + 1.3 * sin(world.x * 0.45));
        out.normal = vec4(normal, wet + 0.30 * patches);
    }
    return out;
}

// What the roof of leaves lets through: 1 in the sun. Where it is closed, only spots come through.
fn through_roof(world: vec3<f32>, open: f32) -> f32 {
    let gaps = textureSample(pattern_texture, pattern_sampler, footprint(light, world) / GAPS).r;
    return saturate(gaps * (0.30 + 1.5 * open) + 2.2 * (open - 0.62));
}

// `roof` without the shade of the things nearby. `offset` moves the lookup off the surface.
fn sunlight(roof: f32, world: vec3<f32>, depth: f32, offset: vec3<f32>) -> f32 {
    let cascade = &lights.directional_lights[0].cascades[0];
    let near = saturate(((*cascade).far_bound - depth) * 0.12);
    // Half of all pixels get no sun anyway, and the lookups are what costs most.
    if near == 0.0 || roof < 0.01 {
        return roof * 0.85;
    }
    // The projection of a sun has no perspective, so w stays 1.
    let clip = ((*cascade).clip_from_world * vec4(world + offset, 1.0)).xyz;
    let at = clip.xy * vec2(0.5, -0.5) + 0.5;
    @if(FOLIAGE)
    let real = sample_shadow_map_hardware(at, clip.z, 0);
    @else
    let real = soft_shadow(at, clip.z);
    return roof * mix(0.85, real, near);
}

// Four lookups that each blend four texels.
@if(!FOLIAGE)
fn soft_shadow(at: vec2<f32>, depth: f32) -> f32 {
    let texel = 1.2 / f32(textureDimensions(directional_shadow_textures).x);
    return 0.25 * (sample_shadow_map_hardware(at + vec2(-0.4, -1.0) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(1.0, -0.4) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(0.4, 1.0) * texel, depth, 0)
        + sample_shadow_map_hardware(at + vec2(-1.0, 0.4) * texel, depth, 0));
}

// Turns the normal by the slope of a relief: how many metres it rises over the width of the picture, to the right and down.
@if(!FOLIAGE)
fn tilt(normal: vec3<f32>, world: vec3<f32>, uv: vec2<f32>, slope: vec2<f32>) -> vec3<f32> {
    let across = dpdx(world);
    let down = dpdy(world);
    let first = cross(down, normal);
    let second = cross(normal, across);
    let area = dot(across, first);
    // How the texture coordinates change per metre along the surface
    let to_right = dpdx(uv.x) * first + dpdy(uv.x) * second;
    let to_foot = dpdx(uv.y) * first + dpdy(uv.y) * second;
    return normalize(normal - (slope.x * to_right + slope.y * to_foot) * (sign(area) / max(abs(area), 1.0e-9)));
}

@if(!FOLIAGE)
fn slope_at(uv: vec2<f32>) -> vec2<f32> {
    return (textureSample(slope_texture, base_sampler, uv).rg * 255.0 - 128.0) * (STEEPEST / 127.0);
}

// What the air adds (rgb) and hides (a). How thick the haze is changes with the reach, so the camera knows it: if this were in the
// material, the engine would have to prepare every mesh of the forest again. The engine shows it only to the fragment shader.
fn air_before(in: Varying) -> vec4<f32> {
    @if(DISTANCE_FOG)
    let haze = fog.be.x;
    @else
    let haze = light.sky.a;
    return closed(in.mist, distance(in.world.xyz, view.world_position) * haze);
}

fn finish(color: vec3<f32>, position: vec4<f32>, air: vec4<f32>) -> vec4<f32> {
    let seen = color * (1.0 - air.a) + air.rgb;
    // Without HDR there is no pass for the tone curve, so every material applies it, like the engine's own.
    @if(TONEMAP_IN_SHADER)
    return vec4(ACESFitted(seen) + screen_space_dither(position.xy), 1.0);
    @else
    return vec4(seen, 1.0);
}

@if(FOLIAGE)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, in.uv);
    if base.a < light.sun.a {
        discard;
    }
    let roof = through_roof(in.world.xyz, in.tint.a);
    let sun = sunlight(roof, in.world.xyz, in.world.w, light.to_sun.xyz * (3.0 * light.to_sun.w));
    let color = base.rgb * in.tint.rgb;
    // What comes through is yellower than what is thrown back.
    let through = color * vec3(1.02, 1.38, 0.36) * in.normal.a;
    return finish(color * in.ambient + (color + through) * in.normal.rgb * sun, in.position, air_before(in));
}

@if(!FOLIAGE)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, in.uv);
    let again_uv = in.uv * light.grain.x + 0.37;
    let again = textureSample(base_texture, base_sampler, again_uv);
    let pattern = textureSample(pattern_texture, pattern_sampler, in.uv * (3.1 / light.grain.z));
    let smooth_normal = normalize(in.normal.xyz);
    let world = in.world.xyz;

    // Moss begins in the cracks.
    let tuft = 0.75 * pattern.b + 0.25 * again.a;
    let moss = smoothstep(0.0, 0.42, in.normal.a + 0.55 * pattern.g - 0.45 * base.a + 0.35 * tuft - 0.55);
    // Moss lies soft over the relief.
    let slope = slope_at(in.uv) + 0.8 * min(light.grain.x, 1.0) * slope_at(again_uv);
    let normal = tilt(smooth_normal, world, in.uv, slope * light.coat.z * (1.0 - 0.6 * moss));

    // The large picture over the small one hides that both repeat.
    let luma = vec3(0.2126, 0.7152, 0.0722);
    let varied = base.rgb * mix(1.0, dot(again.rgb, luma) * light.grain.w, light.grain.y);
    let below = clamp(dot(varied, luma) * light.grain.w, 0.0, 2.0);
    let green = mix(vec3(0.040, 0.070, 0.014), vec3(0.190, 0.240, 0.045), tuft * tuft * 1.5) * (0.45 + 0.55 * below);
    let shade = dot(in.tint.rgb, vec3(0.3, 0.5, 0.2));
    let color = mix(varied * in.tint.rgb, green * (0.35 + 1.2 * shade), moss);

    let facing = saturate(dot(normal, light.to_sun.xyz));
    let offset = (smooth_normal + light.to_sun.xyz) * light.to_sun.w;
    let sun = sunlight(through_roof(world, in.tint.a) * step(0.001, facing), world, in.world.w, offset);
    let direct = light.sun.rgb * (facing * sun);
    let above = normal.y * 0.5 + 0.5;
    let ambient = mix(light.bounce.rgb, light.sky.rgb, above) * ((0.50 + 0.65 * base.a) * (0.72 + 0.45 * in.tint.a));

    // Wet things shine: the sun as a highlight, the sky at a flat angle.
    let to_eye = normalize(view.world_position - world);
    @if(POOL)
    // Water stands where the mud lies low.
    let gloss = light.coat.y * (1.0 - 0.85 * smoothstep(0.30, 0.55, base.a));
    @else
    let gloss = light.coat.y * (1.0 - 0.8 * moss) * (1.1 - 0.5 * base.a);
    let half_way = normalize(to_eye + light.to_sun.xyz);
    let spark = pow(saturate(dot(normal, half_way)), 60.0) * 1.1;
    let edge = 1.0 - saturate(dot(normal, to_eye));
    let fresnel = (0.04 + 0.96 * edge * edge * edge * edge) * above;
    @if(!POOL)
    let mirrored = light.haze.rgb * fresnel;
    @if(POOL)
    var mirrored = vec3(0.0);
    @if(POOL) {
        let mirror = reflect(-to_eye, normal);
        // The trunks stand in it upside down, and the plants at the shore darken it.
        let around = atan2(mirror.z, mirror.x);
        let trunks = sin(around * 17.0 + world.x * 0.35) + sin(around * 29.0 + world.z * 0.31);
        let gaps = smoothstep(-0.3, 1.7, trunks) * smoothstep(0.02, 0.30, mirror.y);
        mirrored = air_light(light, mirror) * (fresnel * mix(0.10, 0.65, gaps));
    }
    var lit = color * (direct + ambient) + (light.sun.rgb * (spark * sun) + mirrored) * gloss;
    let air = air_before(in);
    @if(GLOW) {
        let pulse = 0.8 + 0.2 * sin(globals.time * 2.2 - in.world.y * 1.4);
        // It reaches through the haze.
        lit += light.glow.rgb * ((0.35 + 0.65 * base.a) * pulse * (0.6 + 0.8 * edge)) * (1.0 + 1.5 * air.a);
    }
    return finish(lit, in.position, air);
}
