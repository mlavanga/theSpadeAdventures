//! What the water mirrors of the wood around it: a map of the trunks in and beside floods and streams, and of the logs that swim in them, for
//! `surface.wesl`. The shader follows every mirrored ray over the map, so each of them has its picture in the water right below itself.
//!
//! A texel does not say how far away the nearest trunk is, but where it stands and how thick it is. In the large world a small tree is thinner than
//! a texel. A distance that is read between such texels never gets down to its bark, so these trees had no picture and looked sawn off.
//! `cargo test -p ts_materials` has the shader's way over the map once more in Rust, line by line: whoever changes one changes the other.

use bevy::math::{Vec3Swizzles, vec2, vec4};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use ts_contracts::Realm;

use super::pictures::image;
use super::surface::ForestMaterial;

/// Texels per side: about a metre each. Like in `surface.wesl`.
const SIDE: usize = 512;
/// So far around the water trunks are on the map, in metres.
const AROUND: f32 = 45.0;
/// The water is looked for at places so many metres apart: a stream is wider than that.
const STEP: f32 = 2.0;
/// Radius of the thinnest stem on it.
const THIN: f32 = 0.08;
/// Trunks in the water are looked at where they leave it: there their picture begins. Those beside it are looked at so high above the ground, as
/// one never sees the picture of their feet.
const HEIGHT: f32 = 0.3;
/// How many metres away from a texel a trunk may be for the texel to know it. Without one the shader goes nearly so far at once. Like in
/// `surface.wesl`.
const FARTHEST: f32 = 8.5;
/// The same for what lies in the water. It is low: whoever does not look at it at a very flat angle sees its picture right before it.
const BESIDE: f32 = 5.0;

/// The wood in and around the water, seen from above.
struct Map {
    corner: Vec2,
    /// Metres per side.
    size: f32,
    texels: Vec<Texel>,
    lying: Vec<Lying>,
}

#[derive(Clone, Copy)]
struct Texel {
    /// From its middle to the axis of the nearest trunk, and the radius of that.
    axis: Vec2,
    radius: f32,
    /// Metres to the bark of the nearest trunk, and to that of the next one. A ray that passes the nearest may go as far as to the next.
    first: f32,
    second: f32,
    /// Which of the things that lie in the water is the nearest, counted from 1, and metres to it.
    number: u8,
    beside: f32,
}

impl Texel {
    /// Where nothing is nearby. The shader finds a trunk there that no ray meets, because each of them passes it a metre beside it or more.
    const EMPTY: Self = Self {
        axis: vec2(FARTHEST - 1.0, 0.0),
        radius: -1.0,
        first: FARTHEST,
        second: FARTHEST,
        number: 0,
        beside: BESIDE,
    };

    /// As the shader reads it. The last one holds two numbers: before the point what lies nearby, and behind it how far away the second trunk is, in
    /// eighths of `FARTHEST`. More do not fit in there.
    fn packed(&self) -> Vec4 {
        let eighths = (8.0 * self.second / FARTHEST).floor().clamp(0.0, 7.0);
        self.axis
            .extend(self.radius)
            .extend(f32::from(self.number) + eighths / 8.0)
    }
}

/// A log that swims.
struct Lying {
    middle: Vec2,
    /// From its middle to its end.
    half: Vec2,
    radius: f32,
    /// How high its axis is above the water.
    above: f32,
}

