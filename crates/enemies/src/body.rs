//! The body of an enemy as a file: `assets/enemies/<key>.body`.
//!
//! The code in `kinds/` makes a [`Model`] once, on the computer of whoever builds it: `cargo run -p ts_enemies --example bake -- <key>`. The game
//! only reads the file. So nobody waits for the modelling, and the program for the browser does not contain the code for it.
//!
//! A file holds the points of the model with their colour, finish and bones, rounded so little that nobody can see it: places to less than a
//! twentieth of a millimetre. What follows from them, such as the layout of the painted surface, is worked out while reading.

use std::fmt;
use std::path::PathBuf;

use bevy::asset::io::{AssetSourceId, Reader};
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task};
use ts_core::EnemyKind;

use crate::rig::Model;
use crate::shape::{Hold, Point, Shape, Sides, mesh};
use crate::{kinds, skin};

/// The beginning of every file. The number changes with the order of what follows.
const MAGIC: &[u8] = b"TSBODY01";
/// How often the surface repeats per metre on what an enemy throws.
const GRAIN: f32 = 0.4;
/// The brightest colour that a point can have. In the file stands the root of its share, which is finer where it is dark.
const BRIGHTEST: f32 = 4.0;

/// A body as the game shows it.
#[derive(Debug)]
pub struct Baked {
    pub mesh: Mesh,
    /// Every bone in the pose of the model.
    pub bind: Vec<Transform>,
    pub missile: Option<Mesh>,
    pub splash: Option<Mesh>,
}

/// Why a file cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused(pub &'static str);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Refused {}

const FOREIGN: Refused = Refused("this is no body of an enemy, or it was baked for another version of the game");
const DAMAGED: Refused = Refused("the body is damaged or not complete");
const LOOSE: Refused = Refused("a point of the body hangs on no bone, or on one that does not exist");
const HUGE: Refused = Refused("the body has too many points for one enemy");
const SHAPELESS: Refused = Refused("a part of the body has no triangles, or a triangle without points");

/// Writes the file of a kind into the folder of the game, for `--example bake`. Returns how many bytes it has.
pub fn save(kind: EnemyKind, model: &Model) -> Result<usize, BevyError> {
    let bytes = write(model)?;
    let path = path(kind);
    std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
    std::fs::write(path, &bytes)?;
    Ok(bytes.len())
}

/// Where the file of a kind lies on the computer of whoever builds the game.
fn path(kind: EnemyKind) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "../../assets", &kinds::file(kind)]
        .iter()
        .collect()
}

/// What a file holds, checked as if the game had read it.
pub fn write(model: &Model) -> Result<Vec<u8>, Refused> {
    let mut pen = Pen::default();
    pen.0.push(u8::try_from(model.bind.len()).map_err(|_| LOOSE)?);
    for bone in &model.bind {
        let places = [bone.translation, bone.scale];
        places.iter().for_each(|place| pen.vector(*place));
        bone.rotation.to_array().iter().for_each(|part| pen.float(*part));
    }
    pen.shape(&model.shape, model.grain)?;
    for thing in [&model.missile, &model.splash] {
        pen.0.push(u8::from(thing.is_some()));
        if let Some(shape) = thing {
            pen.shape(shape, GRAIN)?;
        }
    }
    let bytes = [MAGIC, &checksum(&pen.0).to_le_bytes(), &pen.0].concat();
    Baked::read(&bytes).map(|_| bytes)
}

/// A body on its way from the folder of the game.
pub(crate) type Coming = Task<Result<Baked, BevyError>>;

/// Asks for the file of a kind. It is read beside the game. A type of asset with a loader of its own would do the same, but it brings more code into
/// the program for the browser than all the modelling that has left it.
pub(crate) fn fetch(files: &AssetServer, kind: EnemyKind) -> Coming {
    let (files, path) = (files.clone(), PathBuf::from(kinds::file(kind)));
    IoTaskPool::get().spawn(async move {
        let folder = files.get_source(AssetSourceId::Default)?;
        let mut bytes = Vec::new();
        folder.reader().read(&path).await?.read_to_end(&mut bytes).await?;
        Ok(Baked::read(&bytes)?)
    })
}

