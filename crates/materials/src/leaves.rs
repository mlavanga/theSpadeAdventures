//! The tests of `leaves.wesl`. They compile the shader itself, so they say how leaves move in the game, and not how a copy of the formula does.

use bevy::math::{Vec2, Vec3, Vec4, vec2, vec3, vec4};

use super::coat::{Wind, coats};
use super::light::Light;

/// What WGSL has and Rust does not, and then the shader.
#[expect(non_camel_case_types, reason = "these are the names in WGSL")]
#[expect(clippy::needless_return, reason = "WGSL needs it")]
mod shader {
    use super::{Vec2, Vec3, Vec4, vec2, vec3, vec4};

    pub trait Number {
        type Two;
        type Three;
        type Four;
    }

    impl Number for f32 {
        type Two = Vec2;
        type Three = Vec3;
        type Four = Vec4;
    }

    type vec2<T> = <T as Number>::Two;
    type vec3<T> = <T as Number>::Three;
    type vec4<T> = <T as Number>::Four;

    fn sin(x: f32) -> f32 {
        x.sin()
    }

    fn round(x: f32) -> f32 {
        x.round_ties_even()
    }

    fn floor(x: f32) -> f32 {
        x.floor()
    }

    #[expect(non_snake_case, reason = "the name in WGSL")]
    fn inverseSqrt(x: f32) -> f32 {
        x.sqrt().recip()
    }

    fn max(a: f32, b: f32) -> f32 {
        a.max(b)
    }

    fn min(a: f32, b: f32) -> f32 {
        a.min(b)
    }

    fn mix(a: f32, b: f32, share: f32) -> f32 {
        a + (b - a) * share
    }

    fn select(otherwise: f32, then: f32, is: bool) -> f32 {
        if is { then } else { otherwise }
    }

    include!("leaves.wesl");

    pub fn picture(uv: Vec2, number: f32) -> Vec2 {
        plant(uv, number)
    }

    pub fn drawn(away: f32) -> f32 {
        from_afar(away * away)
    }

    pub fn strength(gusts: Vec4, at: Vec2, time: f32) -> f32 {
        gust(gusts, at.x, at.y, time)
    }

    pub fn moved([wind, gusts]: [Vec4; 2], point: Vec3, uv: Vec2, number: f32, time: f32) -> Vec3 {
        sway(wind, gusts, point, hang(uv, number), time)
    }

    pub fn spot([wind, gusts]: [Vec4; 2], at: Vec2, time: f32) -> Vec2 {
        stir(wind, gusts, at.x, at.y, time)
    }
}

/// Where the forest lets every card begin, as a share of the height of its picture from above.
fn foot() -> f32 {
    let forest = include_str!("../../flora/src/geometry/outlines.rs");
    let line = forest
        .lines()
        .find_map(|line| line.trim().strip_prefix("pub(super) const FOOT: f32 = "));
    line.unwrap().trim_end_matches(';').parse().unwrap()
}

#[test]
fn from_afar_a_twig_is_drawn_whole_but_without_a_rim() {
    // Close to the eye the shader takes the larger one of this and how much the twig faces the eye.
    assert!((0..=19).all(|away| shader::drawn(away as f32) <= 0.0));
    assert!((40..=700).all(|away| (1.0..=1.5).contains(&shader::drawn(away as f32))));
}

/// The number of a picture as it gets from the mesh to the shader.
fn number(leaf: u8) -> f32 {
    f32::from(leaf) / 255.0
}

/// How far a corner of a leaf is moved at many places of the forest and at many moments of the hour after which the time begins anew.
fn moves(uv: Vec2, leaf: u8) -> impl Iterator<Item = f32> {
    let wind = Light::new(coats().leaves).wind();
    (0..40_000).map(move |i| {
        let share = |every: f32| (i as f32 / every).fract();
        let point = vec3(share(7.13) - 0.5, 0.1 * share(3.7), share(11.9) - 0.5) * 700.0;
        shader::moved(wind, point, uv, number(leaf), 3600.0 * share(40_000.0)).length()
    })
}

#[test]
fn the_foot_of_a_card_stands_still_and_no_tip_moves_more_than_17_cm() {
    for leaf in 0..16 {
        // The stem of a frond in the crown of a tree fern begins a little higher in the picture than cards do.
        for stands in [foot(), 0.924] {
            assert!(
                moves(vec2(0.3, stands), leaf).all(|way| way == 0.0),
                "leaf {leaf} at {stands}"
            );
        }
        // No picture reaches higher than its upper edge.
        let tip = moves(vec2(0.3, 0.0), leaf).fold(0.0, f32::max);
        assert!(tip <= 0.17, "leaf {leaf}: {tip} m");
    }
}

/// Not only where the test above looks: a bough bends by its whole reach at most, and a leaf by its own.
#[test]
fn no_leaf_can_fly_farther_than_the_limit() {
    let Wind { bough, leaf, gusts, .. } = coats().wind;
    assert!((bough.reach + leaf.reach) * gusts.strong <= 0.17);
    let still = Light::new(coats().leaves).wind();
    let alone = |reach: Vec2| [vec4(reach.x, still[0].y, reach.y, still[0].w), still[1]];
    for reach in [Vec2::X, Vec2::Y] {
        let way = |i: u32| {
            let share = |every: f32| (i as f32 / every).fract();
            let point = vec3(share(7.13), share(3.7), share(11.9)) * 50.0;
            shader::moved(alone(reach), point, Vec2::ZERO, number(4), 3600.0 * share(40_000.0)).length()
        };
        let most = (0..40_000).map(way).fold(0.0, f32::max);
        assert!((0.9..=1.0).contains(&most), "{most} times its reach");
    }
}