impl Map {
    /// `half`: the world reaches so far to every side. `level`: the height of the ground or of the water on it, and whether there is water.
    /// `solids`: both ends and the radius of whatever is round. `None` where there is no water.
    fn survey(
        half: f32,
        level: impl Fn(Vec2) -> (f32, bool),
        solids: impl Iterator<Item = (Vec3, Vec3, f32)>,
    ) -> Option<Self> {
        let count = (2.0 * half / STEP) as usize + 1;
        let places = (0..count * count).map(|index| vec2((index % count) as f32, (index / count) as f32) * STEP - half);
        let (low, high) = places
            .filter(|at| level(*at).1)
            .fold((Vec2::MAX, Vec2::MIN), |(low, high), at| (low.min(at), high.max(at)));
        if low.x > high.x {
            return None;
        }
        let size = (high - low).max_element() + 2.0 * AROUND;
        let mut map = Self {
            corner: 0.5 * (low + high - size),
            size,
            texels: vec![Texel::EMPTY; SIDE * SIDE],
            lying: Vec::new(),
        };
        for (foot, top, radius) in solids {
            let [from, to] = [foot, top].map(|end| end.xz() - map.corner);
            let reach = radius + FARTHEST;
            if from.max(to).min_element() < -reach || from.min(to).max_element() > size + reach {
                continue;
            }
            let up = top - foot;
            if up.y.abs() > 0.7 * up.length() {
                // A trunk consists of many pieces. The one at this height counts, neither one that begins higher up nor one that ends below.
                let (height, is_wet) = level(foot.xz());
                let share = (height + if is_wet { 0.0 } else { HEIGHT } - foot.y) / up.y;
                if radius >= THIN && (0.0..=1.0).contains(&share) {
                    map.stand(from.lerp(to, share), radius);
                }
                continue;
            }
            // Stones are round, but the shader would give them the straight ends of a log: black corners beside them.
            if up.length() < 2.0 * radius {
                continue;
            }
            // How high it lies where there is water. A branch is higher than its own radius, and wood at the bottom as much lower.
            let heights = [0.0, 0.5, 1.0].into_iter().filter_map(|share| {
                let at = foot.lerp(top, share);
                let (height, is_wet) = level(at.xz());
                is_wet.then_some(at.y - height)
            });
            let (sum, count) = heights.fold((0.0, 0.0f32), |(sum, count), above| (sum + above, count + 1.0));
            let above = sum / count.max(1.0);
            if count > 0.0 && above.abs() < radius {
                map.lie([from, to], radius, above);
            }
        }
        Some(map)
    }

    /// The texels between two corners, and the middle of each. All places count from the corner of the map.
    fn around(&mut self, low: Vec2, high: Vec2) -> impl Iterator<Item = (&mut Texel, Vec2)> {
        let size = self.size / SIDE as f32;
        let index = move |at: f32| ((at / size).max(0.0) as usize).min(SIDE);
        let columns = index(low.x)..index(high.x + size);
        let rows = index(low.y)..index(high.y + size);
        let lines = self.texels.as_chunks_mut::<SIDE>().0.iter_mut().enumerate();
        lines.skip(rows.start).take(rows.len()).flat_map(move |(row, line)| {
            let texels = line[columns.clone()].iter_mut().zip(columns.clone());
            texels.map(move |(texel, column)| (texel, (vec2(column as f32, row as f32) + 0.5) * size))
        })
    }

    /// Puts a trunk on the map.
    fn stand(&mut self, center: Vec2, radius: f32) {
        /// One tree consists of many round pieces, and those that hardly look out of another one are no trunk of their own.
        const HIDDEN: f32 = 0.02;
        let reach = radius + FARTHEST;
        for (texel, at) in self.around(center - reach, center + reach) {
            let away = at.distance(center) - radius;
            if away >= texel.second {
                continue;
            }
            let between = (at + texel.axis).distance(center);
            if away < texel.first {
                if between + texel.radius > radius + HIDDEN {
                    texel.second = texel.first;
                }
                (texel.axis, texel.radius, texel.first) = (center - at, radius, away);
            } else if between + radius > texel.radius + HIDDEN {
                texel.second = away;
            }
        }
    }

    /// Puts something on it that lies in the water.
    fn lie(&mut self, [from, to]: [Vec2; 2], radius: f32, above: f32) {
        let Ok(number) = u8::try_from(self.lying.len() + 1) else {
            error!("more lies in the water than its map can hold: this one has no picture");
            return;
        };
        // Its round ends stand for the cut faces of a log.
        let ahead = (to - from).normalize_or(Vec2::X);
        let (middle, half) = (0.5 * (from + to), 0.5 * from.distance(to) + radius);
        self.lying.push(Lying {
            middle,
            half: ahead * half,
            radius,
            above,
        });
        let reach = half + BESIDE;
        for (texel, at) in self.around(middle - reach, middle + reach) {
            let along = (at - middle).dot(ahead).clamp(-half, half);
            let beside = at.distance(middle + ahead * along) - radius;
            if beside < texel.beside {
                (texel.number, texel.beside) = (number, beside);
            }
        }
    }

