//! The reward for the whole game: the seeds are planted, and light wakes in the roots of the great Ceiba and climbs into its crown.
//!
//! It is calm and warm. Everything that shines lies on the wood, on the ground or behind the hero, so that he and the tree can be
//! seen in it all the time. It goes on behind the last page and fades by itself.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_collision::Nearby;
use ts_contracts::Realm;

use super::cloud::{Mote, Pose};
use super::looks::{GOLD, LIME, Show, floor, smooth};
use super::sprite::{Canvas, Ink, Shape};

/// The light in the wood.
const SAP: Ink = Ink::light(2.3, 1.35, 0.36);
/// The light around the trunk.
const DAWN: Ink = Ink::light(1.0, 0.56, 0.17);

/// Points of a vein on its way to the trunk, and up the trunk.
const ALONG: usize = 10;
const UP: usize = 36;
const POINTS: usize = ALONG + UP;

/// Height of a point above the foot of the trunk: close together as far as the hero can see, then farther apart.
fn rung(number: usize) -> f32 {
    let number = number as f32;
    0.15 + 0.45 * number + 0.03 * (number - 20.0).max(0.0) * number
}

/// Where a vein runs.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// Around the trunk, 0 towards the seeds.
    angle: f32,
    /// By how much it turns away from there on its way up.
    aside: f32,
    /// Number of its first point. One that begins at the foot of the trunk wakes when the light on the ground has come there, and a fork
    /// when the light in the other vein has.
    first: usize,
    width: f32,
}

#[derive(Debug)]
struct Vein {
    plan: Plan,
    points: [Vec3; POINTS],
    /// Metres from the seeds to each point.
    far: [f32; POINTS],
}

#[derive(Debug)]
pub(crate) struct Awakening {
    age: f32,
    heart: Vec3,
    /// Foot of the trunk's axis, and the direction from there to the seeds.
    axis: Vec3,
    out: Vec3,
    plans: Vec<Plan>,
    veins: Vec<Vein>,
}

impl Awakening {
    const LASTS: f32 = 32.0;
    const FADES: f32 = 9.0;
    /// Metres that the light climbs in a second.
    const PACE: f32 = 3.6;
    /// The roots of the tree end within so many metres from its axis.
    const REACH: f32 = 12.0;

    pub fn new(realm: &Realm, nearby: &mut Nearby) -> Self {
        let heart = realm.places.heart;
        // The landmark in the middle of the trunk
        let near = realm.places.landmarks.iter().map(|landmark| landmark.center);
        let near = near.min_by(|a, b| a.distance(heart).total_cmp(&b.distance(heart)));
        let axis = near.filter(|center| (1.0..20.0).contains(&center.distance(heart)));
        let axis = axis.unwrap_or(heart - Vec3::Z);
        let mut awakening = Self {
            age: 0.0,
            heart,
            axis,
            out: (heart - axis).with_y(0.0).normalize_or(Vec3::Z),
            plans: Vec::new(),
            veins: Vec::new(),
        };
        awakening.plan(realm, nearby);
        awakening.veins.reserve_exact(awakening.plans.len());
        awakening
    }

    /// The veins follow the crests of the great roots, where everybody can see them, and one climbs up behind the seeds.
    fn plan(&mut self, realm: &Realm, nearby: &mut Nearby) {
        const PARTS: usize = 96;
        /// Parts on both sides that a crest stands out from
        const WIDE: usize = 6;
        let angle = |part: usize| TAU * part as f32 / PARTS as f32 - TAU / 2.0;
        let wide: [f32; PARTS] = std::array::from_fn(|part| self.bark(realm, nearby, angle(part), 1.2));
        let beside = |part: usize, by: usize| [wide[(part + PARTS - by) % PARTS], wide[(part + by) % PARTS]];
        let is_crest = |part: &usize| {
            let [left, right] = beside(*part, WIDE);
            wide[*part] > 1.08 * left.max(right)
                && (1..WIDE).all(|by| {
                    let [left, right] = beside(*part, by);
                    left <= wide[*part] && right < wide[*part]
                })
        };
        let mut crests: Vec<f32> = (0..PARTS).filter(is_crest).map(angle).collect();
        if crests.is_empty() {
            crests = vec![0.4, -0.4, 1.0, -1.0, 1.7, -1.7];
        }
        crests.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let vein = |angle, aside, first, width| Plan {
            angle,
            aside,
            first,
            width,
        };
        self.plans.push(vein(0.0, 0.0, 0, 0.26));
        self.plans.push(vein(0.0, 0.20, ALONG + 3, 0.17));
        for (number, angle) in crests.into_iter().filter(|angle| angle.abs() < 2.1).enumerate() {
            let first = if number < 2 { 0 } else { ALONG };
            self.plans.push(vein(angle, 0.0, first, 0.30));
            self.plans.push(vein(angle, -0.26, ALONG + 4 + number % 3, 0.19));
            self.plans.push(vein(angle, 0.28, ALONG + 7 - number % 3, 0.17));
        }
    }

