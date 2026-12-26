//! What the lords wear as long as they have no bodies of their own in `kinds`: the body of somebody smaller in their size, painted anew and with
//! more on it. It is made out of the file of that body while the game is loading. They move like him, but more slowly, as heavy things do.

use std::collections::BTreeMap;

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use ts_ai::{Attack, Form, LANDS, Mood, species};
use ts_contracts::Loading;
use ts_core::{EnemyKind, Rng};

use crate::body::{Baked, Coming, fetch};
use crate::kinds::{self, BODIES, Ready};
use crate::noise::{layers, step};
use crate::rig::{Model, Motion, Now, Signs};
use crate::shape::{Hold, Look, Point, Ring, Shape};

/// Name of this part on the loading screen, and seconds after which nobody waits for it any longer.
const PART: &str = "lords";
const QUIET: f32 = 60.0;
/// The others go first. If one of them does not come, the lords wait for him for so many seconds.
const POLITE: f32 = 1.5;

/// Who lends his body to a lord, how often the painted surface repeats per metre of it, and what becomes of it.
struct Guise {
    lord: EnemyKind,
    wears: EnemyKind,
    grain: f32,
    dress: fn(&mut Stuff),
}

const GUISES: [Guise; 3] = [
    Guise {
        lord: EnemyKind::Mapinguari,
        wears: EnemyKind::TrollDiFango,
        grain: 3.0,
        dress: beast,
    },
    Guise {
        lord: EnemyKind::ColossoDisboscatore,
        wears: EnemyKind::SentinellaTrivella,
        grain: 2.6,
        dress: harvester,
    },
    Guise {
        lord: EnemyKind::ReDellaFangaia,
        wears: EnemyKind::TrollDiFango,
        grain: 1.8,
        dress: king,
    },
];

impl Guise {
    /// How many times larger he is than the owner of the body.
    fn size(&self) -> f32 {
        species(self.lord).height / species(self.wears).height
    }
}

/// A body whose points can be changed.
#[derive(Clone)]
struct Stuff {
    shape: Shape,
    bind: Vec<Transform>,
    missile: Option<Shape>,
    splash: Option<Shape>,
}

/// The bodies that are on their way or waiting to be put on.
#[derive(Resource)]
struct Wardrobe {
    files: Vec<(EnemyKind, Coming)>,
    due: Vec<(&'static Guise, Stuff)>,
    seconds: f32,
    /// How many of the others are dressed, and for how long nobody has been added.
    others: (usize, f32),
}

pub fn build(app: &mut App) {
    let mut wanted: Vec<EnemyKind> = guises().map(|guise| guise.wears).collect();
    wanted.sort();
    wanted.dedup();
    if wanted.is_empty() {
        return;
    }
    let server = app.world().resource::<AssetServer>();
    let files = wanted.iter().map(|kind| (*kind, fetch(server, *kind))).collect();
    if let Some(mut loading) = app.world_mut().get_resource_mut::<Loading>() {
        loading.report(PART, 0.0);
    }
    app.insert_resource(Wardrobe {
        files,
        due: Vec::new(),
        seconds: 0.0,
        others: (0, 0.0),
    })
    .add_systems(Update, dress.run_if(resource_exists::<Wardrobe>));
}

/// Whoever has a body of his own needs none.
fn guises() -> impl Iterator<Item = &'static Guise> {
    GUISES
        .iter()
        .filter(|guise| BODIES.contains(&guise.wears) && !BODIES.contains(&guise.lord))
}

/// Dresses one lord per frame as soon as his body is there.
fn dress(world: &mut World) {
    let delta = world.resource::<Time>().delta_secs();
    let is_over = world.resource_scope(|world, mut wardrobe: Mut<Wardrobe>| {
        let Wardrobe {
            files,
            due,
            seconds,
            others,
        } = &mut *wardrobe;
        *seconds += delta;
        files.retain_mut(|(kind, file)| {
            let Some(body) = check_ready(file) else {
                return true;
            };
            match body.map(|body| Stuff::new(&body)) {
                Ok(Some(stuff)) => {
                    let theirs = guises().filter(|guise| guise.wears == *kind);
                    due.extend(theirs.map(|guise| (guise, stuff.clone())));
                }
                Ok(None) => error!("no lord can wear the body of {kind:?}"),
                Err(why) => error!("no lord in the body of {kind:?}: {why}"),
            }
            false
        });
        let ready = &world.resource::<Ready>().0;
        let here = ready.iter().filter(|kind| BODIES.contains(kind)).count();
        *others = if others.0 == here {
            (here, others.1 + delta)
        } else {
            (here, 0.0)
        };
        let is_turn = here == BODIES.len() || others.1 > POLITE;
        let is_ready = |wears: &EnemyKind| ready.contains(wears) || others.1 > POLITE;
        let next = due.iter().position(|(guise, _)| is_turn && is_ready(&guise.wears));
        if let Some((guise, mut stuff)) = next.map(|next| due.swap_remove(next)) {
            (guise.dress)(&mut stuff);
            let model = Model {
                shape: stuff.shape,
                grain: guise.grain,
                bind: stuff.bind,
                missile: stuff.missile,
                splash: stuff.splash,
            };
            let triangles = model.shape.triangles.len();
            match crate::try_on(world, guise.lord, &model, || Box::new(Giant::new(guise))) {
                Ok(()) => debug!("{:?} has {triangles} triangles", guise.lord),
                Err(why) => error!("no {:?} in this game: {why}", guise.lord),
            }
        }
        let share = 1.0 - (files.len() + due.len()) as f32 / GUISES.len() as f32;
        let is_over = files.is_empty() && due.is_empty();
        if let Some(mut loading) = world.get_resource_mut::<Loading>() {
            loading.report(PART, if *seconds > QUIET { 1.0 } else { share.clamp(0.0, 1.0) });
        }
        is_over
    });
    if is_over {
        world.remove_resource::<Wardrobe>();
    }
}

impl Stuff {
    fn new(body: &Baked) -> Option<Self> {
        let thing = |mesh: &Option<Mesh>| mesh.as_ref().and_then(read);
        Some(Self {
            shape: read(&body.mesh)?,
            bind: body.bind.clone(),
            missile: thing(&body.missile),
            splash: thing(&body.splash),
        })
    }
}

