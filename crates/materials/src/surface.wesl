// The lean look of the forest: one sun with one shadow map, light from above and below, relief, moss, wetness, light through
// leaves, haze. Leaves are lit per vertex, everything else per pixel. The forest covers the picture several times over, so every
// instruction of a fragment shader counts: what changes evenly over a triangle comes from the vertices.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::position_world_to_clip,
};
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import ts_materials::light::{Light, air_light, closed, footprint, glade, hang, is_twig, mist, plant, shown, sway};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;
// rgb colour, a: coverage of leaves, or else the height of the relief from 0 to 1
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;
// r light through the roof of leaves, g patches, b height of moss, a the root of its brightness
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var pattern_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var pattern_sampler: sampler;
// How steep the relief is to the right and down: 128 is flat, 1 and 255 are STEEPEST heights per width of the picture
@if(!FOLIAGE)
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var slope_texture: texture_2d<f32>;

// Like in photos.rs
@if(!FOLIAGE)
const STEEPEST: f32 = 128.0;

// Metres after which the light through the leaves repeats.
const GAPS: f32 = 17.0;

// Metres from the eye up to which the edges of shadows are soft.
@if(!FOLIAGE)
const SOFT: f32 = 14.0;

const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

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
    // Solid: the normal, a: how well moss grows here. Leaves: the light of the sun times the tint, a: how much the wet leaf shines
    @location(4) normal: vec4<f32>,
    // From here to the eye. Leaves, w: 1 on twigs, 0 on plants of the ground
    @if(!FOLIAGE)
    @location(5) way: vec3<f32>,
    @if(FOLIAGE)
    @location(5) way: vec4<f32>,
    // Where a leaf passes the line from the eye to the hero, in metres to the right and up, z: how many metres before him
    @if(FOLIAGE)
    @location(6) sight: vec3<f32>,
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
    let normal = vertex.normal;
    let toward = dot(normal, light.to_sun.xyz);

    var out: Varying;
    @if(FOLIAGE) {
        world += sway(world, light.coat.w * hang(vertex.uv, vertex.color.a), globals.time);
    } @else {
        // Stems thinner than a pixel would break up into dashes. On a trunk nobody sees half a pixel.
        let ahead = -dot(world - view.world_position, view.world_from_view[2].xyz);
        let pixel = 2.0 * max(ahead, 0.0) / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
        world += normal * (light.own.z * pixel);
    }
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
        let through = (0.16 + 1.15 * against * against) * min(lit * 4.0, 1.0);
        // Some trees are fresher, others darker.
        let kind = sin(world.x * 0.19 + 1.3) * sin(world.z * 0.23) * 0.5 + 0.5;
        let dull = vec3(dot(vertex.color.rgb, vec3(0.30, 0.55, 0.15)));
        let fresh = mix(dull, vertex.color.rgb, 0.74) * mix(vec3(0.94, 1.12, 1.00), vec3(1.44, 1.30, 0.88), kind);
        out.tint = vec4(fresh * shade_on(normal, toward) * (0.95 + 0.22 * open), open);
        let shine = light.coat.y * pow(saturate(dot(normal, normalize(to_eye + light.to_sun.xyz))), 9.0);
        // The shine is white, so it is measured against the light that it gets here.
        let green = fresh.g * (lit + 1.38 * through);
        out.normal = vec4(fresh * light.sun.rgb * (lit + through * vec3(1.02, 1.38, 0.36)), shine * lit / max(green, 0.05));
    } @else {
        out.uv = vec4(vertex.uv * light.grain.z, foot / GAPS);
        out.world = vec4(world + (normal + light.to_sun.xyz) * light.to_sun.w, out.position.w);
        out.way = way;
        // Every tree has a colour of its own, and so has every piece of ground.
        let kind = sin(world.x * 0.23 + 1.1) * sin(world.z * 0.19 + 0.4) * 0.5 + 0.5;
        let pale = sin(world.x * 0.131 + 2.0 * sin(world.z * 0.083));
        let tone = mix(vec3(1.16, 0.98, 0.80), vec3(0.82, 0.98, 1.12), kind) * (1.0 + 0.24 * pale);
        // Little light reaches the corner in which it begins.
        let corner = 1.0 - light.own.y * exp(-4.0 * max(vertex.uv.y, 0.0));
        out.tint = vec4(vertex.color.rgb * mix(vec3(1.0), tone, light.own.x) * corner, open);
        // Moss grows where it is wet: on top, near the ground, in patches.
        let wet = light.coat.x * (0.40 + 0.60 * normal.y + 0.40 * exp(-max(world.y - light.own.w, 0.0) * 0.18));
        let patches = sin(world.x * 0.8 + 2.0 * sin(world.y * 0.55 + world.z * 0.3)) * sin(world.z * 0.7 + 1.3 * sin(world.x * 0.45));
        // As `fragment` needs it.
        out.normal = vec4(normal, (wet + 0.32 * patches - 0.275) / 0.48);
    }
    return out;
}

