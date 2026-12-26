//! Flights from the lord of a zone. The key leads where the camera looks. So whoever has turned the view away from him and runs keeps it in his
//! hand, whatever stops him for a moment.

use std::f32::consts::FRAC_PI_2;

use ts_collision::Mover;

use super::*;

const LORD: Shape = Shape {
    radius: 1.3,
    height: 4.6,
    ..Shape::HERO
};

/// What stops him on his way.
#[derive(Clone, Copy, Debug)]
enum Halt {
    /// The player lets go of the key for so many seconds.
    Rest(f32),
    /// He is thrown away from the lord, or towards him, and stunned for half a second. The player still holds the key.
    Blow(f32),
    /// To this side of where he runs, in radians
    Roll(f32),
}

/// He stands before the lord, turns the view away by hand, runs after a pause, and is stopped after so many seconds.
#[derive(Clone, Copy, Debug)]
struct Flight {
    near: f32,
    turn: f32,
    turning: f32,
    pause: f32,
    halt: Option<(f32, Halt)>,
    /// So far beside his way stands a trunk.
    trunk: Option<f32>,
    is_calm: bool,
}

impl Flight {
    /// How far away from the lord, who walks after him, he is six seconds later.
    fn fly(&self, is_known: bool) -> f32 {
        let trunks = self.trunk.map(|aside| trunk(aside, 6.0, 0.8));
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(trunks.into_iter().collect(), vec![]), &hero);
        shot.is_calm = self.is_calm;
        let (mut nearby, mut mover) = (Nearby::default(), Mover::at(Shape::HERO, Vec3::ZERO));
        let mut lord = Vec3::NEG_Z * self.near;
        hero.lord = is_known.then_some((lord, Vec3::ZERO));
        shot.rig.foes = vec![foe(LORD, lord)];
        let mut eye = shot.rest(&hero, 1.5);
        let (mut pace, mut thrown, mut roll) = (Vec3::ZERO, Vec3::ZERO, None);
        for step in 0..60 * 6 {
            let time = step as f32 * STEP_SECONDS;
            let apart = (mover.feet - lord).with_y(0.0);
            let speed = apart.normalize() * if apart.length() > 3.0 { 4.5 } else { 0.0 };
            lord += speed * STEP_SECONDS;
            let ahead = eye.forward().with_y(0.0).normalize();
            let running = time - self.turning - self.pause;
            let halt = self.halt.map(|(at, halt)| (running - at, halt));
            (hero.wish, hero.way) = (if running < 0.0 { Vec3::ZERO } else { ahead }, Way::Free);
            let mut is_free = true;
            match halt {
                Some((since, Halt::Rest(seconds))) if (0.0..seconds).contains(&since) => hero.wish = Vec3::ZERO,
                Some((since, Halt::Blow(speed))) if (0.0..0.5).contains(&since) => {
                    is_free = false;
                    if since < STEP_SECONDS {
                        thrown = apart.normalize() * speed;
                    }
                }
                Some((since, Halt::Roll(side))) if (0.0..0.42).contains(&since) => {
                    let way = *roll.get_or_insert(Quat::from_rotation_y(side) * ahead);
                    (hero.wish, hero.way) = (way, Way::Dash);
                }
                _ => {}
            }
            // As `ts_player` moves him
            let wanted = if is_free { hero.wish * 6.0 } else { Vec3::ZERO };
            pace += (wanted - pace).clamp_length_max(45.0 * STEP_SECONDS);
            thrown -= thrown.clamp_length_max(20.0 * STEP_SECONDS);
            let way = match hero.way {
                Way::Dash => hero.wish * 9.5,
                _ => pace + thrown,
            };
            mover.walk(&shot.solids, &mut nearby, way);
            (hero.soles, hero.velocity) = (mover.feet, mover.velocity);
            hero.lord = is_known.then_some((lord, speed));
            shot.rig.foes = vec![Foe {
                velocity: speed - mover.velocity,
                ..foe(LORD, lord)
            }];
            let is_turning = time < self.turning;
            let orbit = if is_turning {
                self.turn / self.turning * STEP_SECONDS
            } else {
                0.0
            };
            let input = FrameInput {
                orbit: Vec2::X * orbit,
                ..default()
            };
            eye = shot.step(&hero, &input);
        }
        mover.feet.distance(lord)
    }

    /// All that differ in how he turns round.
    fn all(halt: Option<(f32, Halt)>, trunk: Option<f32>) -> impl Iterator<Item = Self> {
        let ways = [(3.5, PI), (3.5, 2.0), (8.0, PI), (5.0, 2.6)];
        let times = [(0.2, 0.0), (0.3, 0.3), (0.2, 0.5)];
        let all = ways.into_iter().flat_map(move |way| times.map(|time| (way, time)));
        all.flat_map(move |((near, turn), (turning, pause))| {
            [false, true].map(|is_calm| Self {
                near,
                turn,
                turning,
                pause,
                halt,
                trunk,
                is_calm,
            })
        })
    }
}

