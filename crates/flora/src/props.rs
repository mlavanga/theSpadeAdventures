//! How things, altars, webs and platforms are drawn.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_routes::Routes;
use ts_worldgen::{Kind, noise};

use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, Ring, Tint, across, tint};
use crate::thing::Thing;
use crate::tree::{Hut, Tree};

/// Colours of old machines: paint, rust, bare steel.
const PAINT: Vec3 = vec3(0.92, 0.66, 0.24);
const RUST: Vec3 = vec3(0.72, 0.42, 0.26);
const STEEL: Vec3 = vec3(0.56, 0.56, 0.58);
/// Freshly cut wood.
const CUT: Vec3 = vec3(1.0, 0.86, 0.60);
const STONE: Vec3 = vec3(0.74, 0.76, 0.70);

pub(crate) fn things(pen: &Pen, parts: &mut Parts) {
    for thing in &pen.cell.things {
        draw_thing(pen, thing, parts);
    }
    if pen.far < 2 {
        for web in &pen.cell.webs {
            draw_web(pen, *web, parts.at(Layer::Stone));
        }
    }
}

pub(crate) fn buildings(pen: &Pen, parts: &mut Parts) {
    for altar in &pen.cell.altars {
        draw_altar(pen, *altar, parts.at(Layer::Stone));
    }
    for stop in &pen.cell.stops {
        draw_platform(pen, *stop, parts);
    }
    for tree in &pen.cell.trees {
        if let Some(hut) = &tree.hut {
            draw_hut(pen, tree, hut, parts);
        }
    }
}

fn straight(from: Vec3, to: Vec3, radius: f32) -> [Ring; 2] {
    let long = from.distance(to);
    [(from, 0.0), (to, long / 2.5)].map(|(center, v)| Ring { center, radius, v })
}

/// Of what a cut face is made. Far away it is not worth a mesh of its own.
fn cut_layer(far: usize) -> Layer {
    if far < 2 { Layer::Planks } else { Layer::Wood }
}

/// A felled trunk with two cut faces.
fn log(parts: &mut Parts, far: usize, ends: [Vec3; 2], radius: f32, color: impl Fn(Vec3, Vec3) -> Tint, cut: Tint) {
    let sides = [10, 7, 5][far];
    let [from, to] = ends;
    let axis = (to - from).normalize_or(Vec3::X);
    let around = libm::roundf(2.6 * radius).max(1.0);
    parts
        .at(Layer::Wood)
        .tube(&straight(from, to, radius), sides, around, color);
    cut_face(parts, far, from, -axis, radius, sides, cut);
    cut_face(parts, far, to, axis, radius, sides, cut);
}

/// A cut face shows the rings of the years: the boards of the picture run in circles around its middle. Far away it is a plain disc.
fn cut_face(parts: &mut Parts, far: usize, center: Vec3, normal: Vec3, radius: f32, sides: usize, color: Tint) {
    let geometry = parts.at(cut_layer(far));
    if far >= 2 {
        geometry.disc(center, normal, radius, sides, color);
        return;
    }
    let shift = center.x.fract().abs();
    geometry.rings(center, normal, radius, sides, |share, around| {
        let across = shift + 10.0 * share / PLANKS.0 as f32;
        // Bark around it, and the oldest wood is the darkest.
        let tone = if share > 0.99 { 0.45 } else { 0.8 + 0.2 * share };
        let [red, green, blue, open] = color;
        let dim = |part: u8| (f32::from(part) * tone) as u8;
        (vec2(around, across) / PLANKS.2, [dim(red), dim(green), dim(blue), open])
    });
}

