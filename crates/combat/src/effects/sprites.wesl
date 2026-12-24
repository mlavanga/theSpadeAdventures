// Paints every effect: rectangles in the world, each with one of the shapes of sprite.rs on it.

import bevy_render::view::View;

@group(0) @binding(0) var<uniform> view: View;

struct Sprite {
    @builtin(vertex_index) corner: u32,
    // w: shape
    @location(0) place: vec4<f32>,
    // Half width in the world. w: age, from 0 to 1 for most shapes
    @location(1) right: vec4<f32>,
    // Half height in the world. w: seed
    @location(2) up: vec4<f32>,
    // Light that is added, and how much is covered
    @location(3) ink: vec4<f32>,
}

struct Varying {
    @builtin(position) position: vec4<f32>,
    // From -1 to 1
    @location(0) uv: vec2<f32>,
    // Shape, age, seed, height for each width
    @location(1) @interpolate(flat) look: vec4<f32>,
    @location(2) @interpolate(flat) ink: vec4<f32>,
}

@vertex
fn vertex(sprite: Sprite) -> Varying {
    let uv = vec2(f32(sprite.corner & 1u), f32(sprite.corner >> 1u)) * 2.0 - 1.0;
    let place = sprite.place.xyz + sprite.right.xyz * uv.x + sprite.up.xyz * uv.y;
    let size = vec2(length(sprite.right.xyz), length(sprite.up.xyz));
    let to_eye = view.world_position - place;
    let distance = length(to_eye);
    var out: Varying;
    out.position = view.clip_from_world * vec4(place, 1.0);
    // Counts as a little nearer than it is. That hides the hard line where it cuts into the ground or into a body.
    let shape = i32(sprite.place.w + 0.5);
    var soft = min(0.6 * min(size.x, size.y), 0.45);
    if shape == 3 {
        soft = min(size.x, 1.0);
    } else if shape == 21 {
        // Beams shine over everything around them.
        soft = min(1.6 * size.x, 0.6 * distance);
    }
    let nearer = view.clip_from_world * vec4(place + to_eye * soft / max(distance, 1.0), 1.0);
    if out.position.w > 0.5 && nearer.w > 0.05 {
        out.position.z = nearer.z / nearer.w * out.position.w;
    }
    out.uv = uv;
    out.look = vec4(sprite.place.w, sprite.right.w, sprite.up.w, size.y / max(size.x, 0.0001));
    // Nothing flashes right in front of the eye.
    out.ink = sprite.ink * smoothstep(0.4, 1.6, length(view.world_position - sprite.place.xyz));
    return out;
}

const PI: f32 = 3.14159265;

fn hash(at: vec2<f32>) -> f32 {
    var q = fract(at.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let f = fract(at);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(cell), hash(cell + vec2(1.0, 0.0)), s.x);
    let high = mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), s.x);
    return mix(low, high, s.y);
}

fn cloud(at: vec2<f32>) -> f32 {
    return 0.55 * noise(at) + 0.3 * noise(at * 2.1 + 7.7) + 0.15 * noise(at * 4.3 + 3.1);
}

// 1 on a line of this width around 0, with soft edges
fn stroke(at: f32, width: f32) -> f32 {
    return 1.0 - smoothstep(0.4 * width, width, abs(at));
}

fn glow(uv: vec2<f32>) -> vec4<f32> {
    let d = max(1.0 - dot(uv, uv), 0.0);
    return vec4(vec3(1.0 + 0.8 * pow(d, 10.0)), d * d * d + 0.4 * pow(d, 12.0));
}

fn streak(uv: vec2<f32>) -> vec4<f32> {
    let along = 0.5 * uv.y + 0.5;
    let width = max(1.0 - abs(uv.x) / max(0.25 + 0.75 * along, 0.01), 0.0);
    let core = width * width;
    return vec4(vec3(1.0 + 1.5 * core * along), core * along * along * (1.0 - smoothstep(0.85, 1.0, along)));
}

fn ring(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let thick = mix(0.13, 0.05, age) * select(1.0, 0.45, seed >= 1.0);
    let band = smoothstep(0.88 - 3.0 * thick, 0.88, r) * (1.0 - smoothstep(0.88, 0.88 + thick, r));
    let angle = atan2(uv.y, uv.x) / PI;
    let rough = 0.65 + 0.7 * noise(vec2(abs(angle) * 9.0 + seed * 40.0, 3.0 * r + seed));
    return vec4(vec3(1.0 + band * band), band * band * rough);
}