    /// As `surface.wesl` gets it: the corner, texels per metre, and metres per texel.
    fn place(&self) -> Vec4 {
        let texel = self.size / SIDE as f32;
        vec4(self.corner.x, self.corner.y, 1.0 / texel, texel)
    }

    /// The map, and in one more row two texels for each thing that lies in the water.
    fn into_image(self) -> Image {
        let size = self.size / SIDE as f32;
        let mut last = [Vec4::ZERO; SIDE];
        for (pair, thing) in last.as_chunks_mut::<2>().0.iter_mut().zip(&self.lying) {
            // Eleven bits cannot say to the centimetre where something lies in the large world: first its texel, then how far it is from the middle
            // of that.
            let within = (thing.middle / size).floor();
            let rest = thing.middle - (within + 0.5) * size;
            pair[0] = within.extend(rest.x).extend(rest.y);
            pair[1] = thing.half.extend(thing.radius).extend(thing.above);
        }
        let numbers = self.texels.iter().map(Texel::packed).chain(last);
        let numbers = numbers.flat_map(|texel| texel.to_array().map(half));
        let data = numbers.flat_map(u16::to_le_bytes).collect();
        let mut map = image(SIDE, 1, TextureFormat::Rgba16Float, data, 1);
        map.texture_descriptor.size.height += 1;
        map
    }
}

/// A number with eleven bits, as a graphics chip reads it. What is smaller than a tenth of a millimetre becomes 0, and nothing here comes close to
/// the largest one, 65504.
fn half(number: f32) -> u16 {
    let bits = number.to_bits();
    let (sign, size) = (bits >> 16 & 0x8000, bits & 0x7fff_ffff);
    if size < 0x3880_0000 {
        return sign as u16;
    }
    // Its exponent counts from 15 and not from 127, and it has 13 bits less.
    (sign | (size - 0x3800_0000 + 0x1000) >> 13) as u16
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, chart.run_if(resource_exists_and_changed::<Realm>));
}

