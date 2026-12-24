//! Looking around by hand on a platform, for the next vine. Its trunk is always near, so half of the time it stands where the camera
//! wants to be.

use ts_contracts::Vine;

use super::*;

/// The first platform of the forest as it was on 24 December 2026: its trunk with the branches above it, and the hut beside it.
/// This crate does not know the forest of the game, so these numbers stay if that changes.
const FIRST_TRUNK: [([f32; 3], [f32; 3], f32); 8] = [
    ([0.0, -2.687, 77.0], [-0.024, 10.965, 77.023], 1.251),
    ([-0.024, 10.965, 77.023], [-0.111, 25.058, 77.104], 0.995),
    ([-0.049, 16.216, 77.046], [1.202, 17.071, 78.804], 0.218),
    ([1.202, 17.071, 78.804], [2.617, 17.698, 80.45], 0.156),
    ([-0.057, 17.527, 77.053], [-2.373, 18.356, 76.76], 0.197),
    ([-2.373, 18.356, 76.76], [-4.641, 19.175, 76.066], 0.149),
    ([-0.067, 19.216, 77.063], [-0.492, 20.084, 78.526], 0.205),
    ([-11.254, 6.222, 80.628], [-11.254, 7.922, 80.628], 2.99),
];
const FIRST_FLOOR: Floor = Floor {
    center: Vec3::new(0.0, 10.877, 77.0),
    radius: 3.4,
};
/// Where a hero stands who has climbed its ladder, and where one stands who has gone a step farther.
const LADDER: Vec3 = Vec3::new(0.0, 10.887, 79.136);
const BESIDE_LADDER: Vec3 = Vec3::new(0.0, 10.887, 79.6);
/// The ladder hangs on this beam.
const BEAM: [Vec3; 2] = [Vec3::new(0.0, 12.877, 79.136), Vec3::new(0.0, 13.877, 77.0)];

fn first_platform() -> Solids {
    let trunks = FIRST_TRUNK.map(|(a, b, radius)| Capsule::new(a.into(), b.into(), radius));
    Solids::new(280.0, 141, |_, _| -1.3, trunks.to_vec(), vec![FIRST_FLOOR])
}

/// A hero this far from the bark of a trunk of 1.3 m, who looks at it.
fn on_a_platform(away: f32) -> Place {
    let floor = Floor {
        center: Vec3::Y * 10.0,
        radius: 3.6,
    };
    let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 30.0, 1.3);
    let hero = standing(Vec3::new(0.0, 10.0, 1.3 + away));
    (plain(vec![trunk], vec![floor]), hero, None)
}

/// The solids, the hero, and the beam near his head.
type Place = (Solids, Seen, Option<[Vec3; 2]>);

/// Turns the view and remembers what was asked for.
struct Hand {
    name: String,
    shot: Shot,
    hero: Seen,
    /// Seconds from one picture to the next
    frame: f32,
    asked: f32,
    /// Seconds for which the hero has been hidden
    hidden: f32,
    last: Transform,
}

impl Hand {
    fn new(name: String, (solids, hero, beam): Place, frame: f32) -> Self {
        let mut shot = Shot::new(solids, &hero);
        shot.rig.beam = beam;
        let asked = shot.rig.yaw;
        let mut hand = Self {
            name,
            shot,
            hero,
            frame,
            asked,
            hidden: 0.0,
            last: Transform::default(),
        };
        hand.rest(1.0);
        hand
    }

    fn step(&mut self, orbit: f32) {
        let input = FrameInput {
            orbit: Vec2::X * orbit,
            ..default()
        };
        self.asked -= orbit;
        let Tuning {
            follow, swing, crowd, ..
        } = &self.shot.tuning;
        let (rig, solids) = (&mut self.shot.rig, &self.shot.solids);
        self.last = rig.step(solids, &self.hero, &input, self.frame, follow, swing, crowd);
        self.look();
    }