fn puff(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let n = cloud(uv * 1.8 + seed * 57.0);
    let mask = smoothstep(0.0, 0.6, 1.25 * (1.0 - r) + 1.1 * (n - 0.5) - 0.35 * age);
    let inner = cloud(uv * 1.8 + seed * 57.0 + vec2(0.18, -0.22));
    return vec4(vec3(0.95 + 1.6 * (n - inner)), mask);
}

fn leaf(uv: vec2<f32>, seed: f32) -> vec4<f32> {
    let wide = 0.62 * sqrt(max(1.0 - uv.y * uv.y, 0.0)) * (1.0 - 0.45 * uv.y);
    let mask = 1.0 - smoothstep(wide - 0.09, wide, abs(uv.x));
    let rib = stroke(uv.x, 0.09) + 0.5 * stroke(fract(uv.y * 4.0 - abs(uv.x) * 3.0) - 0.5, 0.16);
    let side = select(0.82, 1.12, uv.x > 0.0);
    return vec4(vec3(side + 0.35 * rib), mask);
}

fn splinter(uv: vec2<f32>, seed: f32) -> vec4<f32> {
    let along = 0.5 * uv.y + 0.5;
    let rough = 0.35 * (noise(vec2(uv.y * 3.0 + seed * 31.0, seed * 9.0)) - 0.5);
    let wide = 0.75 * pow(max(1.0 - along, 0.0), 0.6) * smoothstep(0.0, 0.12, along);
    let mask = 1.0 - smoothstep(wide - 0.15, wide, abs(uv.x + rough));
    return vec4(vec3(0.8 + 0.5 * noise(vec2(uv.x * 5.0, uv.y * 1.5 + seed * 7.0)) + 0.25 * uv.x), mask);
}

fn drop(uv: vec2<f32>) -> vec4<f32> {
    let along = clamp(0.5 * uv.y + 0.5, 0.0, 1.0);
    let wide = 0.8 * sqrt(along) * pow(1.0 - along, 0.45) * 1.25;
    let edge = abs(uv.x) / max(wide, 0.001);
    let mask = 1.0 - smoothstep(0.75, 1.0, edge);
    let shine = exp(-14.0 * dot(uv - vec2(-0.2, 0.35), uv - vec2(-0.2, 0.35)));
    return vec4(vec3(0.7 + 0.7 * edge * edge + 2.2 * shine), mask * (0.55 + 0.45 * edge * edge + shine));
}

fn slash(uv: vec2<f32>, age: f32, half_arc: f32) -> vec4<f32> {
    let r = length(uv);
    let angle = atan2(uv.x, uv.y);
    // The blade is quick at first and leaves its light behind.
    let swept = 1.0 - pow(1.0 - clamp(age * 1.8, 0.0, 1.0), 2.2);
    let head = mix(-half_arc, half_arc, swept);
    let behind = (head - angle) / max(half_arc, 0.5);
    let trail = smoothstep(-0.02, 0.02, behind) * exp(-max(behind, 0.0) * mix(0.7, 2.2, age));
    // Thin at both ends of the sweep, wide in between, and never beyond the rim: that would fill everything up to the hero
    let inner = min(mix(0.90, 0.40, smoothstep(0.0, 0.35, behind)) + 0.35 * age, 0.94);
    let lines = 0.55 + 0.6 * noise(vec2(r * 30.0, angle * 1.2 + 5.0));
    let body = smoothstep(inner, 0.95, r) * (1.0 - smoothstep(0.955, 0.99, r));
    let edge = smoothstep(0.80, 0.94, r) * (1.0 - smoothstep(0.95, 0.985, r));
    let gone = 1.0 - smoothstep(0.5, 1.0, age);
    let mask = (0.85 * body * lines + 0.9 * edge) * trail * gone * smoothstep(-half_arc - 0.02, -half_arc + 0.2, angle);
    return vec4(vec3(1.0 + 1.8 * edge), mask);
}