/// The way back from `shape::mesh`.
fn read(mesh: &Mesh) -> Option<Shape> {
    use VertexAttributeValues::{Float32x2, Float32x3, Float32x4, Uint16x4};
    let Some(Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION.id) else {
        return None;
    };
    let Some(Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL.id) else {
        return None;
    };
    let Some(Float32x4(tints)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR.id) else {
        return None;
    };
    let Some(Float32x2(finishes)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1.id) else {
        return None;
    };
    // What is thrown has no bones.
    let holds = match (
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX.id),
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT.id),
    ) {
        (Some(Uint16x4(bones)), Some(Float32x4(shares))) => Some((bones, shares)),
        _ => None,
    };
    let points = (0..places.len()).map(|i| Point {
        at: places[i].into(),
        normal: normals[i].into(),
        look: crate::skin::look(Vec4::from(tints[i]).truncate(), finishes[i].into()),
        hold: holds.map_or(Hold::by(0), |(bones, shares)| Hold {
            bones: bones[i],
            shares: shares[i],
        }),
    });
    let corners: Vec<u32> = mesh.indices()?.iter().map(|corner| corner as u32).collect();
    Some(Shape {
        points: points.collect(),
        triangles: corners.as_chunks().0.to_vec(),
    })
}

/// Leaves only the body itself with its claws and teeth: takes off everything that shines, belts and mushrooms, which are redder than skin,
/// and small stuff such as strands of moss.
fn strip(shape: &mut Shape) {
    // Points at the same place belong together, also where the painted surface has a seam.
    let mut same = BTreeMap::new();
    let places = shape.points.iter().enumerate();
    let mut leader: Vec<usize> = places
        .map(|(index, point)| {
            let place = (point.at * 8_000.0).round().as_ivec3();
            *same.entry(place.to_array()).or_insert(index)
        })
        .collect();
    fn find(leader: &mut [usize], mut of: usize) -> usize {
        while leader[of] != of {
            leader[of] = leader[leader[of]];
            of = leader[of];
        }
        of
    }
    for corners in &shape.triangles {
        let [a, b, c] = corners.map(|corner| find(&mut leader, corner as usize));
        let low = a.min(b).min(c);
        (leader[a], leader[b], leader[c]) = (low, low, low);
    }
    // How many triangles a part has, the sum of its colours, and its brightest point.
    let mut parts = vec![(0, Vec3::ZERO, 0.0_f32); shape.points.len()];
    let part = |leader: &mut [usize], corners: &[u32; 3]| find(leader, corners[0] as usize);
    for corners in &shape.triangles {
        let look = shape.points[corners[0] as usize].look;
        let (count, tint, glow) = &mut parts[part(&mut leader, corners)];
        (*count, *tint, *glow) = (*count + 1, *tint + look.tint, glow.max(look.glow));
    }
    shape.triangles.retain(|corners| {
        let (count, tint, glow) = parts[part(&mut leader, corners)];
        count >= 20 && glow <= 0.0 && tint.x < 1.8 * tint.y
    });
    // Points that nobody needs do not get into the mesh.
}

/// The point of the surface that one sees from the front at this place across and up.
fn front(shape: &Shape, x: f32, y: f32) -> Point {
    let near = |point: &&Point| (point.at.x - x).abs() < 0.06 && (point.at.y - y).abs() < 0.06;
    let used = shape
        .triangles
        .iter()
        .flatten()
        .map(|corner| &shape.points[*corner as usize]);
    let first = used.filter(near).min_by(|a, b| a.at.z.total_cmp(&b.at.z));
    first.copied().unwrap_or(Point {
        at: vec3(x, y, -0.4),
        normal: Vec3::NEG_Z,
        look: Look::new([80; 3], 0.9, 0.0),
        hold: Hold::by(1),
    })
}

/// Lowest and highest corner of what this bone holds.
fn bounds(shape: &Shape, bone: usize) -> (Vec3, Vec3) {
    let held = shape
        .points
        .iter()
        .filter(|point| usize::from(point.hold.bones[0]) == bone && point.hold.shares[0] > 0.9);
    held.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| {
        (low.min(point.at), high.max(point.at))
    })
}

/// A strand of fur or moss.
struct Strand {
    /// From its root to its tip.
    along: Vec3,
    width: f32,
    root: Look,
    tip: Look,
}

/// Lays strands over a surface, one on so many square metres. `strand` says what grows at a point, if anything does.
fn grow(shape: &mut Shape, rng: &mut Rng, room: f32, strand: impl Fn(&Point, &mut Rng) -> Option<Strand>) {
    let mut left = 0.5 * room;
    for corners in shape.triangles.clone() {
        let [a, b, c] = corners.map(|corner| shape.points[corner as usize]);
        left -= 0.5 * (b.at - a.at).cross(c.at - a.at).length();
        while left < 0.0 {
            left += room;
            let (mut one, mut other) = (rng.unit(), rng.unit());
            if one + other > 1.0 {
                (one, other) = (1.0 - one, 1.0 - other);
            }
            let at = a.at + (b.at - a.at) * one + (c.at - a.at) * other;
            let normal =
                (a.normal + (b.normal - a.normal) * one + (c.normal - a.normal) * other).normalize_or(a.normal);
            let Some(Strand {
                along,
                width,
                root,
                tip,
            }) = strand(&Point { at, normal, ..a }, rng)
            else {
                continue;
            };
            let across = normal.cross(along).normalize_or(Vec3::X);
            let mut corner = |at: Vec3, normal: Vec3, look: Look| {
                shape.point(Point {
                    at,
                    normal: normal.normalize_or(Vec3::Y),
                    look,
                    hold: a.hold,
                })
            };
            let sink = -0.015 * normal;
            let out = normal + 0.35 * Vec3::Y;
            let ridge = corner(at + normal * (0.8 * width) + along * 0.3, out, root.mix(tip, 0.4));
            let end = corner(at + along, out, tip);
            let ends = [-1.0, 1.0].map(|side| corner(at + sink + across * (side * width), out + across * side, root));
            // From below one sees its dark side.
            let under = [
                (sink - across * width, root),
                (sink + across * width, root),
                (along, tip.shaded(0.5)),
            ]
            .map(|(place, look)| corner(at + place, -normal, look.shaded(0.6)));
            shape.triangle([ends[0], ridge, end]);
            shape.triangle([ridge, ends[1], end]);
            shape.triangle(under);
        }
    }
}

/// A lump of tubes along some places, as thick as each of them says.
fn branch(shape: &mut Shape, places: &[(Vec3, f32)], sides: u32, hold: Hold, look: impl Fn(Vec3, Vec3, f32) -> Look) {
    let rings: Vec<Ring> = places
        .iter()
        .map(|(at, radius)| Ring {
            at: *at,
            radius: *radius,
            hold,
        })
        .collect();
    shape.tube(&rings, sides, look);
}