    /// What the player may expect of every picture.
    fn look(&mut self) {
        let (eye, ahead) = (self.last.translation, self.last.forward());
        let (name, steep) = (&self.name, self.shot.rig.steep);
        assert!(is_free(&self.shot.solids, eye), "{name}: {eye} is inside of something");
        let off = (ahead.x.atan2(ahead.z) - PI - self.asked + PI).rem_euclid(TAU) - PI;
        assert!(
            off.abs() < 1.0,
            "{name}: looks {off:.2} rad beside what the hand asked for"
        );
        let away = (eye - self.hero.soles).with_y(0.0).length();
        assert!(
            away > 0.999 || steep > 0.5,
            "{name}: {away:.2} m behind his neck, steep {steep:.2}"
        );
        let chest = self.hero.soles + Vec3::Y * 1.3;
        let hit = self.shot.solids.cast(&mut Nearby::default(), chest, eye - chest, 0.0);
        let is_behind_beam = self.shot.rig.beam.is_some_and(|[from, to]| {
            (0..100).map(|look| chest.lerp(eye, look as f32 / 100.0)).any(|place| {
                let along = (place - from).dot(to - from) / from.distance_squared(to);
                place.distance(from.lerp(to, along.clamp(0.0, 1.0))) < 0.12
            })
        });
        self.hidden = if hit.is_some() || is_behind_beam {
            self.hidden + self.frame
        } else {
            0.0
        };
        assert!(self.hidden < 0.301, "{name}: hidden for {:.2} s", self.hidden);
        // His head and his chest are in the picture, for a window of 16 : 9.
        let half = Vec2::new(16.0 / 9.0, 1.0) * (self.shot.tuning.lens.fov.to_radians() * 0.5).tan();
        for height in [1.2, 1.7] {
            let place = self.last.rotation.inverse() * (self.hero.soles + Vec3::Y * height - eye);
            let at = place.xy() / -place.z / half;
            assert!(
                place.z < -0.9 && at.abs().max_element() < 1.0,
                "{name}: {height} m above his soles he is at {at:.2}, {:.2} m before the camera",
                -place.z
            );
        }
    }

    fn rest(&mut self, seconds: f32) {
        (0..(seconds / self.frame) as u32).for_each(|_| self.step(0.0));
    }

    /// By this angle, positive to the right, at so many radians per second.
    fn turn(&mut self, angle: f32, rate: f32) {
        let steps = (angle.abs() / rate / self.frame).ceil();
        (0..steps as u32).for_each(|_| self.step(angle / steps));
    }

    /// Once around at every speed and in four jumps, to both sides.
    fn look_around(name: &str, place: impl Fn() -> Place) {
        // A picture 60, 30 and 15 times per second: other programs take their share, too.
        for frame in [1.0, 2.0, 4.0].map(|steps| steps * STEP_SECONDS) {
            for side in [1.0, -1.0] {
                let hand = |how: &str| {
                    let name = format!("{name}, {how}, {side}, {:.0} ms", frame * 1000.0);
                    Self::new(name, place(), frame)
                };
                for rate in [0.5, 2.0, 8.0] {
                    let mut hand = hand(&format!("{rate} rad/s"));
                    hand.turn(side * TAU, rate);
                    hand.rest(3.0);
                }
                // At once, as a script does, and as fast as a hand can
                for (rate, pause) in [(1e3, 0.5), (1e3, 3.0), (12.0, 3.0)] {
                    let mut hand = hand(&format!("four turns at {rate} rad/s and {pause} s each"));
                    for _ in 0..4 {
                        hand.turn(side * PI / 2.0, rate);
                        hand.rest(pause);
                    }
                }
            }
        }
        // The hand may begin where the trunk is already right beside the view.
        for begin in (0..24).map(|part| part as f32 / 24.0 * TAU) {
            for (side, rate) in [(1.0, 1.0), (-1.0, 1.0), (1.0, 2.0), (-1.0, 2.0)] {
                let (solids, hero, beam) = place();
                let hero = Seen { yaw: begin, ..hero };
                let name = format!("{name}, {rate} rad/s, {side}, from {begin:.1}");
                let mut hand = Self::new(name, (solids, hero, beam), STEP_SECONDS);
                hand.turn(side * TAU, rate);
                hand.rest(1.0);
            }
        }
    }
}

#[test]
fn looking_around_on_a_platform_shows_the_hero_and_where_the_hand_turns() {
    // The first one leans against the trunk.
    for away in [0.37, 0.6, 1.0, 1.3, 1.6, 2.1] {
        Hand::look_around(&format!("{away} m from the bark"), || on_a_platform(away));
    }
}

#[test]
fn looking_around_at_the_first_ladder_shows_the_hero_and_where_the_hand_turns() {
    for (name, soles) in [("at the ladder", LADDER), ("beside the ladder", BESIDE_LADDER)] {
        Hand::look_around(name, || (first_platform(), standing(soles), Some(BEAM)));
    }
}