fn bolt(uv: vec2<f32>, tick: f32, seed: f32, aspect: f32) -> f32 {
    let env = sqrt(max(1.0 - uv.y * uv.y, 0.0));
    let along = uv.y * max(aspect, 1.0);
    let bend = (noise(vec2(along * 0.45 + seed * 91.0, tick)) - 0.5) * 1.3
        + (noise(vec2(along * 1.3 + seed * 37.0, tick + 9.0)) - 0.5) * 0.55;
    let off = abs(uv.x - bend * env);
    return (1.0 - smoothstep(0.02, 0.10, off)) * 1.3 + 0.55 * exp(-off * 7.0) * (1.0 - smoothstep(0.7, 1.0, abs(uv.x)));
}

fn lightning(uv: vec2<f32>, age: f32, seed: f32, aspect: f32) -> vec4<f32> {
    let tick = floor(age * 5.0) * 3.7;
    let light = bolt(uv, tick, seed, aspect) + 0.45 * bolt(uv, tick + 50.0, seed + 0.31, aspect);
    return vec4(vec3(0.8 + 0.8 * light), light * (1.0 - age * age));
}

fn arrow(uv: vec2<f32>, seed: f32) -> vec4<f32> {
    let shaft = 1.0 - smoothstep(0.10, 0.17, abs(uv.x));
    let tip = 1.0 - smoothstep(0.0, 0.08, abs(uv.x) - 0.62 * clamp((1.0 - uv.y) / 0.22, 0.0, 1.0) * step(0.78, uv.y));
    let feather = 1.0 - smoothstep(0.55, 0.65, abs(uv.x) + 1.2 * (max(uv.y + 0.72, 0.0) + max(-0.92 - uv.y, 0.0) * 4.0));
    var tint = vec3(0.45, 0.30, 0.16);
    var mask = shaft * step(uv.y, 0.8);
    if uv.y > 0.78 {
        // Glassy obsidian, or steel for the bolt of the crossbow
        tint = mix(vec3(0.10, 0.10, 0.16), vec3(0.75, 0.8, 0.9), max(seed, stroke(uv.x - 0.15, 0.2)));
        mask = tip;
    }
    if uv.y < -0.6 {
        tint = mix(vec3(0.85, 0.22, 0.10), vec3(0.95, 0.75, 0.25), step(0.5, fract(uv.y * 9.0)));
        mask = max(mask, feather);
    }
    return vec4(tint, mask);
}

fn serpent(uv: vec2<f32>, stretch: f32, seed: f32) -> vec4<f32> {
    let round = sqrt(max(1.0 - uv.x * uv.x, 0.0));
    // Neighbours meet in the same pattern: it only depends on the place along the body.
    let along = (seed + stretch * uv.y) * 2.6;
    // Scales in two crossing rows, and light diamonds along the back
    let across = asin(clamp(uv.x, -1.0, 1.0)) * 1.3;
    let scale = max(stroke(fract(along + across) - 0.5, 0.2), stroke(fract(along - across) - 0.5, 0.2));
    let water = cloud(vec2(across * 2.0, along * 0.7));
    let diamond = 1.0 - smoothstep(0.55, 0.75, abs(across) * 1.6 + abs(fract(along * 0.5) - 0.5) * 2.0);
    var tint = mix(vec3(0.01, 0.14, 0.22), vec3(0.06, 0.55, 0.60), round * (0.25 + 0.95 * water));
    tint += vec3(0.04, 0.26, 0.26) * scale * round;
    tint = mix(tint, vec3(0.80, 1.05, 0.62), 0.75 * diamond);
    tint += vec3(0.25, 0.95, 1.05) * pow(1.0 - round, 2.0) + vec3(0.6) * pow(max(round - abs(uv.x + 0.35), 0.0), 6.0);
    return vec4(tint, 1.0 - smoothstep(0.9, 1.0, length(uv)));
}

