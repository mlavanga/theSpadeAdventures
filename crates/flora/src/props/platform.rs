//! The platforms from which one swings.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_routes::Routes;

use super::straight;
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Ring, tint};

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
/// surface shows it per unit of the texture coordinates (`planks.repeat` in `surfaces.ron`).
pub(super) const PLANKS: (usize, f32, f32) = (13, 0.0391, 0.5);

/// Where the texture of a rope begins. Bark is dark close to 0, where a tree meets the ground.
const ROPE: f32 = 2.0;

/// Planks around a trunk on beams, closed from below, with ropes and here and there a railing. Where the ladder comes up there is a
/// hatch.
pub(super) fn platform(pen: &Pen, index: usize, parts: &mut Parts) {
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
        let [free, held] = ladder.beam(stop);
        let hook = [
            Ring {
                center: held,
                radius: 0.12,
                v: 0.0,
            },
            Ring {
                center: free,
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
        let surfaces = include_str!("../../../../assets/data/surfaces.ron");
        let coat = surfaces.split_once("planks: (repeat: ").unwrap().1;
        let repeat: f32 = coat.split_once(',').unwrap().0.parse().unwrap();
        assert_eq!(
            repeat, PLANKS.2,
            "`PLANKS` has to follow `planks.repeat` of surfaces.ron"
        );
    }
}