fn draw_thing(pen: &Pen, thing: &Thing, parts: &mut Parts) {
    let far = pen.far.min(2);
    let sides = [10, 7, 5][far];
    let light = pen.light(0.5);
    let (moss, mossy) = pen.moss();
    let bark = Vec3::from(pen.look.bark);
    let wood = |shade: f32| {
        move |_: Vec3, normal: Vec3| {
            tint(
                bark.lerp(moss, mossy * (normal.y + 0.1).clamp(0.0, 1.0)),
                shade * light * (0.72 + 0.28 * normal.y),
            )
        }
    };
    let half = thing.ahead * (0.5 * thing.length);
    let mut rng = Rng::new(thing.seed, "looks");
    match thing.kind {
        Kind::Rock if far < 2 || thing.size > 0.7 => {
            let (rings, sides) = [(6, 10), (4, 7), (3, 5)][far];
            let seed = thing.seed;
            // The few faces of a distant one cannot follow every dent.
            let rough = [1.0, 0.8, 0.45][far];
            let shape = |unit: Vec3| {
                let lumps = rough * 0.30 * noise(seed, 2.2 * unit.x + 5.0, 2.2 * unit.z + 1.7 * unit.y)
                    + rough * 0.12 * noise(seed ^ 1, 5.0 * unit.x, 5.0 * unit.z + 4.0 * unit.y);
                let stretched =
                    thing.ahead * (1.2 * unit.x) + thing.aside() * (0.95 * unit.z) + Vec3::Y * (0.8 * unit.y);
                stretched * (thing.size * (1.0 + lumps))
            };
            parts.at(Layer::Stone).blob(
                thing.at + Vec3::Y * (0.18 * thing.size),
                rings,
                sides,
                shape,
                |position, normal| {
                    let green = mossy * (1.4 * normal.y - 0.2).clamp(0.0, 1.0);
                    tint(
                        STONE.lerp(moss, green),
                        light
                            * (0.45 + 0.35 * (position.y / thing.size + 0.4).clamp(0.0, 1.0) + 0.2 * normal.y.max(0.0)),
                    )
                },
            );
        }
        Kind::Log => {
            let middle = thing.at + Vec3::Y * (0.72 * thing.size);
            let cut = tint(bark * 0.9, 0.6 * light);
            log(parts, far, [middle - half, middle + half], thing.size, wood(0.9), cut);
            if far < 2 {
                // The rest of a branch, and what grows on old wood.
                let stub = middle + half * rng.range(-0.3, 0.5);
                let out = (Vec3::Y * 0.8 + thing.aside() * rng.range(-0.8, 0.8)).normalize();
                let rings = [
                    Ring {
                        center: stub,
                        radius: 0.4 * thing.size,
                        v: 0.0,
                    },
                    Ring {
                        center: stub + out * (2.4 * thing.size),
                        radius: 0.16 * thing.size,
                        v: 0.5,
                    },
                ];
                parts.at(Layer::Wood).tube(&rings, 5, 1.0, wood(0.85));
                for _ in 0..7 - 3 * far {
                    let foot = middle + half * rng.range(-0.95, 0.95) + Vec3::Y * (0.9 * thing.size);
                    let height = rng.range(0.2, 0.5);
                    pen.small_plant(foot, height, pen.light(1.0), &mut rng, parts.at(Layer::Foliage));
                }
            }
        }
        Kind::Stump => {
            let top = thing.at + Vec3::Y * thing.length;
            let ring = |height: f32, wide: f32| Ring {
                center: thing.at + Vec3::Y * height,
                radius: wide * thing.size,
                v: height / 2.5,
            };
            let rings = [
                ring(-0.4, 1.5),
                ring(0.12, 1.22),
                ring(0.5 * thing.length, 1.04),
                ring(thing.length, 1.0),
            ];
            let geometry = parts.at(Layer::Wood);
            geometry.tube(&rings, sides + 3, 3.0, |position, normal| {
                let low = 1.0 - ((position.y - thing.at.y) / thing.length).clamp(0.0, 1.0);
                tint(
                    bark.lerp(moss, 0.8 * mossy * low),
                    light * (0.6 + 0.3 * (1.0 - low) + 0.1 * normal.y),
                )
            });
            let cut = tint(CUT, 0.95 * light);
            cut_face(parts, far, top, Vec3::Y, thing.size, sides + 3, cut);
        }
        Kind::Pile => {
            for (index, at) in thing.logs().into_iter().enumerate() {
                let slip = half * (0.12 * rng.range(-1.0, 1.0));
                let ends = [thing.at + at - half + slip, thing.at + at + half + slip];
                let shade = 0.78 + 0.08 * (index / 2) as f32;
                log(
                    parts,
                    far,
                    ends,
                    thing.size,
                    wood(shade),
                    tint(CUT, light * rng.range(0.8, 1.0)),
                );
            }
            // Posts that hold it.
            if far < 2 {
                for (along, side) in [(-0.6, -1.0), (0.6, -1.0), (-0.6, 1.0), (0.6, 1.0)] {
                    let foot = thing.at + half * along + thing.aside() * (side * 3.2 * thing.size);
                    let post = straight(foot - Vec3::Y * 0.3, foot + Vec3::Y * 1.5, 0.08);
                    parts.at(Layer::Wood).tube(&post, 5, 1.0, wood(0.9));
                }
            }
        }
        Kind::Gear => wheel(pen, thing, [12, 10, 7][far], 0.16, 0.42, RUST, parts.at(Layer::Metal)),
        Kind::Blade => wheel(pen, thing, [22, 14, 9][far], 0.13, 0.14, STEEL, parts.at(Layer::Metal)),
        Kind::Engine => draw_engine(pen, thing, &mut rng, parts.at(Layer::Metal)),
        Kind::Pipe => {
            let middle = thing.at + Vec3::Y * (0.72 * thing.size);
            let geometry = parts.at(Layer::Metal);
            let rust = |shade: f32| {
                move |_: Vec3, normal: Vec3| {
                    tint(
                        RUST.lerp(moss, 0.4 * mossy * normal.y.max(0.0)),
                        shade * light * (0.75 + 0.25 * normal.y),
                    )
                }
            };
            geometry.tube(
                &straight(middle - half, middle + half, thing.size),
                sides + 2,
                2.0,
                rust(1.0),
            );
            for (at, out) in [(-0.92, 0.09), (0.92, 0.09), (0.0, 0.05)] {
                // Flanges.
                let at = middle + half * at;
                let axis = thing.ahead * 0.07;
                geometry.tube(
                    &straight(at - axis, at + axis, thing.size + out),
                    sides + 2,
                    2.0,
                    rust(0.8),
                );
                geometry.disc(
                    at - axis,
                    -thing.ahead,
                    thing.size + out,
                    sides + 2,
                    tint(RUST, 0.10 * light),
                );
                geometry.disc(
                    at + axis,
                    thing.ahead,
                    thing.size + out,
                    sides + 2,
                    tint(RUST, 0.10 * light),
                );
            }
        }
        Kind::Cocoon if far < 2 => {
            let seed = thing.seed;
            parts.at(Layer::Stone).blob(
                thing.at + Vec3::Y * (0.55 * thing.size),
                [7, 4][far],
                [9, 6][far],
                |unit| {
                    let wound = 1.0
                        + 0.07 * libm::sinf(9.0 * unit.y + 3.0 * unit.x)
                        + 0.12 * noise(seed, 3.0 * unit.x, 3.0 * unit.y);
                    unit * vec3(0.8, 1.35, 0.8) * (thing.size * wound)
                },
                |_, normal| tint(vec3(0.95, 0.95, 0.88), 0.5 + 0.3 * normal.y.max(0.0)),
            );
        }
        Kind::Mushroom if far < 2 => {
            let hat = [vec3(0.95, 0.50, 0.24), vec3(0.98, 0.84, 0.62), vec3(0.80, 0.32, 0.26)][rng.below(3)];
            for i in 0..[5, 3][far] {
                let foot = thing.at + rng.heading() * (0.35 * i as f32 * thing.size + 0.04);
                let size = thing.size * rng.range(0.45, 1.0);
                let top = foot + Vec3::Y * (1.2 * size);
                let geometry = parts.at(Layer::Stone);
                geometry.tube(&straight(foot, top, 0.18 * size), 5, 1.0, |_, _| {
                    tint(vec3(0.96, 0.92, 0.80), 0.7 * light)
                });
                geometry.blob(
                    top,
                    [6, 4][far],
                    [9, 6][far],
                    |unit| unit * vec3(1.0, if unit.y > 0.0 { 0.62 } else { 0.10 }, 1.0) * (0.72 * size),
                    |_, normal| tint(hat, light * (0.62 + 0.38 * normal.y)),
                );
            }
        }
        Kind::TreeFern => {
            // Straight and fibrous, thicker at its foot and where the old fronds have broken off.
            let top = thing.top();
            let ring = |share: f32, radius: f32| Ring {
                center: (thing.at - Vec3::Y * 0.3).lerp(top, share) + thing.aside() * (0.05 * libm::sinf(5.0 * share)),
                radius,
                v: 0.5 * thing.size * share,
            };
            let rings = [ring(0.0, 0.22), ring(0.25, 0.12), ring(0.75, 0.10), ring(1.0, 0.15)];
            parts.at(Layer::Wood).tube(&rings, sides.min(7), 1.0, wood(0.55));
        }
        _ => {}
    }
}