fn serpent_head(uv: vec2<f32>, age: f32) -> vec4<f32> {
    // Seen from above: narrow neck below, wide jaws, blunt snout ahead
    let y = uv.y;
    let wide = 0.86 * mix(0.55, 1.0, smoothstep(-0.95, -0.15, y)) * sqrt(max(1.0 - pow(max(y + 0.05, 0.0) / 1.02, 3.0), 0.0));
    let edge = abs(uv.x) / max(wide, 0.001);
    let mask = (1.0 - smoothstep(0.92, 1.0, edge)) * smoothstep(-1.0, -0.8, y);
    let round = sqrt(max(1.0 - edge * edge, 0.0));
    let scale = stroke(fract(3.0 * y + 2.2 * abs(uv.x)) - 0.5, 0.2);
    var tint = mix(vec3(0.03, 0.26, 0.34), vec3(0.14, 0.70, 0.70), round) + vec3(0.06, 0.3, 0.3) * scale * round;
    tint = mix(tint, vec3(0.80, 0.97, 0.82), 0.7 * stroke(abs(uv.x) - 0.16 - 0.12 * y, 0.09) * step(-0.8, y));
    let eye = length(vec2(abs(uv.x) - 0.46, y - 0.22) * vec2(1.0, 0.8));
    tint = mix(tint, vec3(2.6, 1.7, 0.2), 1.0 - smoothstep(0.10, 0.16, eye));
    tint = mix(tint, vec3(0.05, 0.02, 0.0), stroke(abs(uv.x) - 0.46, 0.045) * (1.0 - smoothstep(0.08, 0.13, eye)));
    let nostril = length(vec2(abs(uv.x) - 0.14, y - 0.80));
    tint = mix(tint, vec3(0.0, 0.08, 0.1), 1.0 - smoothstep(0.03, 0.06, nostril));
    tint += vec3(0.2, 0.75, 0.85) * pow(edge, 4.0) * 0.6;
    return vec4(tint, mask);
}

fn cracks(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let angle = atan2(uv.y, uv.x) / PI;
    let bend = 0.5 * noise(vec2(r * 6.0, seed * 13.0)) + 0.3 * noise(vec2(r * 17.0, seed * 5.0));
    let main = abs(fract((angle + 0.13 * bend) * 5.5 + seed) - 0.5);
    let side = abs(fract((angle - 0.22 * bend) * 8.0 + seed * 3.0) - 0.5);
    // As wide in metres near the middle as farther out, and thin at the end
    let wide = 0.055 * (1.05 - r) / max(r, 0.12);
    let core = stroke(main, wide * 1.7) + 0.7 * stroke(side, wide * 1.5) * step(0.25, r);
    let halo = exp(-main / max(wide * 2.2, 0.001)) * 0.35;
    let grown = 1.0 - smoothstep(age * 5.0, age * 5.0 + 0.1, r);
    let fade = (1.0 - smoothstep(0.5, 0.98, r)) * (1.0 - smoothstep(0.35, 1.0, age));
    return vec4(vec3(0.75 + 0.9 * core), (min(core, 1.2) + halo) * grown * fade);
}

fn thorn(uv: vec2<f32>, seed: f32) -> vec4<f32> {
    let along = 0.5 * uv.y + 0.5;
    let wide = 0.9 * pow(max(1.0 - along, 0.0), 0.75) * smoothstep(0.0, 0.05, along);
    let mask = 1.0 - smoothstep(wide - 0.18, wide, abs(uv.x));
    let light = 0.65 + 0.7 * smoothstep(-0.1, 0.35, uv.x / max(wide, 0.05));
    let tint = mix(vec3(0.16, 0.24, 0.07), vec3(0.85, 0.78, 0.36), smoothstep(0.25, 1.0, along)) * light;
    return vec4(tint, mask);
}

fn plate(uv: vec2<f32>, seed: f32) -> vec4<f32> {
    let rough = 0.16 * (noise(uv * 3.0 + seed * 19.0) - 0.5);
    let shape = max(abs(uv.x) * 1.15, abs(uv.y)) + 0.32 * abs(uv.x * uv.y) + rough;
    let mask = 1.0 - smoothstep(0.84, 0.9, shape);
    let ridge = noise(vec2(uv.x * 5.0 + seed * 11.0 + 0.6 * noise(uv * 2.0), uv.y * 1.2 + seed));
    let bark = mix(vec3(0.09, 0.05, 0.025), vec3(0.46, 0.29, 0.15), ridge * ridge * 1.5) * (0.95 - 0.35 * uv.x);
    let rim = smoothstep(0.70, 0.86, shape);
    let vein = stroke(ridge - 0.42, 0.05);
    return vec4(bark + vec3(0.35, 0.95, 0.10) * (rim * 0.4 + vein * 0.5), mask);
}

fn star(uv: vec2<f32>) -> vec4<f32> {
    let a = abs(uv);
    let beams = exp(-a.x * 16.0) * pow(max(1.0 - a.y, 0.0), 2.0) + exp(-a.y * 16.0) * pow(max(1.0 - a.x, 0.0), 2.0);
    let core = exp(-dot(uv, uv) * 26.0);
    return vec4(vec3(1.0 + core), beams + core);
}