#[test]
fn when_the_hero_leaves_it_no_longer_stays_where_the_player_has_turned_it() {
    let (_, hero, _) = on_a_platform(1.0);
    let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 90.0, 1.3);
    let mut hand = Hand::new(
        "climbing".into(),
        (plain(vec![trunk], vec![]), hero, None),
        STEP_SECONDS,
    );
    // Over his head, away from the trunk
    hand.turn(PI, 8.0);
    hand.rest(3.0);
    let (mut shot, mut hero, mut last) = (hand.shot, hand.hero, hand.last);
    let away = |eye: Vec3, soles: Vec3| (eye - soles).with_y(0.0).length();
    assert!(away(last.translation, hero.soles) < 1.0);
    hero.velocity = Vec3::Y * 4.0;
    for _ in 0..180 {
        hero.soles += hero.velocity * STEP_SECONDS;
        last = shot.step(&hero, &FrameInput::default());
    }
    let away = away(last.translation, hero.soles);
    assert!(away > 2.5, "{away} m behind him while he climbs");
}

#[test]
fn it_knows_the_beams_that_hold_the_ladders() {
    let realm = Realm {
        solids: first_platform(),
        places: default(),
    };
    let ladder = Vine::ladder(BEAM[0], 13.6);
    let vines = Vines(vec![Vine::new(Vec3::new(2.0, 14.0, 78.0), 8.0), ladder]);
    let beams = Beams::of(&realm, &vines);
    assert_eq!(beams.0, [BEAM]);
    assert_eq!(beams.near(BESIDE_LADDER), Some(BEAM));
    assert_eq!(beams.near(LADDER - Vec3::Y * 8.0), None, "he still climbs");
}

/// It changed from one side of the beam to the other within a fifth of a second, however slowly the hand turned.
#[test]
fn it_passes_the_beam_of_a_ladder_calmly() {
    for (name, soles) in [("at the ladder", LADDER), ("beside the ladder", BESIDE_LADDER)] {
        for side in [1.0, -1.0] {
            let place = (first_platform(), standing(soles), Some(BEAM));
            let mut hand = Hand::new(format!("{name}, {side}"), place, STEP_SECONDS);
            // Where the hero is in the picture, to the right of its middle, in halves of its width
            let across = |hand: &Hand| {
                let chest = hand.hero.soles + Vec3::Y * 1.2 - hand.last.translation;
                let at = hand.last.rotation.inverse() * chest;
                at.x / -at.z / (16.0 / 9.0 * (hand.shot.tuning.lens.fov.to_radians() * 0.5).tan())
            };
            for _ in 0..(TAU / 0.5 / STEP_SECONDS) as u32 {
                let (before, eye) = (across(&hand), hand.last.translation);
                hand.step(side * 0.5 * STEP_SECONDS);
                let is_cut = eye.distance(hand.last.translation) > 0.5;
                let speed = (across(&hand) - before).abs() / STEP_SECONDS;
                assert!(
                    is_cut || speed < 2.5,
                    "{name}, {side}: he flies through {speed:.1} halves of the picture a second"
                );
            }
        }
    }
}

/// After a victory or a defeat the camera circles slowly around the hero. A trunk in its way held it up, and it jerked back again and again.
#[test]
fn the_slow_circle_at_the_end_gets_past_the_trunk() {
    for away in [0.6, 1.0, 1.6, 2.1] {
        for turned_by_hand in [false, true] {
            let mut hand = Hand::new("the end".into(), on_a_platform(away), STEP_SECONDS);
            if turned_by_hand {
                hand.turn(0.9, 2.0);
                hand.rest(2.0);
            }
            let (mut shot, mut hero) = (hand.shot, hand.hero);
            hero.is_over = true;
            let (mut last, mut turned, mut backs) = (shot.rig.yaw, 0.0, 0);
            for _ in 0..60 * 60 {
                shot.step(&hero, &FrameInput::default());
                let step = (shot.rig.yaw - last + PI).rem_euclid(TAU) - PI;
                backs += u32::from(step < -0.05);
                (last, turned) = (shot.rig.yaw, turned + step);
            }
            assert!(
                backs == 0 && turned > TAU,
                "{away} m from the bark, turned by hand before {turned_by_hand}: {turned:.2} rad in a minute, jerked back {backs} times"
            );
        }
    }
}