/// A cog wheel or a saw blade: how many teeth, how deep they are, and the hole, both as a share of the radius.
fn wheel(pen: &Pen, thing: &Thing, teeth: usize, depth: f32, hole: f32, color: Vec3, geometry: &mut Geometry) {
    let (middle, normal, up) = thing.wheel();
    let side = up.cross(normal);
    let is_saw = thing.kind == Kind::Blade;
    // Corners of one tooth: share of the way to the next one, and whether it is the tip.
    let corners: &[(f32, bool)] = if is_saw {
        &[(0.0, true), (0.12, false)]
    } else {
        &[(0.0, false), (0.14, true), (0.5, true), (0.64, false)]
    };
    let count = teeth * corners.len();
    let half = normal * (0.5 * thing.length);
    let light = pen.light(1.0);
    let (moss, mossy) = pen.moss();
    let shade = |height: f32| {
        tint(
            color.lerp(moss, 0.5 * mossy * (0.4 - height).clamp(0.0, 1.0)),
            light * (0.7 + 0.25 * height),
        )
    };
    let point = |index: usize| {
        let (share, is_tip) = corners[index % corners.len()];
        let angle = TAU * ((index / corners.len()) as f32 + share) / teeth as f32;
        let out = side * libm::cosf(angle) + up * libm::sinf(angle);
        (out, thing.size * if is_tip { 1.0 } else { 1.0 - depth })
    };
    for index in 0..count {
        let ((out, radius), (next, wide)) = (point(index), point((index + 1) % count));
        let (color, inner) = (shade(out.y), hole * thing.size);
        for face in [half, -half] {
            let [a, b, c, d] = [
                middle + out * inner,
                middle + out * radius,
                middle + next * wide,
                middle + next * inner,
            ]
            .map(|p| p + face);
            // The other face runs the other way round.
            let corners = if face == half { [a, b, c, d] } else { [d, c, b, a] };
            geometry.quad(corners, vec2(1.0, 1.0) * thing.size, color);
        }
        let rim = [
            middle + out * radius + half,
            middle + out * radius - half,
            middle + next * wide - half,
            middle + next * wide + half,
        ];
        geometry.quad(rim, vec2(1.0, thing.length), color);
        let bore = [
            middle + next * inner + half,
            middle + next * inner - half,
            middle + out * inner - half,
            middle + out * inner + half,
        ];
        geometry.quad(bore, vec2(1.0, thing.length), color);
    }
    if !is_saw {
        // Spokes and hub.
        for i in 0..2 {
            let angle = 0.3 + 0.5 * PI * i as f32;
            let out = side * libm::cosf(angle) + up * libm::sinf(angle);
            let wide = normal.cross(out);
            geometry.slab(
                middle,
                [out * (0.48 * thing.size), wide * (0.09 * thing.size), half * 0.6],
                |normal| shade(normal.y),
            );
        }
        geometry.tube(
            &straight(middle - half * 1.3, middle + half * 1.3, 0.16 * thing.size),
            8,
            1.0,
            |_, normal| shade(normal.y),
        );
        geometry.disc(middle - half * 1.3, -normal, 0.16 * thing.size, 8, shade(0.2));
        geometry.disc(middle + half * 1.3, normal, 0.16 * thing.size, 8, shade(0.2));
    }
}