/// He gets as far as with a camera that does not know of the lord. Before, it swung back to the lord at every halt, and the same key led him
/// there.
#[test]
fn whatever_stops_him_on_his_flight_the_view_stays_in_his_hand() {
    let halts = [
        Halt::Rest(0.1),
        Halt::Rest(0.3),
        Halt::Rest(0.8),
        Halt::Blow(8.0),
        Halt::Blow(-7.0),
        Halt::Roll(0.0),
        Halt::Roll(FRAC_PI_2),
        Halt::Roll(-FRAC_PI_2),
    ];
    let halts = halts
        .into_iter()
        .flat_map(|halt| [0.5, 1.4].map(|at| (Some((at, halt)), None)));
    // A trunk that turns him aside is no change of his mind.
    let trunks = [None, Some(0.0), Some(0.4), Some(-0.8)].map(|trunk| (None, trunk));
    for (halt, trunk) in halts.chain(trunks) {
        let (mut most, mut all, mut number) = (0.0_f32, 0.0, 0.0);
        for flight in Flight::all(halt, trunk) {
            let (nobody, lord) = (flight.fly(false), flight.fly(true));
            assert!(
                trunk.is_some() || lord > nobody - 1.0,
                "{lord:.1} m away instead of {nobody:.1}: {flight:?}"
            );
            (most, all, number) = (most.max(nobody - lord), all + nobody - lord, number + 1.0);
        }
        println!(
            "{halt:?}, trunk {trunk:?}: {:.2} m lost on average, {most:.1} at most",
            all / number
        );
        assert!(all / number < 0.5, "{halt:?}, trunk {trunk:?}: {}", all / number);
    }
}

/// Seconds after which he sees the lord again who has run away from him for a while. `then` says where he goes and how far he turns the view in
/// each step, from the seconds since and from the way to the lord.
fn sees_him_again(then: impl Fn(f32, Vec3) -> (Vec3, f32), is_calm: bool) -> f32 {
    const FLEES: f32 = 1.5;
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.is_calm = is_calm;
    let mut lord = Vec3::NEG_Z * 6.0;
    let mut eye = shot.rest(&hero, 1.0);
    for step in 0..60 * 12 {
        let since = step as f32 * STEP_SECONDS - FLEES;
        let ahead = eye.forward().with_y(0.0).normalize();
        let to_him = (lord - hero.soles).with_y(0.0);
        if since > 0.0 && ahead.angle_between(to_him) < 0.6 {
            return since;
        }
        let (wish, orbit) = if since >= 0.0 {
            then(since, to_him)
        } else {
            (
                ahead,
                if since < 0.25 - FLEES {
                    PI * 4.0 * STEP_SECONDS
                } else {
                    0.0
                },
            )
        };
        let speed = to_him.normalize() * if to_him.length() > 3.0 { -4.5 } else { 0.0 };
        lord += speed * STEP_SECONDS;
        (hero.wish, hero.velocity) = (wish, wish * 6.0);
        hero.soles += hero.velocity * STEP_SECONDS;
        hero.lord = Some((lord, speed));
        shot.rig.foes = vec![Foe {
            velocity: speed - hero.velocity,
            ..foe(LORD, lord)
        }];
        let input = FrameInput {
            orbit: Vec2::X * orbit,
            ..default()
        };
        eye = shot.step(&hero, &input);
    }
    f32::INFINITY
}

#[test]
fn whoever_stops_running_away_sees_the_lord_again() {
    for is_calm in [false, true] {
        // So long takes half a turn in the calm view, which never turns fast.
        let more = if is_calm { 3.0 } else { 0.0 };
        let stands = sees_him_again(|_, _| (Vec3::ZERO, 0.0), is_calm);
        let to_strike = |_: f32, to_him: Vec3| (to_him.normalize() * f32::from(u8::from(to_him.length() > 3.0)), 0.0);
        let comes_back = sees_him_again(to_strike, is_calm);
        // By hand he turns it only until the lord is at the edge of the picture, and runs on.
        let by_hand = |since: f32, to_him: Vec3| {
            let is_turning = since < 0.25;
            (
                -to_him.normalize(),
                if is_turning { 2.2 * 4.0 * STEP_SECONDS } else { 0.0 },
            )
        };
        let looks = sees_him_again(by_hand, is_calm);
        println!("calm {is_calm}: stands {stands:.1} s, comes back {comes_back:.1} s, turns the view {looks:.1} s");
        assert!((1.0..2.6 + more).contains(&stands), "{stands}");
        assert!(comes_back < 1.5 + more, "{comes_back}");
        assert!((0.2..1.5).contains(&looks), "{looks}");
    }
}