    /// Direction from the trunk at an angle, 0 towards the seeds.
    fn away(&self, angle: f32) -> Vec3 {
        Quat::from_rotation_y(angle) * self.out
    }

    /// From the axis of the trunk to its bark at an angle and a height.
    fn bark(&self, realm: &Realm, nearby: &mut Nearby, angle: f32, height: f32) -> f32 {
        let away = self.away(angle);
        let from = self.axis + away * Self::REACH + Vec3::Y * height;
        let hit = realm.solids.cast(nearby, from, -away * Self::REACH, 0.05);
        hit.map_or(4.0, |hit| Self::REACH * (1.0 - hit.time))
    }

    /// From the seeds over the ground to the trunk, and then up along the bark.
    fn grow(&self, realm: &Realm, nearby: &mut Nearby, plan: Plan) -> Vein {
        let seed = 7.0 * plan.angle;
        let turn = |up: usize| {
            let height = rung(up);
            let bend = 0.022 * libm::sinf(1.1 * height + seed) + 0.012 * libm::sinf(2.7 * height + 2.0 * seed);
            let aside = smooth(0.0, 13.0, (up + ALONG) as f32 - plan.first as f32);
            plan.angle + bend * (1.0 + 0.25 * height).min(4.0) + plan.aside * aside
        };
        let mut wide = [0.0; UP];
        for (up, wide) in wide.iter_mut().enumerate() {
            *wide = self.bark(realm, nearby, turn(up), rung(up));
        }
        // In a gentle curve instead of over every knot
        let smoothed = |up: usize| {
            let around = &wide[up.saturating_sub(1)..(up + 2).min(UP)];
            around.iter().sum::<f32>() / around.len() as f32 + 0.12
        };
        let climb = |up: usize| self.axis + self.away(turn(up)) * smoothed(up) + Vec3::Y * rung(up);
        let foot = climb(0);
        let way = foot - self.heart;
        let side = way.cross(Vec3::Y).normalize_or_zero();
        let mut points = [self.heart; POINTS];
        for (i, point) in points.iter_mut().enumerate() {
            if let Some(up) = i.checked_sub(ALONG) {
                *point = climb(up);
            } else {
                let share = i as f32 / ALONG as f32;
                let bend = 0.28 * libm::sinf(share * 7.0 + seed) + 0.10 * libm::sinf(share * 17.0 + seed);
                let at = self.heart + way * share + side * bend * smooth(0.0, 0.3, share) * smooth(1.0, 0.7, share);
                let at = at.with_y(self.heart.y.max(foot.y) + 1.5);
                let hit = realm.solids.cast(nearby, at, Vec3::NEG_Y * 5.0, 0.05);
                *point = hit.map_or(at.with_y(self.heart.y), |hit| at + Vec3::Y * (0.08 - 5.0 * hit.time));
            }
        }
        let mut far = [0.0; POINTS];
        for i in 1..POINTS {
            far[i] = far[i - 1] + points[i].distance(points[i - 1]);
        }
        Vein { plan, points, far }
    }