/// The wreck of a machine that felled trees: two tracks, a hull, a cabin with empty windows, and an arm with a claw.
fn draw_engine(pen: &Pen, thing: &Thing, rng: &mut Rng, geometry: &mut Geometry) {
    let light = pen.light(1.5);
    let (moss, mossy) = pen.moss();
    let (x, z, y) = (thing.ahead, thing.aside(), Vec3::Y);
    let at = |ahead: f32, up: f32, aside: f32| thing.at + x * ahead + y * up + z * aside;
    let dirty = |color: Vec3, shade: f32| {
        move |normal: Vec3| {
            let green = 0.55 * mossy * (normal.y - 0.3).max(0.0);
            tint(color.lerp(moss, green), light * shade * (0.72 + 0.28 * normal.y))
        }
    };
    let long = 0.5 * thing.length;
    for side in [-1.0, 1.0] {
        // The track, seen from the side: a flat ring with round ends.
        let track = [
            (-1.0, 0.0),
            (-0.93, 0.36),
            (-0.74, 0.5),
            (0.74, 0.5),
            (0.93, 0.36),
            (1.0, 0.0),
            (0.88, -0.34),
            (0.66, -0.5),
            (-0.66, -0.5),
            (-0.88, -0.34),
        ];
        let outline = track.map(|(ahead, up)| at(ahead * long, 0.52 + up * 0.95, side * 1.15));
        extrude(geometry, &outline, z * 0.31, dirty(STEEL * 0.62, 0.8));
        if pen.far < 2 {
            for i in 0..4 {
                let hub = at(long * (-0.6 + 0.4 * i as f32), 0.42, side * 1.15);
                let out = z * (side * 0.35);
                geometry.disc(hub + out, z * side, 0.30, 8, tint(RUST, 0.75 * light));
            }
        }
    }
    let hull = dirty(PAINT.lerp(RUST, rng.range(0.15, 0.6)), 0.95);
    geometry.slab(at(0.25, 1.35, 0.0), [x * (long - 0.55), y * 0.48, z * 0.86], hull);
    geometry.slab(
        at(0.9, 1.95, 0.0),
        [x * (long - 1.35), y * 0.24, z * 0.72],
        dirty(RUST, 0.9),
    );
    // The cabin: floor, roof, four posts, and darkness behind the empty windows.
    let cabin = -0.24 * thing.length;
    geometry.slab(at(cabin, 2.05, 0.0), [x * 0.78, y * 0.28, z * 0.8], hull);
    geometry.slab(at(cabin, 3.12, 0.0), [x * 0.88, y * 0.07, z * 0.9], hull);
    geometry.slab(at(cabin, 2.7, 0.0), [x * 0.62, y * 0.4, z * 0.64], |_| {
        tint(STEEL, 0.10)
    });
    for (ahead, aside) in [(-0.72, -0.74), (0.72, -0.74), (0.72, 0.74), (-0.72, 0.74)] {
        geometry.slab(at(cabin + ahead, 2.7, aside), [x * 0.06, y * 0.42, z * 0.06], hull);
    }
    let pipe = straight(at(1.0, 2.1, -0.5), at(1.0, 3.3, -0.5), 0.09);
    geometry.tube(&pipe, 6, 1.0, |_, normal| dirty(RUST, 0.8)(normal));
    let [joint, tip] = thing.arm().map(|point| thing.at + point);
    let reach = tip - joint;
    let along = reach.normalize_or(x);
    let (side, up) = across(along);
    geometry.slab(joint.midpoint(tip), [reach * 0.5, side * 0.15, up * 0.2], hull);
    // Two claws at the end of the arm.
    for way in [-1.0, 1.0] {
        let knee = tip + Vec3::NEG_Y * 0.55 + x * (way * 0.42);
        let end = knee + Vec3::NEG_Y * 0.55 - x * (way * 0.28);
        for (from, to) in [(tip, knee), (knee, end)] {
            geometry.tube(&straight(from, to, 0.08), 5, 1.0, |_, normal| {
                dirty(STEEL, 0.75)(normal)
            });
        }
    }
}

/// A flat outline, given anticlockwise as seen against `half`, made as thick as twice `half`.
fn extrude(geometry: &mut Geometry, outline: &[Vec3], half: Vec3, color: impl Fn(Vec3) -> Tint) {
    let count = outline.len();
    let middle = outline.iter().sum::<Vec3>() / count as f32;
    for i in 0..count {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        let out = (b - a).cross(half).normalize_or(Vec3::Y);
        let out = if out.dot(a - middle) < 0.0 { -out } else { out };
        let mut corners = [a - half, b - half, b + half, a + half];
        if (corners[1] - corners[0]).cross(corners[3] - corners[0]).dot(out) < 0.0 {
            corners.reverse();
        }
        geometry.quad(corners, vec2(1.0, 0.6), color(out));
        for face in [half, -half] {
            let mut corners = [middle, a, b];
            if (a - middle).cross(b - middle).dot(face) < 0.0 {
                corners.swap(1, 2);
            }
            let normal = face.normalize_or(Vec3::Z);
            let [p, q, r] = corners.map(|at| {
                let uv = vec2(at.dot(Vec3::X + Vec3::Z), at.y) / 1.5;
                geometry.vertex(at + face, normal, uv, color(normal))
            });
            geometry.indices.extend([p, q, r]);
        }
    }
}