fn bark(at: Vec3) -> Look {
    let look = Look::new([74, 52, 34], 0.95, 0.0);
    look.shaded(0.75 + 0.5 * layers(at * vec3(9.0, 3.0, 9.0), 2))
}

/// The troll's bones, as this part needs them.
const HEAD: usize = 3;
const HANDS: [usize; 2] = [7, 11];
const FINGERS: [usize; 2] = [8, 12];
const MUD: usize = 19;

/// Mapinguari: red-brown fur in shags, one eye, claws, and a mouth with teeth in his belly.
fn beast(stuff: &mut Stuff) {
    let mut rng = Rng::new(7, "fur");
    // A trunk instead of the mud in his hand.
    let hand = stuff.bind.get(MUD).map_or(Vec3::ZERO, |bone| bone.translation);
    let shape = &mut stuff.shape;
    strip(shape);
    let skin = Look::new([92, 58, 44], 0.8, 0.0);
    for point in &mut shape.points {
        // Teeth stay as they are.
        if point.look.tint.x < 0.25 {
            point.look = skin.shaded(0.55 + 0.45 * layers(point.at * 6.0, 3));
        }
    }
    let bare = shape.clone();
    let mouth = vec3(0.0, 1.27, 0.0);
    let half = vec2(0.31, 0.17);
    let eye = front(&bare, 0.0, 2.33).at;
    let across = |at: Vec3, edge: f32| (at - mouth).xy().length() < edge || ((at - mouth).xy() / half).length() < 1.25;
    let [root, tip] = [Look::new([46, 22, 14], 0.95, 0.0), Look::new([150, 78, 38], 0.9, 0.0)];
    grow(shape, &mut rng, 0.0050, |point, rng| {
        let Point { at, normal, hold, .. } = *point;
        let bone = usize::from(hold.bones[0]);
        let is_face = bone == HEAD && normal.z < -0.35 && at.y < 2.42 || bone == 4;
        let is_bare = FINGERS.contains(&bone) || at.y < 0.16 || (normal.z < 0.0 && at.z < -0.2 && across(at, 0.0));
        if is_face || is_bare {
            return None;
        }
        // Longest on the shoulders, the back and the forearms.
        let mane = step(1.6, 2.1, at.y) * step(-0.3, 0.2, at.z) + 0.6 * step(0.7, 1.1, at.x.abs());
        let length = rng.range(0.15, 0.24) * (1.0 + 0.9 * mane.min(1.2));
        let fall = Vec3::NEG_Y + normal * rng.range(0.35, 0.6) + vec3(rng.range(-0.2, 0.2), 0.0, rng.range(-0.2, 0.2));
        let shade = 0.65 + 0.6 * layers(at * 2.3, 2) + rng.range(-0.1, 0.15);
        Some(Strand {
            along: fall.normalize_or(Vec3::NEG_Y) * length,
            width: rng.range(0.045, 0.07),
            root: root.shaded(shade),
            tip: tip.shaded(shade),
        })
    });
    // The mouth: a hot throat, lips, and teeth from above and from below.
    let hold = front(&bare, mouth.x, mouth.y).hold;
    let on = |turn: f32, share: f32| {
        let (x, y) = (
            mouth.x + half.x * share * turn.cos(),
            mouth.y + half.y * share * turn.sin(),
        );
        front(&bare, x, y).at.with_x(x).with_y(y)
    };
    const PARTS: usize = 22;
    let turn = |index: usize| index as f32 / PARTS as f32 * std::f32::consts::TAU;
    let depth = (0..PARTS).map(|index| on(turn(index), 0.9).z).fold(f32::MAX, f32::min) - 0.02;
    let inside = |share: f32| Look::glowing([255, 170, 90], 0.75 - 0.6 * share);
    let point = |at: Vec3, look: Look| Point {
        at,
        normal: Vec3::NEG_Z,
        look,
        hold,
    };
    let center = shape.point(point(mouth.with_z(depth), inside(0.0)));
    let rows = [0.55, 1.0].map(|share| {
        let row: Vec<u32> = (0..PARTS)
            .map(|index| {
                let at = on(turn(index), share);
                let z = if share < 1.0 { depth } else { at.z.min(depth + 0.05) };
                shape.point(point(at.with_z(z), inside(share)))
            })
            .collect();
        row
    });
    for index in 0..PARTS {
        let next = (index + 1) % PARTS;
        shape.triangle([center, rows[0][index], rows[0][next]]);
        shape.quad([rows[0][index], rows[0][next], rows[1][next], rows[1][index]]);
    }
    let lips = Look::new([104, 34, 30], 0.35, 0.0);
    let ring: Vec<(Vec3, f32)> = (0..=PARTS)
        .map(|index| {
            let at = on(turn(index), 1.04);
            (at.with_z(at.z.min(depth + 0.05) - 0.01), 0.042)
        })
        .collect();
    branch(shape, &ring, 6, hold, |at, _, _| {
        lips.shaded(0.7 + 0.5 * layers(at * 14.0, 2))
    });
    let bone = Look::new([226, 212, 176], 0.4, 0.0);
    for (side, count) in [(1.0_f32, 9_usize), (-1.0, 8)] {
        for index in 0..count {
            let share = (index as f32 + 0.5) / count as f32;
            let angle = side * std::f32::consts::PI * (0.06 + 0.88 * share);
            let from = on(angle, 0.98);
            let from = from.with_z(from.z.min(depth + 0.03) - 0.03);
            let length = 0.13 + 0.07 * (index % 3 == 1) as u8 as f32;
            let to = from + vec3(-0.12 * (from.x - mouth.x), -side * length, -0.035);
            shape.horn(from, to, 0.030, vec3(0.0, 0.0, -0.02), 5, bone, hold);
        }
    }
    // One eye, as large as a fist.
    let head = Hold::by(HEAD);
    let eye = eye.with_x(0.0) + vec3(0.0, 0.0, 0.05);
    shape.ball(eye, 0.125, 16, head, |out| {
        if out.z < -0.93 && out.x.abs() < 0.16 {
            Look::new([8, 4, 3], 0.1, 0.0)
        } else if out.z < -0.55 {
            Look::glowing([255, 190, 60], 0.95)
        } else {
            Look::new([190, 140, 110], 0.3, 0.0)
        }
    });
    let lid: Vec<(Vec3, f32)> = (0..=10)
        .map(|index| {
            let angle = std::f32::consts::PI * (0.02 + 0.96 * index as f32 / 10.0);
            (
                eye + vec3(0.150 * angle.cos(), 0.085 * angle.sin() + 0.035, -0.075),
                0.048,
            )
        })
        .collect();
    branch(shape, &lid, 6, head, |_, _, _| skin.shaded(0.45));
    // Claws like sickles.
    let horn = Look::new([40, 32, 28], 0.3, 0.0);
    for bone in FINGERS {
        let Some(bind) = stuff.bind.get(bone) else {
            continue;
        };
        for x in [-0.10, -0.035, 0.035, 0.10] {
            let (from, to) = (*bind * vec3(x, 0.10, 0.02), *bind * vec3(1.5 * x, 0.48, 0.15));
            shape.horn(
                from,
                to,
                0.034,
                bind.rotation * vec3(0.0, 0.05, -0.08),
                6,
                horn,
                Hold::by(bone),
            );
        }
    }
    let mut trunk = Shape::default();
    let half = vec3(0.35, 2.1, 0.2);
    branch(
        &mut trunk,
        &[(-half, 0.50), (-0.3 * half, 0.44), (0.4 * half, 0.42), (half, 0.36)],
        10,
        Hold::by(0),
        |at, out, _| {
            if out.y.abs() > 0.7 {
                Look::new([196, 158, 104], 0.8, 0.0)
            } else {
                bark(at)
            }
        },
    );
    shape.add(&trunk, hand, 0.26, Hold::by(MUD));
    stuff.missile = Some(trunk);
    // What is left of it on the ground are splinters of bark.
    let mut litter = Shape::default();
    for index in 0..9 {
        let turn = Quat::from_rotation_y(index as f32 * 2.4);
        let at = turn * Vec3::X * (0.25 + 0.07 * index as f32);
        litter.horn(
            at,
            at + turn * vec3(0.3, 0.5, 0.45),
            0.11,
            Vec3::ZERO,
            4,
            bark(at),
            Hold::by(0),
        );
    }
    stuff.splash = Some(litter);
}