    /// Goes on for a step and draws it. Says whether there is still something to see.
    pub fn go_on(&mut self, step: f32, show: &mut Show, canvas: &mut Canvas, realm: &Realm) -> bool {
        self.age += step;
        // One in every frame, so that none of them takes long.
        if let Some(plan) = self.plans.get(self.veins.len()) {
            let vein = self.grow(realm, &mut show.nearby, *plan);
            self.veins.push(vein);
        }
        let (age, now) = (self.age, canvas.now);
        let fade = 1.0 - smooth(Self::LASTS - Self::FADES, Self::LASTS, age);

        // The signs on the ground around the seeds, and one wave that runs out from them
        let signs = 0.5 * smooth(0.0, 1.2, age) * fade;
        let seeds = self.heart + Vec3::Y * 0.02;
        floor(
            canvas,
            Some(realm),
            Shape::Circle,
            seeds,
            2.3,
            0.05 * age,
            0.0,
            0.0,
            SAP.at(signs),
        );
        let wave = age / 2.6;
        if wave < 1.0 {
            let ink = SAP.at(0.5 * (1.0 - wave));
            floor(
                canvas,
                Some(realm),
                Shape::Ring,
                seeds,
                0.4 + 4.6 * wave,
                0.0,
                wave,
                0.2,
                ink,
            );
        }

        for (number, vein) in self.veins.iter().enumerate() {
            let head = age * Self::PACE;
            for i in vein.plan.first..POINTS - 1 {
                let (from, to) = (vein.points[i], vein.points[i + 1]);
                let (begin, end) = (vein.far[i], vein.far[i + 1]);
                let share = ((head - begin) / (end - begin).max(0.01)).clamp(0.0, 1.0);
                if share == 0.0 {
                    break;
                }
                let way = (to - from) * share;
                // They get thinner on their way up, and the light at their tip is the brightest.
                let width = vein.plan.width * (1.0 - 0.5 * i as f32 / POINTS as f32);
                let tip = 1.0 + 1.1 * (1.0 - (head - begin) / 2.5).clamp(0.0, 1.0);
                canvas.line(
                    Shape::Vein,
                    from - way * 0.25,
                    from + way * 1.25,
                    width,
                    now * 0.9,
                    1.2 * i as f32 + 11.0 * number as f32,
                    SAP.at(0.75 * tip * fade),
                );
            }
        }

        // The trunk itself glows, from its foot upwards. The light leans against the roots, so that they do not cut it off, and it steps
        // back when the eye comes close to it.
        let toward = (canvas.eye - self.axis).with_y(0.0);
        let near = smooth(9.5, 14.0, toward.length());
        let toward = toward.normalize_or(self.out);
        let side = Vec3::Y.cross(toward);
        for (far, height, size, light) in [
            (8.9, 4.2, Vec2::new(5.6, 4.4), 0.32),
            (7.0, 9.5, Vec2::new(5.6, 6.0), 0.24),
            (6.0, 17.0, Vec2::new(5.8, 8.0), 0.24),
            (6.0, 28.0, Vec2::new(6.4, 11.0), 0.22),
        ] {
            let risen = smooth(0.0, 2.4, age - 0.8 * height / Self::PACE - 0.2);
            let breath = 0.92 + 0.08 * libm::sinf(1.3 * now + height);
            let at = self.axis + toward * far + Vec3::Y * height;
            let ink = DAWN.at(light * risen * breath * near * fade);
            canvas.plane(Shape::Glow, at, side * size.x, Vec3::Y * size.y, 0.0, 0.0, ink);
        }

        // Small lights rise around the trunk, and leaves come down.
        let (axis, risen) = (self.axis, smooth(0.6, 3.0, age) * fade);
        let (out, side) = (self.out, self.out.cross(Vec3::Y));
        let is_time = |rate: f32, chance: f32| u32::from(chance < rate);
        let chance = show.dice.unit();
        show.spray(1 + is_time(0.4, chance), |dice| {
            let turn = dice.range(-1.5, 1.5);
            let away = out * libm::cosf(turn) + side * libm::sinf(turn);
            Mote {
                at: axis + away * dice.range(5.0, 8.4) + Vec3::Y * dice.range(0.0, 3.0),
                velocity: away.cross(Vec3::Y) * dice.range(-0.5, 0.5) + Vec3::Y * dice.range(0.8, 2.6),
                swirl: dice.range(-0.6, 0.6),
                lasts: dice.range(2.0, 3.6),
                size: Vec2::splat(dice.range(0.03, 0.09)),
                grows: 0.6,
                spin: dice.range(2.0, 6.0),
                ink: dice.pick(&[GOLD, GOLD.at(0.7), LIME.at(0.7)]).at(risen),
                ..default()
            }
        });
        let chance = show.dice.unit();
        show.spray(is_time(0.1 * risen, chance), |dice| {
            let away = Quat::from_rotation_y(dice.unit() * TAU) * Vec3::X;
            Mote {
                shape: Shape::Leaf,
                pose: Pose::Tumbling,
                at: axis + out * 8.0 + away * dice.range(0.5, 5.0) + Vec3::Y * dice.range(5.0, 8.0),
                velocity: away * 0.4 - Vec3::Y * dice.range(0.7, 1.3),
                swirl: dice.range(-0.8, 0.8),
                lasts: dice.range(4.0, 6.0),
                size: Vec2::new(0.05, 0.095) * dice.range(0.8, 1.3),
                turn: dice.angle(),
                spin: dice.range(-1.6, 1.6),
                ink: dice.pick(&[Ink::solid(0.85, 0.60, 0.14), Ink::solid(0.45, 0.60, 0.14)]),
                seed: dice.unit(),
                floor: axis.y - 0.6,
                ..default()
            }
        });
        age < Self::LASTS
    }
}