/// A web in a frame that is tied to two trunks. Its threads are as thin as hair, and the surface draws them as wide as a pixel (`stem` in
/// `graphics.ron`). No spider works with a ruler, and here and there a thread is torn.
fn draw_web(pen: &Pen, [middle, wide, tall]: [Vec3; 3], geometry: &mut Geometry) {
    const MOST: usize = 17;
    let (spokes, rings, thin) = [(MOST, 12, 0.002), (11, 5, 0.004)][pen.far.min(1)];
    let color = tint(vec3(0.96, 1.0, 0.98), 0.62);
    let mut rng = Rng::new(pen.forest.land.data.seed ^ u64::from(middle.x.to_bits()), "web");
    let turns: [f32; MOST] = std::array::from_fn(|spoke| TAU * (spoke as f32 + rng.range(-0.3, 0.3)) / spokes as f32);
    let point = |spoke: usize, share: f32| {
        let (sin, cos) = libm::sincosf(turns[spoke % spokes]);
        // The outer end reaches the frame between the trunks.
        let reach = 1.0 / cos.abs().max(sin.abs()).max(0.75);
        let sag = 0.08 * share * (1.0 - share) * tall.length();
        middle + wide * (cos * share * reach.min(1.25)) + tall * (sin * share * reach.min(1.2)) - Vec3::Y * sag
    };
    let mut thread = |from: Vec3, to: Vec3| {
        geometry.tube(&straight(from, to, thin), 3, 1.0, |_, _| color);
    };
    for spoke in 0..spokes {
        thread(middle, point(spoke, 1.0));
        thread(point(spoke, 1.0), point(spoke + 1, 1.0));
    }
    for ring in 0..rings {
        let share = (ring as f32 + 1.0 + rng.range(-0.2, 0.2)) / (rings as f32 + 0.8);
        for spoke in 0..spokes {
            if !rng.chance(0.12) {
                thread(point(spoke, share), point(spoke + 1, share));
            }
        }
    }
}

/// Foot, height and radius of the stones around an altar.
pub(crate) fn altar_stones(altar: Vec3) -> impl Iterator<Item = (Vec3, f32, f32)> {
    (0..6).map(move |i| {
        let angle = TAU * (i as f32 + 0.5) / 6.0;
        let offset = vec3(libm::cosf(angle), 0.0, libm::sinf(angle)) * 2.2;
        let height = [1.55, 1.05, 1.35, 0.95, 1.5, 1.15][i];
        (altar + offset, height, 0.26)
    })
}

/// How far the flagstones of an altar lie above the ground. Feet stand on the ground, so they must not sink into the stones.
const FLAGS: f32 = 0.018;

/// A ring of standing stones around a floor of flagstones that is level with the ground.
fn draw_altar(pen: &Pen, altar: Vec3, geometry: &mut Geometry) {
    let light = 0.55 + 0.45 * pen.light(2.0);
    let moss = Vec3::from(pen.look.moss.0);
    let far = pen.far.min(2);
    let shade = |color: Vec3, shade: f32| tint(color, shade * light);
    let mut rng = Rng::new(u64::from(altar.x.to_bits()), "flagstones");
    // Dark earth between them.
    let earth = altar + Vec3::Y * (0.4 * FLAGS);
    geometry.disc(
        earth,
        Vec3::Y,
        1.62,
        [24, 16, 8][far],
        shade(moss.lerp(STONE, 0.3), 0.34),
    );
    geometry.disc(
        altar + Vec3::Y * FLAGS,
        Vec3::Y,
        0.40,
        [14, 10, 6][far],
        shade(vec3(0.98, 0.90, 0.62), 0.95),
    );
    for (count, from, to) in [(7, 0.44, 0.94), (12, 0.98, 1.58)] {
        let start = rng.range(0.0, TAU);
        for i in 0..count {
            let gap = 0.022 / to;
            let turn = |share: f32| {
                let angle = start + TAU * (i as f32 + share) / count as f32;
                vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
            };
            let [a, b, c] = [gap, 0.5, 1.0 - gap].map(turn);
            let edge = to + rng.range(-0.07, 0.03);
            let place = |out: Vec3, away: f32| altar + out * away + Vec3::Y * FLAGS;
            let color = shade(STONE.lerp(moss, rng.range(0.0, 0.35)), rng.range(0.72, 1.0));
            let size = vec2(to - from, 0.5 * TAU * to / count as f32);
            geometry.quad(
                [place(b, from), place(b, edge), place(a, edge), place(a, from)],
                size,
                color,
            );
            geometry.quad(
                [place(c, from), place(c, edge), place(b, edge), place(b, from)],
                size,
                color,
            );
        }
    }
    for (index, (foot, height, radius)) in altar_stones(altar).enumerate() {
        let inward = (altar - foot).with_y(0.0).normalize_or(Vec3::X);
        let aside = vec3(inward.z, 0.0, -inward.x);
        let seed = pen.forest.land.data.seed ^ (index as u64 + 77);
        let (rings, sides) = [(8, 9), (5, 6), (4, 5)][pen.far.min(2)];
        geometry.blob(
            foot + Vec3::Y * (0.42 * height),
            rings,
            sides,
            |unit| {
                // A square block with worn edges.
                let square = unit / unit.abs().max_element().max(0.6);
                let worn = 1.0 + 0.12 * noise(seed, 3.0 * unit.x + 2.0 * unit.y, 3.0 * unit.z - unit.y);
                (aside * (square.x * radius * 1.05)
                    + inward * (square.z * radius * 0.7)
                    + Vec3::Y * (square.y * 0.6 * height))
                    * worn
            },
            |position, normal| {
                let low = (1.0 - (position.y + 0.42 * height) / height).clamp(0.0, 1.0);
                let green = 0.75 * low + 0.5 * (normal.y - 0.5).max(0.0);
                shade(STONE.lerp(moss, green.min(0.9)), 0.62 + 0.36 * (1.0 - low))
            },
        );
    }
}