impl Baked {
    pub fn read(bytes: &[u8]) -> Result<Self, Refused> {
        let mut text = Text(bytes.strip_prefix(MAGIC).ok_or(FOREIGN)?);
        if u64::from_le_bytes(text.take()?) != checksum(text.0) {
            return Err(DAMAGED);
        }
        let [count] = text.take()?;
        let bind: Vec<Transform> = (0..count).map(|_| text.bone()).collect::<Result<_, _>>()?;
        let mesh = text.shape(bind.len())?.with_generated_skinned_mesh_bounds();
        let mut thing = || {
            if text.take()? == [0] {
                return Ok(None);
            }
            let mut mesh = text.shape(1)?;
            mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
            mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
            Ok(Some(mesh))
        };
        let body = Self {
            mesh: mesh.map_err(|_| LOOSE)?,
            bind,
            missile: thing()?,
            splash: thing()?,
        };
        if text.0.is_empty() { Ok(body) } else { Err(DAMAGED) }
    }
}

/// Finds every damaged byte (FNV-1a).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |sum: u64, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01B3)
    })
}

/// Writes numbers one after the other, the lowest byte first.
#[derive(Default)]
struct Pen(Vec<u8>);

impl Pen {
    fn count(&mut self, count: usize) {
        self.0.extend((count as u32).to_le_bytes());
    }

    fn float(&mut self, number: f32) {
        self.0.extend(number.to_le_bytes());
    }

    fn vector(&mut self, vector: Vec3) {
        vector.to_array().iter().for_each(|number| self.float(*number));
    }

    /// A number from 0 to 1 in two bytes.
    fn share(&mut self, share: f32) {
        self.0
            .extend(((share.clamp(0.0, 1.0) * 65_535.0).round() as u16).to_le_bytes());
    }

    fn shares(&mut self, shares: Vec3) {
        shares.to_array().iter().for_each(|share| self.share(*share));
    }

    /// What is exactly level stays so, or the relief of the surface would turn over there.
    fn direction(&mut self, direction: Vec3) {
        for part in direction.to_array() {
            self.0.extend(((part * 32_767.0).round() as i16).to_le_bytes());
        }
    }

    fn shape(&mut self, shape: &Shape, grain: f32) -> Result<(), Refused> {
        let (low, high) = shape
            .points
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| {
                (low.min(point.at), high.max(point.at))
            });
        let size = (high - low).max(Vec3::splat(1e-6));
        self.float(grain);
        self.vector(low);
        self.vector(size);
        self.count(shape.points.len());
        let sides = shape.sides();
        sides.iter().for_each(|triangles| self.count(triangles.len()));
        for point in &shape.points {
            self.shares((point.at - low) / size);
            self.direction(point.normal.normalize_or(Vec3::Y));
            self.shares((point.look.tint / BRIGHTEST).max(Vec3::ZERO).map(f32::sqrt));
            let finish = skin::finish(&point.look);
            self.share(finish.x);
            self.share(finish.y);
            self.hold(&point.hold)?;
        }
        for corner in sides.iter().flatten().flatten() {
            self.0.extend(u16::try_from(*corner).map_err(|_| HUGE)?.to_le_bytes());
        }
        Ok(())
    }

    /// The bones that hold a point, and how much each of them does. What is missing is the share of the last one.
    fn hold(&mut self, hold: &Hold) -> Result<(), Refused> {
        let holds = || (0..4).filter(|i| hold.shares[*i] > 0.0);
        let sum: f32 = holds().map(|i| hold.shares[i]).sum();
        let count = holds().count();
        self.0.push(count as u8);
        for i in holds() {
            self.0.push(u8::try_from(hold.bones[i]).map_err(|_| LOOSE)?);
        }
        for i in holds().take(count.saturating_sub(1)) {
            self.share(hold.shares[i] / sum);
        }
        Ok(())
    }
}

/// What is left to read.
struct Text<'a>(&'a [u8]);