/// The clock of the shaders begins anew after an hour. The leaves must not jump there.
#[test]
fn the_wind_comes_round_within_an_hour() {
    let wind = Light::new(coats().leaves).wind();
    for step in 0..1000 {
        let point = vec3(
            step as f32 * 0.7 - 350.0,
            step as f32 * 0.03,
            step as f32 * -0.61 + 300.0,
        );
        let [first, last] = [0.0, 3600.0].map(|time| shader::moved(wind, point, Vec2::ZERO, number(4), time));
        assert!(first.distance(last) < 0.002, "{first} and {last}");
    }
}

/// Neighbouring corners of the ground are metres apart. If the spots of light trembled like leaves, they would twitch between them.
#[test]
fn spots_of_light_move_with_the_boughs_and_do_not_tremble() {
    let wind = Light::new(coats().leaves).wind();
    let (mut most, mut quickest) = (0.0_f32, 0.0_f32);
    for step in 0..20_000 {
        let at = vec2(step as f32 * 0.37, step as f32 * -0.23);
        let time = step as f32 * 0.171;
        let [here, soon] = [time, time + 1.0 / 60.0].map(|time| shader::spot(wind, at, time));
        most = most.max(here.length());
        quickest = quickest.max(here.distance(soon) * 60.0);
    }
    assert!((0.08..0.15).contains(&most), "{most} m");
    assert!(quickest < 0.3, "{quickest} m/s");
}

/// The tips of a twig: they move a hand's breadth in a gust, and between two gusts only a little.
#[test]
fn a_gust_bends_twigs_and_hardly_moves_a_cushion() {
    let most = |leaf: u8| moves(Vec2::ZERO, leaf).fold(0.0, f32::max);
    for twig in [0, 4, 5, 6, 7] {
        assert!(most(twig) > 0.14, "twig {twig}: {} m", most(twig));
    }
    let mean = moves(Vec2::ZERO, 4).sum::<f32>() / moves(Vec2::ZERO, 4).count() as f32;
    assert!((0.03..0.07).contains(&mean), "{mean} m on average");
    // Clover is 15 to 28 cm high.
    assert!(most(13) < 0.04, "{} m", most(13));
}

#[test]
fn gusts_run_with_the_wind_and_change_its_strength() {
    let wind = &coats().wind;
    let [_, gusts] = Light::new(coats().leaves).wind();
    let ahead = Vec2::from(wind.to).normalize();
    let (mut low, mut high) = (f32::MAX, 0.0_f32);
    for step in 0..4000 {
        let at = vec2(step as f32 * 0.37, step as f32 * -0.23);
        let time = step as f32 * 0.41;
        let here = shader::strength(gusts, at, time);
        // Three seconds later the same gust is as many metres farther.
        let later = shader::strength(gusts, at + ahead * (3.0 * wind.gusts.speed), time + 3.0);
        assert!((here - later).abs() < 0.01, "{here} becomes {later} on its way");
        (low, high) = (low.min(here), high.max(here));
    }
    let [low, high] = [low, high].map(|strength| strength * wind.gusts.strong);
    assert!(
        (low - wind.gusts.weak).abs() < 0.01 && (high - wind.gusts.strong).abs() < 0.01,
        "{low} to {high}"
    );
}

/// The picture has four leaves in a row and repeats: 16 to 31 show the same leaves, but they have fallen.
#[test]
fn what_has_fallen_looks_the_same_and_lies_still() {
    for leaf in 0..16 {
        let uv = vec2(0.3, 0.2);
        let [hanging, fallen] = [leaf, leaf + 16].map(|leaf| shader::picture(uv, number(leaf)));
        assert!(
            hanging.distance(fallen - Vec2::Y) < 1e-5,
            "{leaf}: {hanging} and {fallen}"
        );
        assert!(moves(uv, leaf).any(|way| way > 0.0), "{leaf} hangs still");
        assert!(moves(uv, leaf + 16).all(|way| way == 0.0), "{leaf} moves on the ground");
    }
}

/// A leaf and its shadow are drawn by two shaders. If they asked for the wind in different ways, leaves would leave their shadows.
#[test]
fn a_leaf_and_its_shadow_are_moved_by_the_same_wind() {
    let [picture, shadow] = [include_str!("surface.wesl"), include_str!("surface_shadow.wesl")].map(|shader| {
        assert!(shader.contains("import ts_materials::leaves::{"));
        for own in ["fn sway(", "fn hang(", "fn gust("] {
            assert!(!shader.contains(own), "a wind of its own: {own}");
        }
        let calls: Vec<&str> = shader.split("sway(").skip(1).collect();
        assert_eq!(calls.len(), 1);
        calls[0].split_once("globals.time").unwrap().0.to_owned()
    });
    assert_eq!(picture, shadow);
}