fn chart(realm: Res<Realm>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<ForestMaterial>>) {
    let solids = &realm.solids;
    let level = |at: Vec2| {
        let ground = solids.ground(at.x, at.y);
        let water = solids.water(at.x, at.y).filter(|level| *level > ground);
        (water.unwrap_or(ground), water.is_some())
    };
    let capsules = solids.capsules().iter();
    let capsules = capsules.map(|solid| (solid.segment.a, solid.segment.b, solid.radius));
    if let Some(map) = Map::survey(0.5 * solids.terrain().scale().x, level, capsules) {
        let place = map.place();
        ForestMaterial::mirror(&mut materials, place, &images.add(map.into_image()));
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_8;

    use bevy::math::vec3;

    use super::super::surface::tests::constant;
    use super::*;

    /// A round pond with its middle at (40, -20) and a radius of 12 m, 3 m high, in a world of 400 m. Around it the ground is half a metre higher.
    fn pond(solids: &[(Vec3, Vec3, f32)]) -> Option<Map> {
        let level = |at: Vec2| {
            let is_wet = at.distance(vec2(40.0, -20.0)) < 12.0;
            (if is_wet { 3.0 } else { 3.5 }, is_wet)
        };
        Map::survey(200.0, level, solids.iter().copied())
    }

    impl Map {
        /// Metres from this place to the nearest trunk.
        fn at(&self, place: Vec2) -> f32 {
            let texel = self.size / SIDE as f32;
            let within = ((place - self.corner) / texel).floor();
            let near = self.texels[within.y as usize * SIDE + within.x as usize];
            (self.corner + (within + 0.5) * texel + near.axis).distance(place) - near.radius
        }
    }

    #[test]
    fn the_map_says_how_far_it_is_to_the_next_trunk() {
        let stands = |x: f32, z: f32, radius: f32| (vec3(x, 2.0, z), vec3(x, 40.0, z), radius);
        let trunks = [
            stands(40.0, -20.0, 1.2),
            stands(60.0, -20.0, 0.3),
            stands(60.0, 0.0, 0.05),
        ];
        let map = pond(&trunks).unwrap();
        for (place, expected) in [
            (vec2(45.0, -20.0), 3.8),
            (vec2(40.0, -20.0), -1.2),
            (vec2(57.0, -20.0), 2.7),
            (vec2(40.0, -45.0), FARTHEST),
            // Nobody sees a stem this thin in the water.
            (vec2(60.0, 0.0), FARTHEST),
        ] {
            let is = map.at(place);
            assert!((is - expected).abs() < 0.3, "{is} m instead of {expected} at {place}");
        }
    }

    /// Logs lie, branches begin high up, roots end below the surface, and of a trunk of many pieces only the lowest one stands in the water.
    #[test]
    fn only_what_stands_in_the_water_or_beside_it_is_a_trunk() {
        let near = vec3(50.0, 2.5, -20.0);
        let beside = vec3(56.0, 3.2, -20.0);
        for (what, trunk) in [
            ("log", (near, near + vec3(6.0, 0.4, 0.0), 0.5)),
            ("branch", (near + Vec3::Y * 9.0, near + Vec3::Y * 14.0, 0.5)),
            ("root", (near - Vec3::Y * 2.0, near + Vec3::Y * 0.4, 0.5)),
            (
                "next piece of a trunk",
                (beside + Vec3::Y * 4.0, beside + Vec3::Y * 8.0, 0.5),
            ),
            ("far away", (vec3(-90.0, 0.0, 0.0), vec3(-90.0, 30.0, 0.0), 2.0)),
        ] {
            let map = pond(&[trunk]).unwrap();
            assert!(map.texels.iter().all(|texel| texel.radius < 0.0), "{what}");
        }
        let lowest = (beside, beside + Vec3::Y * 4.0, 0.5);
        assert!(pond(&[lowest]).unwrap().at(beside.xz()) < 0.0);
    }

    /// The foot of a small tree is thicker than its stem, and in shallow water it looks out. Its picture begins there, so it has to be as wide.
    #[test]
    fn a_trunk_is_as_wide_as_where_it_leaves_the_water() {
        let foot = vec3(50.0, 2.9, -20.0);
        let stem = (foot - Vec3::Y * 0.9, foot + Vec3::Y * 8.0, 0.33);
        let swollen = |top: f32| (foot - Vec3::Y * 0.6, foot + Vec3::Y * top, 0.46);
        let width = |trunks: &[_]| 2.0 - pond(trunks).unwrap().at(foot.xz() + vec2(2.0, 0.0));
        for (what, trunks, expected) in [
            ("a foot that looks out", [stem, swollen(0.18)], 0.46),
            ("a foot below the surface", [stem, swollen(0.05)], 0.33),
        ] {
            let is = width(&trunks);
            assert!((is - expected).abs() < 0.01, "{what}: {is} m instead of {expected}");
        }
    }

    /// A log that swims looks out of the water. A branch above it, wood at its bottom, logs on land and stones have no picture.
    #[test]
    fn only_logs_that_look_out_of_the_water_lie_in_it() {
        let middle = vec3(41.0, 3.0, -22.0);
        let along = |height: f32, aside: f32| {
            let at = middle + vec3(aside, height, 0.0);
            (at - Vec3::Z * 2.0, at + Vec3::Z * 2.0, 0.4)
        };
        for (what, log, is_there) in [
            ("swims", along(0.05, 0.0), true),
            ("lies half on the bank", along(0.3, 10.5), true),
            ("a low branch", along(1.0, 0.0), false),
            ("lies at the bottom", along(-0.6, 0.0), false),
            ("lies on land", along(0.6, 30.0), false),
            ("a stone", (middle, middle + Vec3::X * 0.5, 0.4), false),
        ] {
            assert_eq!(pond(&[log]).unwrap().lying.len(), usize::from(is_there), "{what}");
        }
    }

    /// The map as a graphics chip gets it, and the numbers of the shader.
    struct Chip {
        trunks: Vec4,
        texels: Vec<Vec4>,
        lookups: f32,
        farthest: f32,
        leap: f32,
        last: f32,
        edge: f32,
        highest: f32,
        fades: [f32; 2],
    }

    fn whole(half: u16) -> f32 {
        let (sign, size) = (u32::from(half & 0x8000) << 16, u32::from(half & 0x7fff) << 13);
        f32::from_bits(sign | if size == 0 { 0 } else { size + 0x3800_0000 })
    }

    impl Chip {
        fn new(map: Map) -> Self {
            let trunks = map.place();
            let picture = map.into_image();
            assert_eq!([picture.width(), picture.height()], [512, 513]);
            let bytes = picture.data.unwrap();
            let (numbers, rest) = bytes.as_chunks::<8>();
            assert!(rest.is_empty() && numbers.len() == 512 * 513);
            let number =
                |texel: &[u8; 8], part: usize| whole(u16::from_le_bytes([texel[2 * part], texel[2 * part + 1]]));
            let texel = |texel| Vec4::from([0, 1, 2, 3].map(|part| number(texel, part)));
            let names = ["LOOKUPS", "FARTHEST", "LEAP", "LAST", "EDGE", "HIGHEST"];
            let [[lookups], [farthest], [leap], [last], [edge], [highest]] = names.map(constant);
            Self {
                trunks,
                texels: numbers.iter().map(texel).collect(),
                lookups,
                farthest,
                leap,
                fades: constant("FADES"),
                last,
                edge,
                highest,
            }
        }

        fn load(&self, column: f32, row: f32) -> Vec4 {
            assert!((0.0..512.0).contains(&column) && (0.0..513.0).contains(&row));
            self.texels[row as usize * SIDE + column as usize]
        }

        /// `lying_ahead` in `surface.wesl`, line by line.
        fn lying_ahead(&self, place: Vec2, way: Vec2, rise: f32, number: f32) -> f32 {
            let middle = self.load(2.0 * number - 2.0, SIDE as f32);
            let form = self.load(2.0 * number - 1.0, SIDE as f32);
            let to = self.trunks.xy() + (middle.xy() + 0.5) * self.trunks.w + middle.zw() - place;
            let long = form.xy().length();
            let axis = form.xy() / long;
            let along = vec2(way.dot(axis), to.dot(axis));
            let across = vec2(way.x * axis.y - way.y * axis.x, to.x * axis.y - to.y * axis.x);
            let speed = across.x * across.x + rise * rise;
            let beside = (across.y * rise - form.w * across.x).abs() / speed.sqrt();
            let closest = (across.x * across.y + rise * form.w) / speed;
            let within = ((form.z * form.z - beside * beside).max(0.0) / speed).sqrt();
            let slow = if along.x.abs() < 1.0e-4 { 1.0e-4 } else { along.x };
            let ends = (along.y + vec2(-long, long)) / slow;
            let enters = (closest - within).max(ends.min_element()).max(0.0);
            let leaves = (closest + within).min(ends.max_element());
            smoothstep(0.0, 0.03, form.z - beside) * (10.0 * (leaves - enters)).clamp(0.0, 1.0)
        }

        /// `wood_ahead` in `surface.wesl`, line by line, but in clear air. x and z: how much of the pixel is filled by trunks and by what lies in the
        /// water, y: how many metres away the trunk is that takes the largest share of it.
        fn wood_ahead(&self, place: Vec2, way: Vec2, rise: f32) -> Vec3 {
            let start = (place - self.trunks.xy()) * self.trunks.z;
            let (mut gone, mut free, mut last, mut known) = (0.0, 1.0f32, 0.0f32, 0.0);
            let (mut without, mut most) = (1.0, Vec2::ZERO);
            for _ in 0..self.lookups as usize {
                let at = start + way * (gone * self.trunks.z);
                let texel = at.floor();
                let near = self.load(texel.x, texel.y);
                let number = near.w.floor();
                if number != known && gone * rise < self.highest {
                    known = number;
                    if number > 0.0 {
                        without *= 1.0 - self.lying_ahead(place, way, rise, number);
                    }
                }
                let to = near.xy() - (at - texel - 0.5) * self.trunks.w;
                let along = gone + to.dot(way);
                if along > 0.0 && (along - last).abs() > 0.05 {
                    last = along;
                    let beside = (to.x * way.y - to.y * way.x).abs() - near.z;
                    let fills = 1.0 - smoothstep(-self.edge, self.edge, beside / along.max(0.1));
                    if fills > 0.0 {
                        let seen = fills * (1.0 - smoothstep(self.fades[0], self.fades[1], along));
                        if free * seen > most.x {
                            most = vec2(free * seen, along);
                        }
                        free *= 1.0 - seen;
                        if fills == 1.0 {
                            break;
                        }
                    }
                }
                gone += ((near.w - number) * self.farthest).max(self.leap);
                if gone > self.last {
                    break;
                }
            }
            vec3(1.0 - free, most.y, 1.0 - without)
        }
    }

    fn smoothstep(low: f32, high: f32, at: f32) -> f32 {
        let share = ((at - low) / (high - low)).clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
    }

    /// The water of the game reaches over 478 m, so a texel of its map is wider than a small tree. Here two ponds lie as far apart, each of them
    /// reaches `wide` metres to every side of its middle. Around that of the first one stand 25 trees, each a little differently between the texels.
    fn large(wide: f32, radius: f32) -> (Chip, impl Iterator<Item = Vec2> + Clone) {
        let ponds = [vec2(wide - 239.0, 0.0), vec2(239.0 - wide, 0.0)];
        let level = |at: Vec2| (3.0, ponds.iter().any(|pond| (at - pond).abs().max_element() < wide));
        let places =
            (0..25).map(move |index| ponds[0] + 20.14 * vec2((index % 5) as f32 - 2.0, (index / 5) as f32 - 2.0));
        let trunks = places
            .clone()
            .map(|at| (vec3(at.x, 2.0, at.y), vec3(at.x, 40.0, at.y), radius));
        let map = Map::survey(300.0, level, trunks).unwrap();
        assert!((map.size - 568.0).abs() < 5.0, "{} m", map.size);
        (Chip::new(map), places)
    }

    fn ways() -> impl Iterator<Item = Vec2> + Clone {
        (0..16).map(|index| Vec2::from_angle(index as f32 * FRAC_PI_8))
    }

    /// Whoever looks at the middle of a small tree from 5 m away has to see its picture, wherever it stands between the texels.
    #[test]
    fn a_small_tree_has_a_picture_from_every_side() {
        let views = |radius: f32| {
            let (map, places) = large(12.0, radius);
            let views = places.flat_map(|at| ways().map(move |way| (at - way * 5.0, way)));
            // The next tree behind it does not count.
            let is_lost = |found: Vec3| found.x < 0.5 || (found.y - 5.0).abs() > 1.0;
            views
                .filter(|(place, way)| is_lost(map.wood_ahead(*place, *way, 0.3)))
                .count()
        };
        // The thinnest on the map, one that was not on it once, and one of those in the flood.
        let lost = [THIN, 0.12, 0.26].map(views);
        assert_eq!(lost, [0, 0, 0], "of 400 views each show no tree where one stands");
    }

    /// Where a trunk leaves the water its picture begins, so both have to be equally wide.
    #[test]
    fn a_picture_in_the_water_is_as_wide_as_its_trunk() {
        for radius in [0.12, 0.26, 0.5, 1.4] {
            // All of them stand in the water, so no ray that passes them leaves the map.
            let (map, places) = large(52.0, radius);
            for (at, way) in places.flat_map(|at| ways().map(move |way| (at, way))) {
                let place = at - way * (radius + 4.0);
                // From far beside it on one side to the other one: which share of these rays meets it?
                let rays = (-100..=100).map(|index| at + way.perp() * (index as f32 / 50.0 * radius) - place);
                let filled: f32 = rays
                    .map(|ray| map.wood_ahead(place, ray.normalize(), 0.3))
                    .map(|found| {
                        if (found.y - radius - 4.0).abs() < 2.0 {
                            found.x
                        } else {
                            0.0
                        }
                    })
                    .sum();
                let share = filled / 50.0 * 0.5;
                assert!(
                    (share - 1.0).abs() < 0.12,
                    "{share} of the width of a trunk of {radius} m"
                );
            }
        }
    }

    /// Where the edge of a near trunk lies before a farther one, nothing may shine through between them.
    #[test]
    fn no_light_is_between_two_trunks_that_stand_one_behind_the_other() {
        let stands = |at: Vec2, radius: f32| (vec3(at.x, 2.0, at.y), vec3(at.x, 40.0, at.y), radius);
        let (near, far) = (vec2(40.0, -20.0), vec2(43.0, -12.0));
        let map = Chip::new(pond(&[stands(near, 0.3), stands(far, 1.2)]).unwrap());
        let place = near - (far - near).normalize() * 4.0;
        for step in -40..=40 {
            let target = far + (far - near).normalize().perp() * (step as f32 * 0.025);
            let found = map.wood_ahead(place, (target - place).normalize(), 0.3);
            assert!(found.x > 0.99, "{} of the pixel, {step}", found.x);
        }
    }

    /// A log that swims has its picture right before it, from every side and up to the height of its bark, or it seems to hover above the water.
    #[test]
    fn a_log_has_a_picture_in_the_water() {
        let (middle, ahead, long, radius) = (vec3(38.7, 3.06, -21.3), vec3(0.6, 0.0, 0.8), 3.1, 0.45);
        let half = ahead * (long - radius);
        let map = Chip::new(pond(&[(middle - half, middle + half, radius)]).unwrap());
        // Metres from a point to its bark, less than 0 inside of it. It ends in cut faces.
        let away = |at: Vec3| {
            let along = (at - middle).dot(ahead);
            (at.distance(middle + ahead * along) - radius).max(along.abs() - long)
        };
        let mut seen = [0, 0];
        for (way, step) in ways().flat_map(|way| (0..60).map(move |step| (way, step))) {
            let place =
                middle.xz() + way.perp() * ((step % 6) as f32 * 1.1 - 2.75) - way * ((step / 6) as f32 * 0.5 + 0.2);
            let on_water = vec3(place.x, 3.0, place.y);
            // Below the log there is no water to be seen.
            if away(on_water) < 0.0 {
                continue;
            }
            for rise in [0.08, 0.25, 0.6] {
                let closest = (0..800).map(|step| on_water + vec3(way.x, rise, way.y) * (step as f32 * 0.01));
                let closest = closest.map(away).fold(f32::MAX, f32::min);
                let is = map.wood_ahead(place, way, rise).z;
                // At its edge the picture is soft.
                if closest.abs() > 0.05 {
                    assert_eq!(
                        is > 0.5,
                        closest < 0.0,
                        "{is}, {closest} m beside it, at {place} to {way}"
                    );
                    seen[usize::from(closest < 0.0)] += 1;
                }
            }
        }
        assert!(seen.iter().all(|count| *count > 300), "{seen:?}");
    }

    /// The graphics chip reads numbers of 16 bits.
    #[test]
    fn half_of_the_bits_say_nearly_the_same() {
        for number in [0.0, 1.0, -1.0, 0.1, -0.26, 7.4999, -8.5, 256.0, 511.0, 0.0002, -1.0e-9] {
            let is = whole(half(number));
            assert!(
                (is - number).abs() <= number.abs() / 2048.0 + 1.0e-4,
                "{is} instead of {number}"
            );
        }
        assert_eq!([half(1.0), half(-2.0), half(0.0)], [0x3c00, 0xc000, 0]);
    }

    #[test]
    fn a_world_without_water_has_no_map() {
        assert!(Map::survey(50.0, |_| (1.0, false), std::iter::empty()).is_none());
    }

    #[test]
    fn the_shader_reads_the_map_as_it_is_written() {
        assert_eq!([constant("SIDE"), constant("FARTHEST")], [[SIDE as f32], [FARTHEST]]);
        // From the last place where water was found it can go on for not quite another step.
        let [last] = constant("LAST");
        assert!(last < AROUND - STEP, "a ray would leave the map");
    }
}