impl Text<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        let (now, rest) = self.0.split_first_chunk().ok_or(DAMAGED)?;
        self.0 = rest;
        Ok(*now)
    }

    /// How many of something follow that takes at least so many bytes.
    fn count(&mut self, bytes: usize) -> Result<usize, Refused> {
        let count = u32::from_le_bytes(self.take()?) as usize;
        if count <= self.0.len() / bytes {
            Ok(count)
        } else {
            Err(DAMAGED)
        }
    }

    /// Metres, turns and factors. None of them is large.
    fn float(&mut self) -> Result<f32, Refused> {
        let number = f32::from_le_bytes(self.take()?);
        if number.abs() < 1e3 { Ok(number) } else { Err(DAMAGED) }
    }

    fn vector(&mut self) -> Result<Vec3, Refused> {
        Ok(vec3(self.float()?, self.float()?, self.float()?))
    }

    fn bone(&mut self) -> Result<Transform, Refused> {
        let (translation, scale) = (self.vector()?, self.vector()?);
        let rotation = Quat::from_xyzw(self.float()?, self.float()?, self.float()?, self.float()?);
        if !rotation.is_normalized() || scale.min_element() <= 0.0 {
            return Err(DAMAGED);
        }
        Ok(Transform {
            translation,
            rotation,
            scale,
        })
    }

    fn index(&mut self) -> Result<u16, Refused> {
        self.take().map(u16::from_le_bytes)
    }

    fn share(&mut self) -> Result<f32, Refused> {
        Ok(f32::from(self.index()?) / 65_535.0)
    }

    fn shares(&mut self) -> Result<Vec3, Refused> {
        Ok(vec3(self.share()?, self.share()?, self.share()?))
    }

    fn direction(&mut self) -> Result<Vec3, Refused> {
        let parts = [self.take()?, self.take()?, self.take()?];
        Ok(Vec3::from(
            parts.map(|part| f32::from(i16::from_le_bytes(part)) / 32_767.0),
        ))
    }

    fn shape(&mut self, bones: usize) -> Result<Mesh, Refused> {
        const POINT: usize = 24;
        let grain = self.float()?;
        let (low, size) = (self.vector()?, self.vector()?);
        let count = self.count(POINT)?;
        let counts = [self.count(6)?, self.count(6)?, self.count(6)?];
        let mut points = Vec::with_capacity(count);
        for _ in 0..count {
            let at = low + size * self.shares()?;
            let normal = self.direction()?;
            let tint = self.shares()?;
            let finish = vec2(self.share()?, self.share()?);
            points.push(Point {
                at,
                normal,
                look: skin::look(BRIGHTEST * tint * tint, finish),
                hold: self.hold(bones)?,
            });
        }
        let mut sides = Sides::default();
        for (triangles, count) in sides.iter_mut().zip(counts) {
            triangles.reserve(count);
            for _ in 0..count {
                let corners = [self.index()?, self.index()?, self.index()?].map(u32::from);
                if corners.iter().any(|corner| *corner as usize >= points.len()) {
                    return Err(SHAPELESS);
                }
                triangles.push(corners);
            }
        }
        if sides.iter().all(Vec::is_empty) {
            return Err(SHAPELESS);
        }
        mesh(&points, &sides, grain).ok_or(HUGE)
    }

    fn hold(&mut self, bones: usize) -> Result<Hold, Refused> {
        let mut hold = Hold::default();
        let [count] = self.take()?;
        let count = usize::from(count);
        if !(1..=4).contains(&count) {
            return Err(LOOSE);
        }
        for bone in &mut hold.bones[..count] {
            let [index] = self.take()?;
            if usize::from(index) >= bones {
                return Err(LOOSE);
            }
            *bone = u16::from(index);
        }
        let mut left = 1.0;
        for share in &mut hold.shares[..count - 1] {
            *share = self.share()?;
            left -= *share;
        }
        hold.shares[count - 1] = left.max(0.0);
        Ok(hold)
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;
    use ts_core::Rng;

    use super::*;
    use crate::kinds::BODIES;
    use crate::maths::elsewhere;
    use crate::shape::Look;

    /// What the graphics chip gets for one corner of a triangle.
    #[derive(Debug)]
    struct Corner {
        at: Vec3,
        normal: Vec3,
        tangent: Vec4,
        /// Where the painted surface is, in metres.
        surface: Vec2,
        finish: Vec2,
        color: Vec3,
        /// How much each bone does.
        holds: Vec<f32>,
    }

    /// All corners in the order of the triangles.
    fn corners(mesh: &Mesh, grain: f32) -> Vec<Corner> {
        let three = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(values)) => values.clone(),
            other => panic!("{other:?}"),
        };
        let four = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x4(values)) => values.clone(),
            other => panic!("{other:?}"),
        };
        let two = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x2(values)) => values.clone(),
            other => panic!("{other:?}"),
        };
        let places = three(Mesh::ATTRIBUTE_POSITION.id);
        let normals = three(Mesh::ATTRIBUTE_NORMAL.id);
        let (tangents, colors) = (four(Mesh::ATTRIBUTE_TANGENT.id), four(Mesh::ATTRIBUTE_COLOR.id));
        let (surfaces, finishes) = (two(Mesh::ATTRIBUTE_UV_0.id), two(Mesh::ATTRIBUTE_UV_1.id));
        let bones = match mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) {
            Some(VertexAttributeValues::Uint16x4(bones)) => Some((bones, four(Mesh::ATTRIBUTE_JOINT_WEIGHT.id))),
            _ => None,
        };
        let indices = mesh.indices().expect("triangles");
        let corner = |i: usize| {
            let mut holds = vec![0.0; 256];
            match &bones {
                Some((bones, shares)) => (0..4).for_each(|k| holds[usize::from(bones[i][k])] += shares[i][k]),
                // What is thrown has no bones and moves as a whole.
                None => holds[0] = 1.0,
            }
            Corner {
                at: places[i].into(),
                normal: normals[i].into(),
                tangent: tangents[i].into(),
                surface: Vec2::from(surfaces[i]) / grain,
                finish: finishes[i].into(),
                color: Vec4::from(colors[i]).truncate(),
                holds,
            }
        };
        indices.iter().map(corner).collect()
    }

    /// Whether both look the same: places within a millimetre, everything else as near as anybody can see.
    fn agree(what: &str, shape: &Shape, file: &Mesh, grain: f32) {
        let code = mesh(&shape.points, &shape.sides(), grain).expect("a mesh");
        let (code, file) = (corners(&code, grain), corners(file, grain));
        assert_eq!(code.len(), file.len(), "{what}: bake it again");
        assert!(!code.is_empty());
        let most = |apart: &dyn Fn(&Corner, &Corner) -> f32| {
            let all = code.iter().zip(&file).map(|(code, file)| apart(code, file));
            all.fold(0.0, f32::max)
        };
        let differences = [
            ("place in m", most(&|a, b| a.at.distance(b.at)), 0.001),
            ("surface in m", most(&|a, b| a.surface.distance(b.surface)), 0.001),
            ("normal", most(&|a, b| a.normal.distance(b.normal)), 0.001),
            ("tangent", most(&|a, b| a.tangent.distance(b.tangent)), 0.01),
            ("finish", most(&|a, b| a.finish.distance(b.finish)), 0.001),
            ("colour", most(&|a, b| a.color.distance(b.color)), 0.001),
            (
                "bones",
                most(&|a, b| {
                    let apart = a.holds.iter().zip(&b.holds).map(|(a, b)| (a - b).abs());
                    apart.sum()
                }),
                0.001,
            ),
        ];
        println!("{what}: {} triangles, at most {differences:?}", code.len() / 3);
        for (name, most, limit) in differences {
            assert!(
                most < limit,
                "{what}: {name} differs by {most}. Has the code changed? Bake it again"
            );
        }
    }

    fn baked(kind: EnemyKind) -> Baked {
        let bytes = std::fs::read(path(kind)).unwrap_or_else(|error| panic!("{kind:?} is not baked: {error}"));
        Baked::read(&bytes).unwrap_or_else(|why| panic!("{kind:?}: {why}"))
    }

    /// The same for everything that belongs to a kind.
    fn agree_wholly(kind: EnemyKind, model: &Model, body: &Baked) {
        agree(&format!("{kind:?}"), &model.shape, &body.mesh, model.grain);
        for (name, shape, file) in [
            ("missile", &model.missile, &body.missile),
            ("splash", &model.splash, &body.splash),
        ] {
            assert_eq!(shape.is_some(), file.is_some(), "{kind:?}: {name}");
            if let (Some(shape), Some(file)) = (shape, file) {
                assert!(
                    file.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_none(),
                    "{kind:?}: {name}"
                );
                agree(&format!("{kind:?}, {name}"), shape, file, GRAIN);
            }
        }
        assert_eq!(body.bind.len(), model.bind.len(), "{kind:?}");
        assert_eq!(body.bind.len(), kinds::motion(kind).bones(), "{kind:?}");
        for (file, code) in body.bind.iter().zip(&model.bind) {
            assert!(
                file.translation.distance(code.translation) < 0.001
                    && file.rotation.dot(code.rotation).abs() > 0.999_999
                    && file.scale.distance(code.scale) < 0.001,
                "{kind:?}: {file:?}, {code:?}"
            );
        }
    }

    #[test]
    fn file_and_code_of_a_body_agree_within_a_millimetre() {
        for kind in BODIES {
            let model = kinds::model(kind).expect("a body of its own");
            agree_wholly(kind, &model, &baked(kind));
        }
    }

    /// Nothing hangs on the last digit of a result: neither an edge of the paint, nor how the triangles lie, nor the side of their surface.
    #[test]
    fn file_and_code_of_a_body_also_agree_on_another_computer() {
        for kind in BODIES {
            let body = baked(kind);
            for computer in 0..4 {
                let model = elsewhere::run(computer, || kinds::model(kind)).expect("a body of its own");
                agree_wholly(kind, &model, &body);
            }
        }
    }

    /// A small body with everything that a file can hold.
    fn small() -> Model {
        let mut shape = Shape::default();
        let blend = Hold {
            bones: [2, 0, 1, 1],
            shares: [0.5, 0.3, 0.2, 0.0],
        };
        shape.ball(Vec3::Y, 0.4, 4, Hold::by(0), |_| Look::new([200, 90, 30], 0.6, 0.3));
        shape.ball(vec3(0.3, 1.8, -0.2), 0.2, 4, Hold::between(0, 2, 0.4), |at| {
            Look::glowing([255, 180, 20], 0.01 + at.y.abs().min(0.9))
        });
        shape.ball(vec3(0.0, 2.6, 0.0), 0.3, 3, blend, |_| {
            Look::new([20, 60, 250], 0.1, 0.9)
        });
        let mut stone = Shape::default();
        stone.ball(Vec3::ZERO, 1.0, 3, Hold::by(0), |_| Look::new([90; 3], 1.0, 0.0));
        Model {
            grain: 1.5,
            bind: vec![
                Transform::IDENTITY,
                Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(Quat::from_rotation_x(0.7)),
                Transform::from_xyz(0.0, 2.0, 0.0).with_scale(vec3(1.0, 1.2, 0.9)),
            ],
            missile: Some(stone.clone()),
            splash: Some(stone),
            shape,
        }
    }

    #[test]
    fn everything_comes_back_out_of_the_file() {
        let model = small();
        let body = write(&model).and_then(|bytes| Baked::read(&bytes)).expect("a body");
        agree("small", &model.shape, &body.mesh, model.grain);
        assert!(body.mesh.skinned_mesh_bounds().is_some() && body.bind == model.bind);
        assert!(body.missile.is_some() && body.splash.is_some());
        let bare = Model {
            missile: None,
            splash: None,
            ..model
        };
        let body = write(&bare).and_then(|bytes| Baked::read(&bytes)).expect("a body");
        assert!(body.missile.is_none() && body.splash.is_none());
    }

    #[test]
    fn a_damaged_file_is_refused_wherever_the_damage_is() {
        let bytes = write(&small()).expect("a body");
        for length in 0..bytes.len() {
            assert!(Baked::read(&bytes[..length]).is_err(), "cut off after {length}");
        }
        assert_eq!(Baked::read(&[&bytes[..], &[0]].concat()).err(), Some(DAMAGED));
        for at in 0..bytes.len() {
            let mut bytes = bytes.clone();
            bytes[at] ^= 1 << (at % 8);
            let why = Baked::read(&bytes).err();
            assert_eq!(why, Some(if at < MAGIC.len() { FOREIGN } else { DAMAGED }), "byte {at}");
        }
        assert_eq!(Baked::read(b"<!DOCTYPE html>").err(), Some(FOREIGN));
    }

    /// The checksum fits here: as if the program that writes the files had a mistake.
    #[test]
    fn nonsense_never_stops_the_game() {
        let bytes = write(&small()).expect("a body");
        let mut rng = Rng::new(17, "nonsense");
        let start = MAGIC.len() + 8;
        let mut refused = [0; 2];
        for _ in 0..20_000 {
            let mut bytes = bytes.clone();
            for _ in 0..=rng.below(3) {
                let at = start + rng.below(bytes.len() - start);
                bytes[at] = [0, 1, 0x7F, 0x80, 0xFF, rng.bits() as u8][rng.below(6)];
            }
            let sum = checksum(&bytes[start..]).to_le_bytes();
            bytes[MAGIC.len()..start].copy_from_slice(&sum);
            refused[usize::from(Baked::read(&bytes).is_err())] += 1;
        }
        println!("{refused:?} were read and refused");
        assert!(refused[1] > 1_000, "{refused:?}");
    }

    #[test]
    fn a_model_with_a_mistake_is_not_baked() {
        let mut loose = small();
        loose.shape.points[3].hold = Hold::by(3);
        assert_eq!(write(&loose).err(), Some(LOOSE));
        let mut free = small();
        free.shape.points[3].hold.shares = [0.0; 4];
        assert_eq!(write(&free).err(), Some(LOOSE));
        let mut empty = small();
        empty.shape.triangles.clear();
        assert_eq!(write(&empty).err(), Some(SHAPELESS));
        let mut huge = small();
        for _ in 0..12 {
            let copy = huge.shape.clone();
            huge.shape.add(&copy, Vec3::ZERO, 1.0, Hold::by(0));
        }
        assert_eq!(write(&huge).err(), Some(HUGE));
    }
}