/// Re della Fangaia: wet mud and moss, a crown of roots with shining fungi, shelves of them on his shoulders, and a trunk as his club.
fn king(stuff: &mut Stuff) {
    let mut rng = Rng::new(11, "crown");
    let shape = &mut stuff.shape;
    let bare = shape.clone();
    let moss = Look::new([66, 88, 34], 0.95, 0.0);
    for point in &mut shape.points {
        let Point { at, normal, look, .. } = *point;
        if look.glow > 0.0 || look.tint.element_sum() > 1.1 {
            continue;
        }
        // Mud runs down over him and shines, and moss lies on everything that looks up.
        let runs = step(0.05, 0.35, layers(at * vec3(9.0, 1.3, 9.0), 2));
        let mud = Look::new([58, 42, 28], 0.22, 0.0).mix(look.shaded(0.62), runs);
        let green = step(0.25, 0.75, normal.y + 0.5 * layers(at * 5.0, 2)) * step(1.0, 1.7, at.y);
        point.look = mud.mix(moss.shaded(0.8 + 0.5 * layers(at * 8.0, 2)), 0.9 * green);
    }
    // Beards of moss and thin roots hang from his chin, arms and belt.
    grow(shape, &mut rng, 0.016, |point, rng| {
        let Point { at, normal, look, hold } = *point;
        let bone = usize::from(hold.bones[0]);
        let is_beard = bone == 4 && normal.y < 0.3;
        let hangs = normal.y < 0.35 && at.y > 0.75 && !HANDS.contains(&bone) && !FINGERS.contains(&bone);
        let is_face = bone == HEAD && normal.z < -0.2;
        if look.glow > 0.0 || is_face || !(is_beard || hangs && rng.chance(0.75)) {
            return None;
        }
        // He raises his arms, and long strands would stand up on them like thorns.
        let is_arm = (5..=12).contains(&bone);
        if is_arm && rng.chance(0.6) {
            return None;
        }
        let length = match (is_beard, is_arm) {
            (true, _) => rng.range(0.25, 0.5),
            (_, true) => rng.range(0.07, 0.16),
            _ => rng.range(0.14, 0.36),
        };
        let tint = if rng.chance(0.6) { [84, 104, 40] } else { [82, 62, 40] };
        let look = Look::new(tint, 0.9, 0.0).shaded(rng.range(0.6, 1.1));
        Some(Strand {
            along: (Vec3::NEG_Y + normal * 0.22).normalize_or(Vec3::NEG_Y) * length,
            width: rng.range(0.022, 0.045),
            root: look.shaded(0.6),
            tip: look,
        })
    });
    let head = Hold::by(HEAD);
    let top = bare
        .points
        .iter()
        .filter(|point| usize::from(point.hold.bones[0]) == HEAD);
    let (low, high) = top.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| {
        (low.min(point.at), high.max(point.at))
    });
    let middle = vec3(0.0, high.y - 0.09, 0.45 * low.z + 0.55 * high.z);
    let round = |turn: f32, reach: f32| vec3(reach * turn.cos(), 0.0, 1.1 * reach * turn.sin());
    // A wreath of twisted roots, and a tall spike out of every knot.
    for (shift, thick) in [(0.0, 0.052), (2.1, 0.040)] {
        let wreath: Vec<(Vec3, f32)> = (0..=16)
            .map(|index| {
                let turn = index as f32 / 16.0 * std::f32::consts::TAU;
                let wave = (3.0 * turn + shift).sin();
                (
                    middle + round(turn, 0.255 + 0.02 * wave) + Vec3::Y * (0.035 * (3.0 * turn + shift).cos()),
                    thick,
                )
            })
            .collect();
        branch(shape, &wreath, 7, head, |at, _, _| bark(at));
    }
    const SPIKES: usize = 11;
    for index in 0..SPIKES {
        let turn = (index as f32 + 0.5) / SPIKES as f32 * std::f32::consts::TAU;
        // The tallest one stands over his brow.
        let tall = if index % 2 == 0 { 0.44 } else { 0.27 } + 0.10 * (0.5 - 0.5 * turn.sin());
        let from = middle + round(turn, 0.25);
        let to = middle + round(turn + 0.12, 0.40) + Vec3::Y * tall;
        let look = bark(from).mix(Look::new([176, 150, 104], 0.8, 0.0), 0.25);
        shape.horn(from, to, 0.052, round(turn, 0.09) - Vec3::Y * 0.02, 6, look, head);
        if index % 2 == 0 {
            let knot = from.lerp(to, 0.45) + round(turn, 0.08);
            shape.horn(
                knot,
                knot + round(turn + 1.3, 0.13) + Vec3::Y * 0.13,
                0.026,
                Vec3::ZERO,
                5,
                look,
                head,
            );
        } else {
            let gem = from + round(turn, 0.035) + Vec3::Y * 0.02;
            shape.ball(gem, 0.042, 8, head, |_| Look::glowing([255, 210, 110], 0.7));
        }
    }
    // Shelf fungi on shoulders and back.
    let cap = Look::new([170, 92, 40], 0.7, 0.0);
    let rim = Look::new([226, 200, 150], 0.7, 0.0);
    let mut placed: Vec<Vec3> = Vec::new();
    for _ in 0..4_000 {
        let point = bare.points[rng.below(bare.points.len())];
        let bone = usize::from(point.hold.bones[0]);
        let is_good = (bone == 2 || bone == 5 || bone == 9)
            && point.at.y > 1.45
            && point.normal.z > -0.35
            && (-0.1..0.75).contains(&point.normal.y)
            && point.look.tint.element_sum() < 0.6
            && placed.iter().all(|other| other.distance(point.at) > 0.27);
        if !is_good {
            continue;
        }
        placed.push(point.at);
        let out = point.normal.with_y(0.0).normalize_or(Vec3::Z);
        let size = rng.range(0.13, 0.23);
        let place = Transform::from_translation(point.at + out * (0.25 * size))
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * 0.18).normalize()));
        let outline = [
            vec2(-0.30, 0.10),
            vec2(-0.02, 0.96),
            vec2(0.06, 1.0),
            vec2(0.20, 0.72),
            vec2(0.27, 0.02),
        ];
        let outline = outline.map(|at| at * size);
        shape.lathe(place, &outline, 14, point.hold, |at| {
            let at = place.to_matrix().inverse().transform_point3(at) / size;
            let bands = 0.5 + 0.5 * (at.xz().length() * 17.0).sin();
            if at.y < 0.0 || at.xz().length() > 0.93 {
                rim
            } else {
                cap.shaded(0.65 + 0.5 * bands)
            }
        });
        if placed.len() == 9 {
            break;
        }
    }
    // His club: half a trunk with the stumps of its branches.
    if let Some(bind) = stuff.bind.get(HANDS[0]).copied() {
        let hold = Hold::by(HANDS[0]);
        let along = |far: f32| bind * (GRIP + CLUB * far);
        let club = [
            (-0.24, 0.055),
            (0.0, 0.062),
            (0.35, 0.085),
            (0.75, 0.135),
            (1.02, 0.165),
            (1.14, 0.12),
        ];
        let club = club.map(|(far, radius)| (along(far), radius));
        branch(shape, &club, 10, hold, |at, out, share| {
            let green = step(0.3, 0.8, out.y + 0.6 * layers(at * 7.0, 2)) * step(0.35, 0.7, share);
            bark(at).mix(moss, 0.8 * green)
        });
        for index in 0..9 {
            let share = 0.62 + 0.055 * index as f32;
            let turn = Quat::from_axis_angle(CLUB, index as f32 * 2.4);
            let out = bind.rotation * (turn * CLUB.any_orthonormal_vector());
            let from = along(share) + out * 0.10;
            shape.horn(
                from,
                from + out * 0.17,
                0.040,
                Vec3::ZERO,
                5,
                bark(from).shaded(1.3),
                hold,
            );
        }
    }
}

