//! Prints how long it takes to plan the ground of a forest, and draws it from above:
//! `cargo run -p ts_worldgen --example plan -- [small|large] [folder] [x z side]`, by default all of the large one, into `artifacts/full/W2`.
//!
//! Water is blue, mud brown, trunks with platforms dark brown, altars gold, seeds pink, hand-placed pieces yellow, arenas have a red border,
//! and vines are white.

use std::error::Error;
use std::path::Path;
use std::time::Instant;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_routes::Routes;
use ts_worldgen::{Land, Look, Place, WorldData};

fn main() -> Result<(), Box<dyn Error>> {
    let mut words = std::env::args().skip(1);
    let name = words.next().unwrap_or("large".into());
    let folder = words.next().unwrap_or("artifacts/full/W2".into());
    let numbers = words.map(|word| word.parse()).collect::<Result<Vec<f32>, _>>()?;
    let data = match name.as_str() {
        "small" => WorldData::of_the_game(),
        "large" => WorldData::large(),
        other => return Err(format!("there is no forest {other}").into()),
    };
    let times = (0..7).map(|_| {
        let begin = Instant::now();
        let land = Land::new(data.clone());
        (begin.elapsed().as_secs_f32() * 1000.0, land.samples)
    });
    let fastest = times.map(|(time, _)| time).fold(f32::MAX, f32::min);
    println!(
        "{} m, {} places: {fastest:.1} ms (indicative)",
        data.side,
        data.places.len()
    );
    let land = Land::new(data);
    let begin = Instant::now();
    let routes = Routes::plan(&land);
    let time = begin.elapsed().as_secs_f32() * 1000.0;
    let [stops, swings, ladders] = [routes.stops.len(), routes.swings.len(), routes.ladders.len()];
    println!("{stops} platforms, {swings} vines, {ladders} ladders: {time:.0} ms (indicative)");
    let (center, side) = match numbers[..] {
        [x, z, side] => (vec2(x, z), side),
        _ => (Vec2::ZERO, land.side()),
    };
    const WIDTH: usize = 1100;
    let pixels = (0..WIDTH * WIDTH).map(|index| {
        let step = vec2((index % WIDTH) as f32 + 0.5, (index / WIDTH) as f32 + 0.5) / WIDTH as f32 - 0.5;
        let color = color(&land, center + step * side, side / WIDTH as f32);
        color
            .to_array()
            .map(|value| (255.0 * value.clamp(0.0, 1.0).sqrt()) as u8)
    });
    let mut pixels: Vec<[u8; 3]> = pixels.collect();
    for swing in &routes.swings {
        let [from, to] = swing.stops.map(|stop| routes.stops[stop].foot);
        for step in 0..=WIDTH {
            let at = from.lerp(to, step as f32 / WIDTH as f32);
            let at = ((vec2(at.x, at.z) - center) / side + 0.5) * WIDTH as f32;
            if at.cmpge(Vec2::ZERO).all() && at.cmplt(Vec2::splat(WIDTH as f32)).all() {
                pixels[at.y as usize * WIDTH + at.x as usize] = [255; 3];
            }
        }
    }
    std::fs::create_dir_all(&folder)?;
    let file = Path::new(&folder).join(format!("{name}-{:.0}-{:.0}-{side:.0}.png", center.x, center.y));
    std::fs::write(&file, png(WIDTH as u32, pixels.as_flattened().chunks(3 * WIDTH)))?;
    println!("{}", file.display());
    Ok(())
}

/// What is seen at a place, where one point of the picture is so many metres wide.
fn color(land: &Land, at: Vec2, point: f32) -> Vec3 {
    let is_near = |spot: Vec2, radius: f32| spot.distance(at) < radius.max(2.0 * point);
    for (site, place) in land.sites.iter().zip(&land.data.places) {
        let spots = [
            (site.altar, vec3(1.0, 0.7, 0.05)),
            (site.seed, vec3(1.0, 0.05, 0.8)),
            (Some(site.stop), vec3(0.1, 0.03, 0.0)),
        ];
        if let Some((_, color)) = spots
            .into_iter()
            .find(|(spot, _)| spot.is_some_and(|spot| is_near(spot, 1.2)))
        {
            return color;
        }
        let border = (place.center().distance(at) - Place::ARENA).abs();
        if land.arenas().any(|arena| arena == place.center()) && border < point {
            return vec3(1.0, 0.02, 0.02);
        }
    }
    if land.pieces.iter().any(|piece| is_near(piece.at.into(), 0.7)) {
        return vec3(1.0, 1.0, 0.1);
    }
    if land.pools.iter().any(|pool| pool.center.distance(at) < pool.radius) {
        return vec3(0.13, 0.05, 0.01);
    }
    let light = land
        .normal(at.x, at.y)
        .dot(vec3(-0.5, 0.75, -0.45).normalize())
        .max(0.0);
    let ground = |look: &Look| Vec3::from(look.ground.0).lerp(look.ground.1.into(), 0.6) * (0.3 + 0.7 * look.light);
    let ground = land.blend(at, ground) * (0.12 + light * light * light);
    let Some(water) = land.water(at).filter(|water| water.depth > 0.0) else {
        return ground;
    };
    let deep = vec3(0.0, 0.01, 0.04).lerp(vec3(0.0, 0.2, 0.2), (0.5 * water.flow.length()).min(1.0));
    vec3(0.05, 0.2, 0.28).lerp(deep, water.depth / WorldData::DEEPEST)
}

/// A picture file with three bytes per point, not compressed.
fn png<'a>(width: u32, rows: impl ExactSizeIterator<Item = &'a [u8]>) -> Vec<u8> {
    let height = rows.len() as u32;
    let raw: Vec<u8> = rows
        .flat_map(|row| std::iter::once(0).chain(row.iter().copied()))
        .collect();
    let sums = raw.iter().fold((1, 0), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65_521;
        (a, (a + b) % 65_521)
    });
    let mut packed = vec![0x78, 0x01];
    let last = raw.len().div_ceil(0xffff) - 1;
    for (index, part) in raw.chunks(0xffff).enumerate() {
        let length = part.len() as u16;
        packed.push(u8::from(index == last));
        packed.extend([length.to_le_bytes(), (!length).to_le_bytes()].concat());
        packed.extend(part);
    }
    packed.extend((sums.1 << 16 | sums.0).to_be_bytes());
    let check = |bytes: &[u8]| {
        !bytes.iter().fold(u32::MAX, |sum, byte| {
            let step = |sum: u32, _| sum >> 1 ^ (0xEDB8_8320 * (sum & 1));
            (0..8).fold(sum ^ u32::from(*byte), step)
        })
    };
    let head = [&width.to_be_bytes()[..], &height.to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
    let chunk = |(name, data): (&[u8; 4], &[u8])| {
        let body = [name, data].concat();
        [
            &(data.len() as u32).to_be_bytes(),
            &body[..],
            &check(&body).to_be_bytes(),
        ]
        .concat()
    };
    let chunks: [(&[u8; 4], &[u8]); 3] = [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &[])];
    let chunks = chunks.into_iter().flat_map(chunk);
    b"\x89PNG\r\n\x1a\n".iter().copied().chain(chunks).collect()
}