fn circle(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let angle = atan2(uv.y, uv.x) / PI + age * seed;
    var light = stroke(r - 0.95, 0.03) + stroke(r - 0.76, 0.02) + 0.5 * stroke(r - 0.40, 0.02);
    // Signs between the two outer lines: every field has another one, made of two strokes and a dot.
    let field = angle * 12.0;
    let id = floor(field + 48.0);
    let sign_at = vec2((fract(field) - 0.5) * 2.0, (r - 0.855) / 0.095);
    let lean = (hash(vec2(id, 3.0)) - 0.5) * 1.6;
    let height = hash(vec2(id, 8.0)) * 1.1 - 0.55;
    let one = stroke(sign_at.x - lean * sign_at.y, 0.17) * step(abs(sign_at.y), 0.62);
    let two = stroke(sign_at.y - height, 0.2) * step(abs(sign_at.x), 0.5);
    let dot_at = sign_at - vec2(sign(lean) * -0.45, -height);
    light += max(max(one, two), 1.0 - smoothstep(0.10, 0.2, length(dot_at)));
    // A star of leaves inside
    let petal = abs(fract(angle * 3.0) - 0.5) * 2.0;
    light += 0.55 * stroke(r - 0.42 - 0.31 * petal * petal, 0.025) * step(r, 0.76);
    let veil = 0.16 * smoothstep(0.2, 0.95, r) * step(r, 0.95);
    return vec4(vec3(1.0), light + veil);
}

fn rope(uv: vec2<f32>, aspect: f32) -> vec4<f32> {
    let twist = fract(uv.y * aspect * 0.22 + uv.x * 0.6);
    let round = sqrt(max(1.0 - uv.x * uv.x, 0.0));
    return vec4(vec3((0.45 + 0.6 * twist) * (0.4 + 0.7 * round)), 1.0 - smoothstep(0.8, 1.0, abs(uv.x)));
}

fn hexagons(at: vec2<f32>) -> f32 {
    let s = vec2(1.0, 1.7320508);
    let a = (fract(at / s) - 0.5) * s;
    let b = (fract(at / s + 0.5) - 0.5) * s;
    let cell = abs(select(b, a, dot(a, a) < dot(b, b)));
    return max(dot(cell, 0.5 * s), cell.x);
}

fn shell(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let z = sqrt(max(1.0 - r * r, 0.0));
    let rim = pow(1.0 - z, 3.0) * step(r, 1.0);
    let grid = smoothstep(0.40, 0.49, hexagons(uv / (0.35 + z) * 4.2));
    let spark = step(0.72, noise(floor(uv / (0.35 + z) * 4.2) + floor(age * 14.0) * 7.0 + seed));
    let mask = (0.95 * rim + grid * (0.14 + 0.5 * rim + 0.35 * spark * (1.0 - z)) + 0.05) * (1.0 - smoothstep(0.985, 1.0, r));
    // It ends softly above the ground.
    return vec4(vec3(1.0 + 0.7 * rim), mask * (1.0 - smoothstep(0.45, 1.0, age)) * smoothstep(-0.22, 0.15, uv.y));
}

fn orb(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let z = sqrt(max(1.0 - r * r, 0.0));
    let swirl = cloud(vec2(atan2(uv.y, uv.x) * 1.2 + age * 6.0, r * 2.5 - age * 5.0 + seed));
    let shine = exp(-26.0 * dot(uv - vec2(-0.32, 0.38), uv - vec2(-0.32, 0.38)));
    let tint = mix(vec3(0.05, 0.36, 0.55), vec3(0.55, 0.95, 1.0), clamp((1.0 - z) * 0.9 + (swirl - 0.4) * 0.9, 0.0, 1.0));
    return vec4(tint + 2.0 * shine, (1.0 - smoothstep(0.9, 1.0, r)) * (0.72 + 0.28 * (1.0 - z)));
}