/// Where his club lies in the hand of the king, in the space of that bone, and where it points to.
const GRIP: Vec3 = vec3(0.0, 0.17, 0.09);
const CLUB: Vec3 = vec3(0.0, 0.707, 0.707);

/// Colosso Disboscatore: rust, a saw around his drill, tusks to push trunks over, a row of lamps, and trunks chained to his back.
fn harvester(stuff: &mut Stuff) {
    const HULL: usize = 1;
    const BIT: usize = 5;
    let shape = &mut stuff.shape;
    let [rust, dark, moss] = [
        Look::new([116, 48, 24], 0.95, 0.1),
        Look::new([44, 42, 42], 0.7, 0.5),
        Look::new([62, 78, 34], 0.95, 0.0),
    ];
    for point in &mut shape.points {
        let Point { at, normal, look, .. } = *point;
        if look.glow > 0.0 {
            continue;
        }
        let eaten = step(-0.15, 0.30, layers(at * 5.0, 3));
        let is_painted = look.tint.x > 3.0 * look.tint.z && look.tint.x > 0.12;
        let base = if is_painted {
            look.mix(rust, 0.35 + 0.65 * eaten)
        } else {
            look.mix(dark, 0.4).mix(rust, 0.55 * eaten)
        };
        let green = step(0.45, 0.9, normal.y + 0.4 * layers(at * 6.0, 2)) * step(1.2, 1.7, at.y);
        point.look = base.shaded(0.8).mix(moss, 0.85 * green);
    }
    let hull = Hold::by(HULL);
    let (low, high) = bounds(shape, HULL);
    let steel = Look::new([150, 146, 140], 0.35, 0.9);
    // Tusks at the lower edge of the front.
    for side in [-1.0, 1.0] {
        let from = vec3(0.24 * side, low.y + 0.20, low.z + 0.12);
        shape.horn(
            from,
            from + vec3(0.13 * side, 0.36, -0.62),
            0.075,
            vec3(0.05 * side, -0.16, -0.04),
            8,
            dark.mix(steel, 0.35),
            hull,
        );
    }
    // A row of lamps on the roof of the cabin, not on the pipes that stick out of it farther back.
    let front = shape.points.iter().filter(|point| {
        let Point { at, hold, .. } = point;
        usize::from(hold.bones[0]) == HULL && at.x.abs() < 0.36 && at.z < low.z + 0.45
    });
    let roof = front.map(|point| point.at.y).fold(low.y, f32::max);
    let bar = vec3(0.0, roof + 0.02, low.z + 0.24);
    shape.slab(
        Transform::from_translation(bar),
        vec3(0.42, 0.03, 0.035),
        0.01,
        Vec2::ONE,
        hull,
        |_| dark,
    );
    for x in [-0.34, -0.115, 0.115, 0.34] {
        let place = Transform::from_translation(bar + vec3(x, 0.085, -0.02))
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        shape.lathe(
            place,
            &[
                vec2(-0.08, 0.0),
                vec2(-0.08, 0.055),
                vec2(0.06, 0.085),
                vec2(0.075, 0.085),
            ],
            12,
            hull,
            |_| dark,
        );
        shape.lathe(place, &[vec2(0.055, 0.080), vec2(0.075, 0.0)], 12, hull, |_| {
            Look::glowing([255, 220, 170], 0.8)
        });
    }
    // Three trunks on his back, with their pale cuts to the sides, and the chains that hold them.
    let cut = Look::new([198, 160, 104], 0.8, 0.0);
    for (index, (up, back, radius, half)) in [
        (0.16, 0.19, 0.20, 0.72),
        (0.52, 0.16, 0.17, 0.60),
        (0.34, 0.45, 0.16, 0.66),
    ]
    .into_iter()
    .enumerate()
    {
        let middle = vec3(0.03 * index as f32 - 0.03, low.y + up, high.z + back);
        let places = [-1.0, -0.98, -0.3, 0.4, 0.98, 1.0].map(|share: f32| {
            let thick = if share.abs() == 1.0 { 0.9 } else { 1.0 - 0.06 * share };
            (
                middle + vec3(half * share, 0.02 * (share * 5.0).sin(), 0.0),
                radius * thick,
            )
        });
        branch(shape, &places, 11, hull, |at, out, _| {
            if out.x.abs() > 0.7 {
                cut
            } else {
                bark(at).mix(moss, 0.7 * step(0.3, 0.9, out.y))
            }
        });
    }
    for x in [-0.30, 0.30] {
        let chain: Vec<(Vec3, f32)> = [
            (0.72, 0.02),
            (0.70, 0.34),
            (0.40, 0.64),
            (0.14, 0.44),
            (-0.04, 0.20),
            (0.02, 0.0),
        ]
        .map(|(up, back)| (vec3(x, low.y + up, high.z + back), 0.026))
        .to_vec();
        branch(shape, &chain, 6, hull, |at, _, _| {
            dark.shaded(0.7 + 0.6 * (at.y * 90.0).sin().abs())
        });
    }
    // The saw turns with the drill.
    if let Some(bind) = stuff.bind.get(BIT) {
        let hold = Hold::by(BIT);
        let place = *bind * Transform::from_xyz(0.0, 0.16, 0.0);
        let worn = |at: Vec3| steel.mix(rust, step(0.0, 0.5, layers(at * 7.0, 2)));
        shape.lathe(
            place,
            &[
                vec2(-0.030, 0.05),
                vec2(-0.016, 0.40),
                vec2(0.016, 0.40),
                vec2(0.030, 0.05),
            ],
            28,
            hold,
            worn,
        );
        for index in 0..14 {
            let turn = Quat::from_rotation_y(index as f32 / 14.0 * std::f32::consts::TAU);
            let (from, to) = (
                place * (turn * vec3(0.385, 0.0, 0.0)),
                place * (turn * vec3(0.50, 0.0, 0.085)),
            );
            shape.horn(
                from,
                to,
                0.046,
                place.rotation * (turn * vec3(0.02, 0.0, -0.02)),
                4,
                steel,
                hold,
            );
        }
    }
}