/// A ring or a cone between two circles, seen from above or outside, and from below as well if there is a colour for it.
fn collar(
    geometry: &mut Geometry,
    low: (Vec3, f32),
    high: (Vec3, f32),
    sides: usize,
    color: Tint,
    below: Option<Tint>,
) {
    let out = |k: usize| {
        let angle = TAU * k as f32 / sides as f32;
        vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
    };
    let slant = vec2(low.1 - high.1, high.0.y - low.0.y);
    let slope = slant.length();
    for k in 0..sides {
        let [a, b] = [out(k), out(k + 1)];
        let corners = [
            low.0 + b * low.1,
            low.0 + a * low.1,
            high.0 + a * high.1,
            high.0 + b * high.1,
        ];
        let normals = [b, a, a, b].map(|out| (out * slant.y + Vec3::Y * slant.x).normalize_or(Vec3::Y));
        // The grain runs along the slope.
        let wide = TAU * low.1 / sides as f32 / 1.2;
        let uvs = [
            vec2(0.0, wide),
            vec2(0.0, 0.0),
            vec2(slope / 1.6, 0.0),
            vec2(slope / 1.6, wide),
        ];
        let [p, q, r, s] = [0, 1, 2, 3].map(|i| geometry.vertex(corners[i], normals[i], uvs[i], color));
        geometry.indices.extend([p, q, r, p, r, s]);
        if let Some(below) = below {
            let [p, q, r, s] = [0, 1, 2, 3].map(|i| geometry.vertex(corners[i], -normals[i], uvs[i], below));
            geometry.indices.extend([p, r, q, p, s, r]);
        }
    }
}

/// A round hut with a straw roof, windows full of light, and lanterns.
fn draw_hut(pen: &Pen, tree: &Tree, hut: &Hut, parts: &mut Parts) {
    let geometry = parts.at(Layer::Planks);
    let far = pen.far.min(2);
    let sides = [18, 12, 8][far];
    let light = 0.4 + 0.6 * pen.light(hut.floor.y - tree.foot.y);
    let shade = |color: Vec3, shade: f32| tint(color, shade * light);
    let (wood, straw) = (vec3(0.92, 0.74, 0.54), vec3(1.0, 0.88, 0.48));
    let at = |height: f32| hut.floor + Vec3::Y * height;
    let around = |angle: f32| vec3(libm::cosf(hut.turn + angle), 0.0, libm::sinf(hut.turn + angle));
    let porch = hut.radius + 0.6;
    // Floor, wall and a roof of two layers.
    collar(
        geometry,
        (at(0.0), porch),
        (at(0.02), 0.8 * tree.radius),
        sides,
        shade(wood, 0.9),
        Some(shade(wood, 0.4)),
    );
    collar(
        geometry,
        (at(-0.12), porch),
        (at(0.0), porch),
        sides,
        shade(wood, 0.7),
        None,
    );
    collar(
        geometry,
        // Exactly on the floor, which rises towards the tree: lower, a bright strip of the wall is seen below it, and higher, a slit above it.
        (at(0.02 * 0.6 / (porch - 0.8 * tree.radius)), hut.radius),
        (at(hut.height), hut.radius),
        sides,
        shade(wood, 0.78),
        None,
    );
    let (eaves, top) = (hut.height - 0.35, hut.height + Hut::ROOF);
    for (low, wide, high, narrow, tone) in [
        (eaves, porch + 0.15, 0.62 * eaves + 0.38 * top, 0.62 * porch, 0.86),
        (0.70 * eaves + 0.30 * top, 0.78 * porch, top, 0.75 * tree.radius, 1.0),
    ] {
        collar(
            geometry,
            (at(low), wide),
            (at(high), narrow),
            sides,
            shade(straw, tone),
            Some(shade(straw, 0.32)),
        );
    }
    // Struts.
    for i in 0..[7, 5, 4][far] {
        let out = around(TAU * (i as f32 + 0.5) / 7.0);
        let strut = straight(
            at(-1.7) + out * (0.95 * tree.radius),
            at(-0.1) + out * (0.85 * porch),
            0.09,
        );
        geometry.tube(&strut, 5, 1.0, |_, _| shade(wood, 0.5));
    }
    // A door and windows. What glows is as bright as a colour can be, on the brightest material.
    let glow = tint(vec3(1.0, 0.78, 0.30), 1.0);
    let door = shade(vec3(0.62, 0.42, 0.26), 0.7);
    for (angle, wide, low, high, layer) in [
        (0.0, 0.42, 0.05, 1.75, Layer::Planks),
        (1.35, 0.33, 0.85, 1.55, Layer::Stone),
        (2.75, 0.33, 0.85, 1.55, Layer::Stone),
        (4.15, 0.33, 0.85, 1.55, Layer::Stone),
        (5.2, 0.24, 0.95, 1.5, Layer::Stone),
    ] {
        let out = around(angle);
        let side = vec3(out.z, 0.0, -out.x);
        let middle = at(0.5 * (low + high)) + out * (hut.radius + 0.01);
        let tall = Vec3::Y * (0.5 * (high - low));
        parts.at(Layer::Planks).slab(
            middle,
            [side * (wide + 0.08), tall + Vec3::Y * 0.08, out * 0.05],
            |_| shade(wood, 0.5),
        );
        let pane = middle + out * 0.06;
        let corners = [
            pane - side * wide - tall,
            pane + side * wide - tall,
            pane + side * wide + tall,
            pane - side * wide + tall,
        ];
        let color = if layer == Layer::Stone { glow } else { door };
        parts.at(layer).quad(corners, vec2(0.2, 0.2), color);
    }
    if far < 2 {
        for angle in [0.55, 2.05, 3.45, 4.7] {
            let hook = at(eaves) + around(angle) * (porch + 0.05);
            let lamp = hook - Vec3::Y * 0.55;
            let rope = straight(lamp, hook, 0.015);
            parts.at(Layer::Planks).tube(&rope, 3, 1.0, |_, _| shade(wood, 0.4));
            parts.at(Layer::Stone).blob(
                lamp - Vec3::Y * 0.12,
                4,
                6,
                |unit| unit * vec3(0.13, 0.18, 0.13),
                |_, _| glow,
            );
        }
    }
}