fn claws(uv: vec2<f32>, age: f32) -> vec4<f32> {
    let along = 0.5 - 0.5 * uv.y;
    let shown = smoothstep(along - 0.05, along + 0.05, age * 3.5);
    let env = pow(max(1.0 - uv.y * uv.y, 0.0), 0.6);
    var light = 0.0;
    for (var i = -1; i <= 1; i++) {
        let middle = 0.46 * f32(i) + 0.22 * (1.0 - uv.y * uv.y);
        light += stroke(uv.x - middle, 0.15 * env) * (1.0 - 0.25 * abs(f32(i)));
    }
    return vec4(vec3(1.0 + light), light * shown * (1.0 - smoothstep(0.45, 1.0, age)));
}

fn rays(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let angle = atan2(uv.y, uv.x) / PI;
    let turn = age * 0.6 + seed;
    let beams = pow(noise(vec2((abs(angle) + turn) * 11.0, seed * 7.0)), 2.0) + pow(noise(vec2((abs(angle) - turn) * 7.0, 3.0)), 2.0);
    let fade = pow(max(1.0 - r, 0.0), 1.5);
    return vec4(vec3(1.0), (beams * smoothstep(0.03, 0.2, r) + 0.6 * exp(-r * r * 20.0)) * fade);
}

fn front(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let height = 0.5 * uv.y + 0.5;
    let n = cloud(vec2(uv.x * 1.1 + seed * 23.0, height * 1.3 - age * 2.0 + seed * 3.0));
    let top = 0.35 + 0.65 * n;
    let sides = 1.0 - smoothstep(0.7, 1.0, abs(uv.x));
    let mask = (1.0 - smoothstep(top - 0.4, top, height)) * sides;
    let foot = pow(max(1.0 - height, 0.0), 5.0);
    return vec4(vec3(0.75 + 0.6 * n + 1.8 * foot), mask * (1.0 - age * age));
}

fn pillar(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let height = 0.5 * uv.y + 0.5;
    let lines = 0.4 + 0.9 * noise(vec2(uv.x * 6.0 + seed * 9.0, height * 1.5 - age * 5.0));
    let round = sqrt(max(1.0 - uv.x * uv.x, 0.0));
    // Its foot is round like the circle on the ground.
    let foot = 0.2 * (1.0 - round);
    let mask = pow(round, 6.0) * pow(max(1.0 - height, 0.0), 1.3) * smoothstep(foot, foot + 0.14, height);
    return vec4(vec3(1.0), 1.15 * lines * mask);
}

fn flash(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let r = length(uv);
    let angle = atan2(uv.y, uv.x) / PI;
    let points = noise(vec2(abs(angle) * 7.0 + seed * 31.0, seed * 17.0 + sign(angle) * 5.0));
    let reach = (0.22 + 0.78 * points * points) * mix(0.75, 1.0, age);
    let body = 1.0 - smoothstep(0.25 * reach, reach, r);
    let hollow = smoothstep(age * 1.1 - 0.35, age * 1.1, r);
    return vec4(vec3(1.0 + 1.6 * body), body * body * hollow * (1.0 - age * age));
}

fn stream(uv: vec2<f32>, age: f32, seed: f32) -> vec4<f32> {
    let across = abs(uv.x);
    let flow = cloud(vec2(uv.x * 1.6 + 3.0, (seed + 0.5 * uv.y) * 1.7 - age * 9.0));
    let edge = smoothstep(0.55, 0.9, across + 0.25 * (flow - 0.5));
    let tint = mix(vec3(0.05, 0.42, 0.58), vec3(0.55, 1.0, 1.05), clamp(edge + 1.6 * (flow - 0.45), 0.0, 1.0));
    // Neighbours overlap by a third of this piece at both ends, and there both together make a whole.
    let share = clamp((1.0 - abs(uv.y)) * 1.5, 0.0, 1.0);
    return vec4(tint, (1.0 - smoothstep(0.86, 1.0, across)) * (0.45 + 0.55 * edge) * share);
}

fn disc(at: vec2<f32>, size: f32) -> f32 {
    return length(at) - size;
}