/// Somebody small as a giant: the same movements in his size, slower by its root, so that they look heavy. Attacks that the small one does
/// not know become others that he knows, at the moments that the rules say.
pub struct Giant {
    lord: EnemyKind,
    size: f32,
    small: Box<dyn Motion>,
    /// The attack of the small one with both fists on the ground.
    slam: Option<(u8, &'static Attack)>,
    age: f32,
    /// How far he has got in his fight: his eyes shine more and more.
    fury: f32,
    /// How far he has woken up, from 0 to 1.
    awake: f32,
    /// How much of a strike was over in the picture before.
    struck: f32,
}

impl Giant {
    fn new(guise: &Guise) -> Self {
        let attacks = species(guise.wears).attacks.iter().enumerate();
        let mut slams = attacks.filter(|(_, attack)| matches!(attack.form, Form::Swipe { arc } if arc > 2.0));
        Self {
            lord: guise.lord,
            size: guise.size(),
            small: kinds::motion(guise.wears),
            slam: slams.next().map(|(index, attack)| (index as u8, attack)),
            age: 0.0,
            fury: 0.0,
            awake: 0.0,
            struck: 0.0,
        }
    }

    /// What the small one does instead: a mood, how much of it is over, and the attack.
    fn instead<'a>(&self, now: &Now<'a>) -> (Mood, f32, Option<(u8, &'a Attack)>) {
        let (mood, share) = (now.mood, now.share);
        let Some((index, _)) = self.slam else {
            // A machine races its engine before it breaks loose, and stands still behind its ray.
            return match (mood, now.attack) {
                (Mood::Roar(_), _) => (Mood::Recover, share, None),
                (Mood::Windup(_) | Mood::Strike(_), Some((_, attack))) if matches!(attack.form, Form::Beam { .. }) => {
                    (Mood::Close(0), share, None)
                }
                _ => (mood, share, now.attack),
            };
        };
        // He throws up his arms and shows his belly.
        let roars = (Mood::Windup(index), 0.25, self.slam);
        match (mood, now.attack.map(|(_, attack)| attack.form)) {
            (Mood::Roar(_), _) => roars,
            (Mood::Windup(_) | Mood::Strike(_), Some(Form::Swipe { arc })) if arc < 1.0 => roars,
            (Mood::Windup(_), Some(Form::Leap { .. } | Form::Erupt { .. })) => (Mood::Windup(index), share, self.slam),
            // The fists come down when he does.
            (Mood::Strike(_), Some(Form::Leap { .. })) => (Mood::Strike(index), 0.36 * share, self.slam),
            (Mood::Strike(_), Some(Form::Erupt { .. })) => (Mood::Strike(index), share, self.slam),
            _ => (mood, share, now.attack),
        }
    }
}

impl Motion for Giant {
    fn bones(&self) -> usize {
        self.small.bones()
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let size = self.size;
        let slow = size.sqrt();
        let is_asleep = now.mood == Mood::Guard && now.down.is_none();
        crate::rig::ease(&mut self.awake, if is_asleep { 0.0 } else { 1.0 }, 3.0, now.delta);
        self.age += now.delta / slow * if is_asleep { 0.35 } else { 1.0 };
        if let Mood::Roar(phase) = now.mood {
            self.fury = f32::from(phase);
        }
        let (mood, share, attack) = self.instead(now);
        let small = Now {
            delta: now.delta / slow,
            age: self.age,
            place: now.place.with_translation(now.place.translation / size),
            velocity: now.velocity / slow,
            is_grounded: now.is_grounded,
            mood,
            share,
            attack,
            // A blow does not throw him about.
            hurt: 0.4 * now.hurt,
            blow: now.blow,
            // As long as nobody disturbs him he hangs his head and sleeps.
            is_stunned: now.is_stunned || is_asleep,
            down: now.down.map(|down| down / slow),
            // The hero is as small for him as the small one would be for the hero.
            prey: now.prey.map(|prey| prey / size - Vec3::Y * (1.3 - 1.3 / size)),
            solids: None,
        };
        let mut signs = self.small.pose(&small, bones);
        let strikes = matches!(now.mood, Mood::Strike(_));
        let form = now.attack.map(|(_, attack)| attack.form);
        if self.slam.is_none() {
            signs.spark = signs.spark.filter(|_| !is_asleep);
            self.stamp(now, form, bones, &mut signs);
        }
        self.struck = if strikes { now.share } else { 0.0 };
        for bone in bones.iter_mut() {
            bone.translation *= size;
            bone.scale *= size;
        }
        if self.lord == EnemyKind::ReDellaFangaia
            && let Some(hand) = bones.get(HANDS[0]).copied()
            && let Some(mud) = bones.get_mut(MUD)
        {
            // The mud that he throws hangs at the end of his club.
            mud.translation = hand * (GRIP + CLUB * 1.05);
        }
        signs.eyes *= size;
        // His steps are felt from afar.
        signs.thud = signs.thud.map(|(at, force)| (at * size, (1.9 * force).min(1.0)));
        signs.spark = signs.spark.map(|at| at * size);
        signs.glow *= (0.25 + 0.75 * self.awake) * (1.0 + 0.3 * self.fury);
        if matches!(now.mood, Mood::Roar(_)) {
            signs.glow *= 1.5;
        }
        signs
    }
}

impl Giant {
    /// A machine that stamps: it jumps, and comes down with all its weight when the rules say so. Before that it goes down on its knees.
    fn stamp(&mut self, now: &Now, form: Option<Form>, bones: &mut [Transform], signs: &mut Signs) {
        let is_stamp = matches!(form, Some(Form::Swipe { arc }) if arc > 2.0);
        if now.down.is_some() || now.is_stunned {
            return;
        }
        match now.mood {
            Mood::Windup(_) if is_stamp => signs.glow = 1.5 + 2.5 * now.share,
            Mood::Strike(_) if is_stamp => {
                let share = (now.share / LANDS).min(1.0);
                let high = 0.55 * 4.0 * share * (1.0 - share);
                for bone in bones.iter_mut() {
                    bone.translation.y += high;
                }
                if self.struck < LANDS && now.share >= LANDS {
                    signs.thud = Some((now.place.translation / self.size, 1.0));
                }
            }
            Mood::Windup(_) | Mood::Strike(_) if matches!(form, Some(Form::Beam { .. })) => {
                signs.glow = 1.5
                    + 3.0
                        * if matches!(now.mood, Mood::Strike(_)) {
                            1.0
                        } else {
                            now.share
                        };
            }
            Mood::Roar(_) => {
                // The engine shakes all of him.
                let shake = 0.015 * vec3((self.age * 61.0).sin(), (self.age * 83.0).sin(), 0.0);
                for bone in bones.iter_mut() {
                    bone.translation += shake;
                }
                signs.glow = 2.5 + (self.age * 40.0).sin().signum();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [u32; 5] = [30, 45, 60, 90, 144];

    fn dressed(guise: &Guise) -> Stuff {
        let file = format!(
            "{}/../../assets/{}",
            env!("CARGO_MANIFEST_DIR"),
            kinds::file(guise.wears)
        );
        let body = Baked::read(&std::fs::read(file).expect("bake it first")).expect("a body");
        let mut stuff = Stuff::new(&body).expect("points");
        (guise.dress)(&mut stuff);
        stuff
    }

    /// What the loading screen waits for, and what a picture of him costs next to one of the small one. Only for looking at:
    /// `cargo test -- --ignored --nocapture cost`.
    #[test]
    #[ignore = "prints a time, proves nothing"]
    fn cost_of_dressing_a_lord() {
        for guise in &GUISES {
            let clock = std::time::Instant::now();
            let mut lap = {
                let mut last = 0.0;
                move || {
                    let now = clock.elapsed().as_secs_f32() * 1e3;
                    now - std::mem::replace(&mut last, now)
                }
            };
            let Stuff {
                shape,
                bind,
                missile,
                splash,
            } = dressed(guise);
            let made = lap();
            let triangles = shape.triangles.len();
            let model = Model {
                shape,
                grain: guise.grain,
                bind,
                missile,
                splash,
            };
            let bytes = crate::body::write(&model).expect("a sound body");
            assert!(Baked::read(&bytes).is_ok());
            let packed = lap();
            let now = Now {
                velocity: Vec3::NEG_Z * species(guise.lord).stroll,
                ..Now::calm(Transform::default(), 0.0)
            };
            let mut poses = |motion: &mut dyn Motion| {
                let mut bones = vec![Transform::IDENTITY; motion.bones()];
                lap();
                for _ in 0..10_000 {
                    std::hint::black_box(motion.pose(&now, &mut bones));
                }
                lap() / 10.0
            };
            let (small, giant) = (poses(&mut *kinds::motion(guise.wears)), poses(&mut Giant::new(guise)));
            println!(
                "{:?}: {triangles} triangles, shape {made:.1} ms, packing {packed:.1} ms; a pose {giant:.2} µs, of the small one {small:.2} µs",
                guise.lord
            );
        }
    }

    /// What a strike of his looks like at so many pictures a second: the places and forces of all thuds, and the share at which each came.
    fn thuds(guise: &Guise, index: u8, rate: u32) -> Vec<(f32, Vec3, f32)> {
        let attack = &species(guise.lord).attacks[usize::from(index)];
        let mut giant = Giant::new(guise);
        let mut bones = vec![Transform::IDENTITY; giant.bones()];
        let place = Transform::from_xyz(40.0, 3.0, -7.0);
        let delta = 1.0 / rate as f32;
        let mut thuds = Vec::new();
        for (mood, seconds) in [
            (Mood::Chase, 1.0),
            (Mood::Windup(index), attack.warning),
            (Mood::Strike(index), attack.lasts),
            (Mood::Recover, 0.5),
        ] {
            for picture in 0..(seconds / delta).ceil() as u32 {
                let share = (picture as f32 * delta / seconds).min(1.0);
                let is_blow = !matches!(mood, Mood::Chase | Mood::Recover);
                let now = Now {
                    delta,
                    mood,
                    share,
                    attack: is_blow.then_some((index, attack)),
                    ..Now::calm(place, 0.0)
                };
                let signs = giant.pose(&now, &mut bones);
                assert!(
                    bones
                        .iter()
                        .all(|bone| bone.is_finite() && bone.rotation.is_normalized())
                );
                thuds.extend(signs.thud.map(|(at, force)| (share, at, force)));
            }
        }
        thuds
    }

    #[test]
    fn a_lord_has_the_size_and_the_triangles_that_were_agreed() {
        for guise in &GUISES {
            let stuff = dressed(guise);
            let (count, size) = (stuff.shape.triangles.len(), guise.size());
            let used = stuff.shape.triangles.iter().flatten();
            let high = used
                .map(|corner| stuff.shape.points[*corner as usize].at.y)
                .fold(0.0, f32::max);
            println!(
                "{:?}: {count} triangles, {:.2} m high, {size:.2} times as large",
                guise.lord,
                high * size
            );
            assert!((6_000..=16_000).contains(&count), "{:?}: {count}", guise.lord);
            // They stoop a little, and a crown or a row of lamps makes them higher.
            let tall = species(guise.lord).height;
            assert!(
                (0.85 * tall..1.25 * tall).contains(&(high * size)),
                "{:?}: {high}",
                guise.lord
            );
            let bones = stuff.bind.len();
            let holds = stuff.shape.points.iter().map(|point| point.hold);
            assert!(
                holds
                    .into_iter()
                    .all(|hold| hold.bones.iter().all(|bone| usize::from(*bone) < bones))
            );
            let throws = species(guise.lord)
                .attacks
                .iter()
                .any(|attack| matches!(attack.form, Form::Throw { .. }));
            assert_eq!(stuff.missile.is_some(), throws, "{:?}", guise.lord);
        }
    }

    #[test]
    fn a_great_blow_shakes_the_ground_once_when_it_lands_on_every_screen() {
        for guise in &GUISES {
            for (index, attack) in species(guise.lord).attacks.iter().enumerate() {
                let lands = match attack.form {
                    Form::Swipe { arc } if arc > 2.0 => LANDS,
                    // He comes down at the end of his leap.
                    Form::Leap { .. } => 0.92,
                    _ => continue,
                };
                for rate in SCREENS {
                    let thuds = thuds(guise, index as u8, rate);
                    let heavy: Vec<_> = thuds.iter().filter(|(.., force)| *force > 0.9).collect();
                    assert_eq!(heavy.len(), 1, "{:?}, attack {index} at {rate}: {thuds:?}", guise.lord);
                    let (share, at, _) = heavy[0];
                    assert!(
                        (share - lands).abs() < 0.09,
                        "{:?}, attack {index} at {rate}: {share}",
                        guise.lord
                    );
                    assert!(at.distance(vec3(40.0, 3.0, -7.0)) < 4.0, "{at}");
                }
            }
        }
    }

    /// For which share of the time one of two feet stands still while somebody walks at this speed.
    fn stands(motion: &mut dyn Motion, feet: [usize; 2], speed: f32, rate: f32) -> f32 {
        let mut bones = vec![Transform::IDENTITY; motion.bones()];
        let mut place = Transform::from_xyz(40.0, 3.0, -7.0);
        let delta = 1.0 / rate;
        let mut last = [Vec3::ZERO; 2];
        let (mut still, mut all) = (0, 0);
        for picture in 0..(8.0 * rate) as u32 {
            place.translation.z -= speed * delta;
            let now = Now {
                delta,
                mood: Mood::Chase,
                velocity: Vec3::NEG_Z * speed,
                ..Now::calm(place, 0.0)
            };
            motion.pose(&now, &mut bones);
            let at = feet.map(|foot| place * bones[foot].translation);
            if picture as f32 > rate {
                all += 1;
                let slides = [0, 1].map(|index| at[index].distance(last[index]) / delta);
                still += u32::from(slides.iter().any(|slide| *slide < 0.05 * speed));
            }
            last = at;
        }
        still as f32 / all as f32
    }

    #[test]
    fn a_giant_walks_as_firmly_as_the_small_one_on_every_screen() {
        for guise in &GUISES {
            let feet = if guise.wears == EnemyKind::TrollDiFango {
                [15, 18]
            } else {
                [12, 15]
            };
            let (speed, slow) = (species(guise.lord).stroll, guise.size().sqrt());
            for rate in SCREENS.map(|rate| rate as f32) {
                let small = stands(&mut *kinds::motion(guise.wears), feet, speed / slow, rate * slow);
                let giant = stands(&mut Giant::new(guise), feet, speed, rate);
                println!("{:?} at {rate}: {giant:.2}, the small one {small:.2}", guise.lord);
                assert!(
                    (giant - small).abs() < 0.03,
                    "{:?} at {rate}: {giant}, {small}",
                    guise.lord
                );
            }
        }
    }

    #[test]
    fn he_lies_on_the_ground_after_his_fall() {
        for guise in &GUISES {
            let stuff = dressed(guise);
            let mut giant = Giant::new(guise);
            let mut bones = stuff.bind.clone();
            for picture in 0..200 {
                let mut now = Now::calm(Transform::default(), 0.0);
                now.mood = if picture < 60 { Mood::Chase } else { Mood::Reel };
                now.down = (picture >= 60).then(|| ((picture - 60) as f32 / 60.0).min(1.7));
                giant.pose(&now, &mut bones);
            }
            let moves: Vec<Mat4> = bones
                .iter()
                .zip(&stuff.bind)
                .map(|(bone, bind)| bone.to_matrix() * bind.to_matrix().inverse())
                .collect();
            let used = stuff.shape.triangles.iter().flatten();
            let mut heights: Vec<f32> = used
                .map(|corner| {
                    let Point { at, hold, .. } = stuff.shape.points[*corner as usize];
                    let held =
                        (0..4).map(|i| hold.shares[i] * moves[usize::from(hold.bones[i])].transform_point3(at).y);
                    held.sum()
                })
                .collect();
            heights.sort_by(f32::total_cmp);
            let part = |share: f32| heights[(share * (heights.len() - 1) as f32) as usize];
            println!(
                "{:?}: 2 % below {:.2} m, 98 % below {:.2} m",
                guise.lord,
                part(0.02),
                part(0.98)
            );
            assert!(
                part(0.02) > -0.45 && part(0.02) < 0.35,
                "{:?}: {}",
                guise.lord,
                part(0.02)
            );
            assert!(
                part(0.98) < 0.62 * species(guise.lord).height,
                "{:?}: {}",
                guise.lord,
                part(0.98)
            );
        }
    }
}