/// Directions in which one leaves a platform: along its vines, and down its ladder.
fn exits(routes: &Routes, index: usize) -> impl Iterator<Item = Vec3> + Clone {
    let swings = routes.swings.iter().filter(move |swing| swing.stops.contains(&index));
    let ways = swings.map(move |swing| {
        if swing.stops[0] == index {
            swing.along
        } else {
            -swing.along
        }
    });
    let ladders = routes.ladders.iter().filter(move |ladder| ladder.stop == index);
    ways.chain(ladders.map(|ladder| ladder.out))
        .map(|way| vec3(way.x, 0.0, way.y))
}

/// The picture of planks: how many boards lie in it side by side, the place of the first joint as a share of its height, and how often the
/// surface shows it per unit of the texture coordinates (`coats.planks.repeat` in `graphics.ron`).
const PLANKS: (usize, f32, f32) = (13, 0.0391, 0.5);

/// Where the texture of a rope begins. Bark is dark close to 0, where a tree meets the ground.
const ROPE: f32 = 2.0;

/// Planks around a trunk on beams, closed from below, with ropes and here and there a railing. Where the ladder comes up there is a
/// hatch.
fn draw_platform(pen: &Pen, index: usize, parts: &mut Parts) {
    let routes = &pen.forest.routes;
    let stop = &routes.stops[index];
    let far = pen.far.min(2);
    let light = 0.35 + 0.65 * pen.light(stop.center.y - stop.foot.y);
    let mut rng = Rng::new(pen.forest.land.data.seed ^ index as u64, "platform");
    let geometry = parts.at(Layer::Planks);
    let around = |angle: f32| vec3(libm::cosf(angle), 0.0, libm::sinf(angle));
    let ladder = routes.ladders.iter().find(|ladder| ladder.stop == index);
    // Middle of the hatch: its direction, and how far away it is.
    let hatch = ladder.map(|ladder| {
        let away = (ladder.anchor - stop.center).with_y(0.0);
        (away.normalize_or(Vec3::X), away.length())
    });
    // Boards as wide as a tree gives them. They lie close together: the joints belong to the picture, where they blend with distance. As
    // gaps they would break up into dots. Near and far it is the same floor, only from very far away four boards are one piece.
    let count = 4 * libm::roundf(TAU * stop.radius / (4.0 * 0.40)) as usize;
    let wood = vec3(0.98, 0.86, 0.68);
    let inner = 0.88 * stop.trunk;
    let together = [1, 1, 4][far];
    for piece in 0..count / together {
        let boards: [_; 4] = std::array::from_fn(|board| {
            (board < together).then(|| {
                let (edge, tone) = (rng.range(-0.10, 0.16), rng.range(0.74, 1.06));
                (edge, tone, vec2(rng.unit(), rng.below(PLANKS.0) as f32))
            })
        });
        let share = 1.0 / together as f32;
        let mean = |value: fn(&(f32, f32, Vec2)) -> f32| boards.iter().flatten().map(value).sum::<f32>() * share;
        let (edge, tone) = (stop.radius + mean(|board| board.0), wood * mean(|board| board.1));
        let [start, end] = [piece, piece + 1].map(|i| around(TAU * (i * together) as f32 / count as f32));
        let middle = (start + end).normalize();
        let shade = |shade: f32| tint(tone, shade * light);
        let is_hatch =
            |(out, away): (Vec3, f32)| middle.dot(out) * away > 0.0 && middle.cross(out).length() * away < 0.46;
        let parts = match hatch {
            Some(hatch) if far < 2 && is_hatch(hatch) => [(inner, hatch.1 - 0.42), (hatch.1 + 0.42, edge)],
            _ => [(inner, edge), (0.0, 0.0)],
        };
        // Each one shows one board of the picture from joint to joint, and another one than its neighbours.
        let picture = boards[0].map_or(Vec2::ZERO, |board| board.2);
        let across = [picture.y, picture.y + together as f32].map(|i| (PLANKS.1 + i / PLANKS.0 as f32) / PLANKS.2);
        for (from, to) in parts {
            if to - from < 0.12 {
                continue;
            }
            let place = |way: Vec3, away: f32, down: f32| stop.center + way * away - Vec3::Y * down;
            // The grain runs outwards.
            let along = [from, to].map(|away| (picture.x + away / 3.6) / PLANKS.2);
            let texture = [vec2(along[0], across[0]), vec2(along[1], across[1])];
            let board = [
                place(end, from, 0.0),
                place(end, to, 0.0),
                place(start, to, 0.0),
                place(start, from, 0.0),
            ];
            geometry.picture(board, texture, shade(0.95));
            let end_face = [
                place(end, to, 0.06),
                place(start, to, 0.06),
                place(start, to, 0.0),
                place(end, to, 0.0),
            ];
            geometry.quad(end_face, vec2(0.3, 0.06), shade(0.8));
            if far < 2 {
                let below = [
                    place(start, from, 0.06),
                    place(start, to, 0.06),
                    place(end, to, 0.06),
                    place(end, from, 0.06),
                ];
                geometry.picture(below, texture, shade(if piece % 2 == 0 { 0.44 } else { 0.36 }));
            }
        }
    }
    let beam = |_: Vec3, normal: Vec3| tint(vec3(0.74, 0.62, 0.48), light * (0.6 + 0.12 * normal.y));
    if let Some((out, away)) = hatch.filter(|_| far < 2) {
        // The frame of the hatch. The boards lie on it: an edge above them would break up into dots.
        let side = vec3(-out.z, 0.0, out.x);
        let middle = stop.center + out * away - Vec3::Y * 0.07;
        let color = |_: Vec3| tint(wood, 0.62 * light);
        for way in [-1.0, 1.0] {
            geometry.slab(
                middle + side * (0.5 * way),
                [out * 0.5, Vec3::Y * 0.055, -side * 0.045],
                color,
            );
            geometry.slab(
                middle + out * (0.45 * way),
                [side * 0.5, Vec3::Y * 0.05, out * 0.045],
                color,
            );
        }
    }
    // Beams from the trunk to the edge.
    let beams = libm::roundf(2.0 * stop.radius).max(6.0) as usize;
    for i in 0..beams {
        let out = around(TAU * (i as f32 + 0.5) / beams as f32);
        let below = stop.center - Vec3::Y * 0.12;
        let strut = straight(
            below + out * (0.98 * stop.trunk) - Vec3::Y * 1.9,
            below + out * (0.84 * stop.radius),
            0.085,
        );
        geometry.tube(&strut, 5, 1.0, beam);
        if far < 2 {
            let joist = straight(
                below + out * (0.9 * stop.trunk),
                below + out * (0.97 * stop.radius),
                0.075,
            );
            geometry.tube(&joist, 4, 1.0, beam);
        }
    }
    // Brighter than the bark whose picture it wears, so that it stands out from the trunk.
    let hemp = |_: Vec3, normal: Vec3| tint(vec3(1.72, 1.46, 1.08), light * (0.72 + 0.28 * normal.y));
    if far < 2 {
        // Ropes that hold the beams: along the edge, and around the trunk on its bark. All ropes are made of what lianas are made of: its
        // fibres run along them, and in the distance they do not break up into dashes.
        let carrier = pen.cell.trees.iter().find(|tree| tree.foot.distance(stop.foot) < 1.0);
        let steps = [28, 14][far];
        for (is_edge, height, thick) in [(true, -0.12, 0.055), (false, 0.5, 0.05), (false, 0.62, 0.05)] {
            let height = stop.center.y + height;
            let place = |out: Vec3| match carrier {
                Some(tree) if !is_edge => tree.drawn_bark(height, out, pen.level) + out * 0.02,
                _ => (stop.center + out * (0.95 * stop.radius)).with_y(height),
            };
            let mut ring = [Ring {
                center: stop.center,
                radius: thick,
                v: 0.0,
            }; 29];
            for (i, ring) in ring.iter_mut().enumerate().take(steps + 1) {
                ring.center = place(around(TAU * i as f32 / steps as f32));
                ring.v = ROPE + 0.12 * i as f32;
            }
            parts.at(Layer::Wood).tube(&ring[..=steps], 5, 0.2, hemp);
        }
        // A railing where nobody leaves. It is only seen: who runs against it falls, as from the rest of the edge.
        const POSTS: usize = 14;
        let start = rng.range(0.0, TAU);
        let ways = exits(routes, index);
        let has_post = |i: usize| {
            let out = around(start + TAU * i as f32 / POSTS as f32);
            ways.clone().all(|way| way.dot(out) < 0.62).then_some(out)
        };
        for i in 0..POSTS {
            let Some(out) = has_post(i) else {
                continue;
            };
            let top = |out: Vec3| stop.center + out * (stop.radius + 0.01) + Vec3::Y * 0.92;
            let post = straight(top(out) - Vec3::Y * 1.05, top(out), 0.045);
            let planks = parts.at(Layer::Planks);
            planks.tube(&post, 5, 1.0, beam);
            planks.disc(top(out), Vec3::Y, 0.045, 5, tint(wood, 0.8 * light));
            if let Some(next) = has_post(i + 1) {
                for down in [0.07, 0.45] {
                    let [from, to] = [top(out), top(next)].map(|top| top - Vec3::Y * down);
                    let sag = from.midpoint(to) - Vec3::Y * 0.09;
                    let rope = [(from, 0.0), (sag, 0.2), (to, 0.4)].map(|(center, v)| Ring {
                        center,
                        radius: 0.02,
                        v: ROPE + v,
                    });
                    parts.at(Layer::Wood).tube(&rope, 4, 0.1, hemp);
                }
            }
        }
        // Life returns to the old wood.
        for _ in 0..6 {
            let angle = rng.range(0.0, TAU);
            let foot = stop.center + around(angle) * (0.98 * stop.trunk) - Vec3::Y * rng.range(0.0, 0.02);
            let height = rng.range(0.2, 0.45);
            pen.small_plant(foot, height, light, &mut rng, parts.at(Layer::Foliage));
        }
    }
    // What holds the ladder.
    if let Some(ladder) = ladder {
        let out = vec3(ladder.out.x, 0.0, ladder.out.y);
        let hook = [
            Ring {
                center: ladder.anchor
                    - out
                        * (Vec2::new(ladder.anchor.x - stop.center.x, ladder.anchor.z - stop.center.z).length()
                            - 0.5 * stop.trunk)
                    + Vec3::Y * 0.7,
                radius: 0.12,
                v: 0.0,
            },
            Ring {
                center: ladder.anchor + out * 0.12,
                radius: 0.07,
                v: 0.6,
            },
        ];
        parts.at(Layer::Planks).tube(&hook, 5, 1.0, beam);
    }
}

#[cfg(test)]
mod tests {
    use super::PLANKS;

    /// Every board of a platform shows one board of the picture from joint to joint, so it has to know how often the surface repeats it.
    #[test]
    fn the_boards_fit_the_picture_of_the_planks() {
        let graphics = include_str!("../../../assets/data/graphics.ron");
        let coat = graphics.split_once("planks: (repeat: ").unwrap().1;
        let repeat: f32 = coat.split_once(',').unwrap().0.parse().unwrap();
        assert_eq!(
            repeat, PLANKS.2,
            "`PLANKS` has to follow `coats.planks.repeat` of graphics.ron"
        );
    }
}