fn jaguar(uv: vec2<f32>, age: f32) -> vec4<f32> {
    let p = vec2(abs(uv.x), uv.y);
    // Broad head, round ears, heavy jaw
    var head = disc((p - vec2(0.0, 0.08)) * vec2(0.92, 1.05), 0.58);
    head = min(head, disc((p - vec2(0.17, -0.36)) * vec2(1.0, 0.95), 0.34));
    let ear = disc(p - vec2(0.50, 0.58), 0.20);
    head = min(head, ear);
    let outline = exp(-abs(head) * 26.0) + 0.35 * exp(-abs(disc(p - vec2(0.50, 0.58), 0.10)) * 30.0);
    let inside = 1.0 - smoothstep(-0.02, 0.01, head);
    // Eyes that glow, slanted towards the nose
    let e = p - vec2(0.27, 0.12);
    let slanted = vec2(e.x * 0.94 + e.y * 0.34, e.y * 0.94 - e.x * 0.34);
    let eye = 1.0 - smoothstep(0.75, 1.0, length(slanted / vec2(0.15, 0.075)));
    let pupil = 1.0 - smoothstep(0.02, 0.035, abs(slanted.x));
    let nose = (1.0 - smoothstep(0.0, 0.03, max(p.x * 0.9 + (-0.17 - uv.y) * 0.9 - 0.11, abs(uv.y + 0.19) - 0.075)));
    let mouth = stroke(length(p - vec2(0.13, -0.32)) - 0.13, 0.035) * step(uv.y, -0.34) + stroke(uv.x, 0.03) * step(abs(uv.y + 0.34), 0.09);
    let bridge = stroke(p.x - 0.12 - 0.12 * max(uv.y, 0.0), 0.05) * smoothstep(-0.2, 0.0, uv.y) * step(uv.y, 0.35);
    // Dark rosettes on forehead and cheeks
    let cell = vec2(p.x * 5.5 + 0.5 * floor(p.y * 5.5), p.y * 5.5);
    let jitter = vec2(hash(floor(cell)), hash(floor(cell) + 9.0)) - 0.5;
    let spot_at = fract(cell) - 0.5 + 0.36 * jitter;
    let ragged = 0.20 + 0.07 * jitter.y + 0.05 * sin(5.0 * atan2(spot_at.y, spot_at.x) + 9.0 * jitter.x);
    let spots = stroke(length(spot_at) - ragged, 0.12) * smoothstep(0.30, 0.42, length(p - vec2(0.12, -0.05))) * smoothstep(0.03, 0.10, -head);
    let light = outline + inside * (0.20 + 0.45 * spots + 1.7 * eye * (1.0 - pupil) + 0.8 * nose + 0.7 * mouth + 0.45 * bridge);
    return vec4(vec3(1.0 + 0.8 * eye), light);
}

fn paint(shape: i32, uv: vec2<f32>, age: f32, seed: f32, aspect: f32) -> vec4<f32> {
    switch shape {
        case 1: { return streak(uv); }
        case 2: { return ring(uv, age, seed); }
        case 3: { return puff(uv, age, seed); }
        case 4: { return leaf(uv, seed); }
        case 5: { return splinter(uv, seed); }
        case 6: { return drop(uv); }
        case 7: { return slash(uv, age, seed); }
        case 8: { return lightning(uv, age, seed, aspect); }
        case 9: { return arrow(uv, seed); }
        case 10: { return serpent(uv, age, seed); }
        case 11: { return serpent_head(uv, age); }
        case 12: { return cracks(uv, age, seed); }
        case 13: { return thorn(uv, seed); }
        case 14: { return plate(uv, seed); }
        case 15: { return star(uv); }
        case 16: { return circle(uv, age, seed); }
        case 17: { return rope(uv, aspect); }
        case 18: { return shell(uv, age, seed); }
        case 19: { return orb(uv, age, seed); }
        case 20: { return claws(uv, age); }
        case 21: { return rays(uv, age, seed); }
        case 22: { return front(uv, age, seed); }
        case 23: { return pillar(uv, age, seed); }
        case 24: { return flash(uv, age, seed); }
        case 25: { return stream(uv, age, seed); }
        case 26: { return jaguar(uv, age); }
        default: { return glow(uv); }
    }
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let painted = paint(i32(in.look.x + 0.5), in.uv, in.look.y, in.look.z, in.look.w);
    var light = in.ink.rgb * painted.rgb;
    @if(FINAL) {
        // Rolls off before it is brighter than white, because nothing does it later. The hue stays, only the brightest light
        // turns white.
        let peak = max(max(light.r, light.g), max(light.b, 0.0001));
        light = mix(light * (1.0 - exp(-1.3 * peak)) / peak, vec3(1.0), 0.75 * smoothstep(1.6, 7.0, peak));
    }
    let mask = max(painted.a, 0.0);
    return vec4(light * mask, clamp(in.ink.a * mask, 0.0, 1.0));
}