#[cfg(test)]
mod tests {
    use ts_collision::{Capsule, Solids};
    use ts_contracts::{Landmark, Places};

    use super::*;

    /// A great tree with eight roots on even ground. The seeds are planted between two of them.
    fn tree(roots: usize) -> Realm {
        let root = |number: usize| {
            let away = Quat::from_rotation_y(TAU * (number as f32 + 0.5) / roots as f32) * Vec3::Z;
            Capsule::new(away * 10.0, away * 4.4 + Vec3::Y * 9.0, 0.5)
        };
        let mut wood: Vec<Capsule> = (0..roots).map(root).collect();
        wood.push(Capsule::new(Vec3::NEG_Y, Vec3::Y * 60.0, 4.5));
        let landmark = Landmark {
            name: "luogo-ceiba",
            center: Vec3::ZERO,
            radius: 12.0,
        };
        Realm {
            solids: Solids::new(100.0, 11, |_, _| 0.0, wood, Vec::new()),
            places: Places {
                heart: Vec3::Z * 8.8,
                landmarks: vec![landmark],
                ..default()
            },
        }
    }

    #[test]
    fn the_light_climbs_the_tree_along_its_roots() {
        for roots in [8, 0] {
            let (realm, mut nearby) = (tree(roots), Nearby::default());
            let awakening = Awakening::new(&realm, &mut nearby);
            let starts: Vec<f32> = awakening.plans.iter().map(|plan| plan.angle).collect();
            if roots > 0 {
                for angle in [-0.5, 0.5].map(|side| side * TAU / roots as f32) {
                    let is_there = starts.iter().any(|start| (start - angle).abs() < 0.07);
                    assert!(is_there, "nothing on the root at {angle}: {starts:?}");
                }
            }
            for plan in &awakening.plans {
                let Vein { points, far, .. } = awakening.grow(&realm, &mut nearby, *plan);
                assert_eq!(points[0].with_y(0.0), realm.places.heart, "it begins at the seeds");
                assert!(points.iter().all(|point| point.is_finite() && point.y > 0.0));
                assert!(far.is_sorted(), "{plan:?}");
                for point in &points[ALONG..] {
                    let wide = point.with_y(0.0).length();
                    // On the bark, neither in the wood nor far in front of it
                    assert!((4.5..11.0).contains(&wide), "{plan:?}: {point}");
                }
                assert!(points[ALONG..].is_sorted_by_key(|point| point.y), "{plan:?}");
                assert!(points[POINTS - 1].y > 25.0);
            }
        }
    }
}