// What the roof of leaves and the things nearby let through of the sun: 1 where nothing is in its way. `facing`: 0 where the surface looks
// away from the sun, so that nothing has to be looked up.
fn sunlight(in: Varying, facing: f32) -> f32 {
    // Where the roof is closed, only spots come through.
    let gaps = textureSample(pattern_texture, pattern_sampler, in.uv.zw).r;
    let roof = saturate(gaps * (0.30 + 1.5 * in.tint.a) + (2.2 * in.tint.a - 1.364)) * step(0.001, facing);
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
    @else
    return roof * (0.85 + near * (soft_shadow(at, clip.z, in.world.w) - 0.85));
}

// Four lookups that each blend four texels. From afar one is enough: nobody sees how soft the edge of a shadow is there.
@if(!FOLIAGE)
fn soft_shadow(at: vec2<f32>, depth: f32, away: f32) -> f32 {
    if away > SOFT {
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

// What the air adds (rgb), and which share of the surface is still seen (a). `square`: metres from the eye, times themselves. How thick the
// haze is changes with the reach, so the camera knows it: if this were in the material, the engine would have to prepare every mesh of the
// forest again. The engine shows it only to the fragment shader.
fn air_before(in: Varying, square: f32) -> vec4<f32> {
    @if(DISTANCE_FOG)
    let haze = fog.be.x;
    @else
    let haze = light.cool.a;
    return closed(light, in.mist, in.tint.a, square * (haze * haze));
}

fn finish(color: vec3<f32>, position: vec4<f32>, air: vec4<f32>) -> vec4<f32> {
    let seen = color * air.a + air.rgb;
    @if(TONEMAP_IN_SHADER)
    return vec4(shown(seen, position.xy), 1.0);
    @else
    return vec4(seen, 1.0);
}

// How much is left of a twig: it lies on a flat card, and from its edge that is a long green streak. Far away nobody sees that, and there
// the trees need every leaf. `square`: metres to the eye, times themselves.
@if(FOLIAGE)
fn turned(way: vec4<f32>, square: f32) -> f32 {
    let flat = cross(dpdx(way.xyz), dpdy(way.xyz));
    let ahead = dot(flat, way.xyz);
    let facing = ahead * ahead / max(dot(flat, flat) * square, 1.0e-20);
    return max(smoothstep(0.006, 0.09, facing), max(square / 1200.0 - 0.33, 1.0 - way.w));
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
    if left < light.sun.a {
        discard;
    }
    let sun = sunlight(in, 1.0);
    // Leaves that lie on top are brighter in the photograph, so they also get more of the light.
    let top = min(dot(base.rgb, LUMA) * light.grain.w, 2.5);
    let color = base.rgb * (0.45 + 0.55 * top) * (in.tint.rgb + in.normal.rgb * sun)
        + in.normal.rgb * (sun * in.normal.a * top * top);
    return finish(color, in.position, air_before(in, square));
}

@if(!FOLIAGE)
@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, in.uv.xy);
    let again_uv = in.uv.xy * light.grain.x + 0.37;
    let again = textureSample(base_texture, base_sampler, again_uv);
    let pattern = textureSample(pattern_texture, pattern_sampler, in.uv.xy * (4.7 / light.grain.z));

    // Moss begins in the cracks and closes over them, here more and there less: a smooth step from 0.14 to 0.62 of
    // `wet` + 0.45 (again - 0.5) + 0.62 (0.5 - base) + 0.22 (patches + height of moss - 1).
    let grow = saturate(in.normal.a + 0.9375 * again.a - 1.2917 * base.a + 0.4583 * (pattern.g + pattern.b));
    let moss = grow * grow * (3.0 - 2.0 * grow);
    // Moss lies soft over the relief. Of the large picture there is less.
    let share = 0.8 * min(light.grain.x, 1.0);
    let steep = STEEPEST * 255.0 / 127.0 * light.coat.z;
    let slopes = textureSample(slope_texture, base_sampler, in.uv.xy).rg + share * textureSample(slope_texture, base_sampler, again_uv).rg;
    let slope = (slopes - (1.0 + share) * 128.0 / 255.0) * (steep - 0.6 * steep * moss);
    let normal = tilt(in.normal.xyz, in.way, in.uv.xy, slope);

    // The large picture over the small one hides that both repeat.
    let varied = base.rgb * mix(1.0, dot(again.rgb, LUMA) * light.grain.w, light.grain.y);
    let below = min(dot(varied, LUMA) * light.grain.w, 2.0);
    // Moss is soft: its cushions differ less than what lies below. The photograph shows through where it is thin.
    let tuft = 0.45 + 2.3 * pattern.a * pattern.a;
    let shade = dot(in.tint.rgb, vec3(0.3, 0.5, 0.2));
    let green = mix(vec3(0.064, 0.064, 0.019), vec3(0.122, 0.132, 0.030), pattern.b)
        * (tuft * (0.50 + 0.50 * below) * (0.35 + 1.2 * shade));
    let color = mix(varied * in.tint.rgb, green, moss * 0.92);

    let toward = dot(normal, light.to_sun.xyz);
    let facing = saturate(toward);
    let sun = sunlight(in, facing);
    let ambient = shade_on(normal, toward) * ((0.55 + 0.60 * base.a) * (0.95 + 0.22 * in.tint.a));

    // Wet things shine: the sun as a highlight, the sky at a flat angle.
    let square = dot(in.way, in.way);
    // A vine that has been let go swings back, often through the camera. The one in his hands is farther away.
    @if(GLOW) {
        if square < 0.8 + 2.0 * fract(dot(vec2(171.0, 231.0), in.position.xy) * (1.0 / 71.0)) {
            discard;
        }
    }
    let to_eye = in.way * inverseSqrt(square);
    let faced = dot(normal, to_eye);
    @if(POOL)
    // Water stands where the mud lies low.
    let gloss = light.coat.y * (1.0 - 0.85 * smoothstep(0.30, 0.55, base.a));
    @else
    let gloss = light.coat.y * (1.0 - moss) * (1.1 - 0.5 * base.a);
    // How close the mirrored sun is to the eye
    let close = saturate(2.0 * faced * toward - dot(to_eye, light.to_sun.xyz));
    let close_4 = close * close * close * close;
    let spark = close_4 * close_4 * close_4 * close_4 * 1.1;
    let edge = 1.0 - saturate(faced);
    let fresnel = (0.04 + 0.96 * edge * edge * edge * edge) * (normal.y * 0.5 + 0.5);
    @if(!POOL)
    let mirrored = light.haze.rgb * (fresnel * gloss);
    @if(POOL)
    var mirrored = vec3(0.0);
    @if(POOL) {
        let mirror = reflect(-to_eye, normal);
        // The trunks stand in it upside down, and the plants at the shore darken it.
        let around = atan2(mirror.z, mirror.x);
        let trunks = sin(around * 17.0 + in.world.x * 0.35) + sin(around * 29.0 + in.world.z * 0.31);
        let gaps = smoothstep(-0.3, 1.7, trunks) * smoothstep(0.02, 0.30, mirror.y);
        mirrored = air_light(light, mirror) * (fresnel * gloss * mix(0.10, 0.65, gaps));
    }
    var lit = color * (light.sun.rgb * (facing * sun) + ambient) + light.sun.rgb * (spark * sun * gloss) + mirrored;
    let air = air_before(in, square);
    @if(GLOW) {
        let pulse = 0.8 + 0.2 * sin(globals.time * 2.2 - in.world.y * 1.4);
        // It reaches through the haze.
        lit += light.glow.rgb * ((0.35 + 0.65 * base.a) * pulse * (0.6 + 0.8 * edge)) * (2.5 - 1.5 * air.a);
    }
    return finish(lit, in.position, air);
}
