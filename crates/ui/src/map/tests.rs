use bevy::math::{Rect, Vec2, Vec3, vec2, vec3};
use ts_collision::{Capsule, Floor, Solids};
use ts_contracts::{Landmark, Places, Realm, Vine, Vines, course};

use super::chart::Chart;
use super::drawing::Drawing;
use super::labels::{Badge, Name, Room, rooms_for, spread};
use super::style::{Style, style};
use super::survey::{Trunks, joined};

/// Sides of the practice course, of today's forest and of the large one, in metres.
const LANDS: [f32; 3] = [160.0, 308.0, 728.0];

/// A flat land with nothing on it but a pond, a platform and mountains all around.
fn land(metres: f32, pond: Vec3, platform: Vec3, capsules: Vec<Capsule>) -> Realm {
    let height = |x: f32, z: f32| {
        if x.abs().max(z.abs()) > 0.5 * metres - 12.0 {
            20.0
        } else {
            0.0
        }
    };
    let floors = vec![Floor {
        center: platform,
        radius: 5.0,
    }];
    let solids = Solids::new(metres, metres as usize + 1, height, capsules, floors)
        .with_water(|x, z| (vec2(x - pond.x, z - pond.z).length() < 0.09 * metres).then_some(0.5));
    Realm {
        solids,
        places: Places {
            landmarks: Vec::new(),
            ..course().0.places.clone()
        },
    }
}

fn finish(realm: &Realm, vines: &Vines, style: &Style) -> Vec<u8> {
    let mut drawing = Drawing::new(realm, style);
    while drawing.go_on(realm, vines) {}
    drawing.finished().0
}

fn small() -> Style {
    Style {
        side: 512,
        rim: 15.0,
        ..style().clone()
    }
}

/// Red, green and blue around a pixel, up to so many pixels away.
fn color(pixels: &[u8], side: usize, at: Vec2, reach: usize) -> [f32; 3] {
    let across = 2 * reach + 1;
    let mut sum = [0.0; 3];
    for index in 0..across * across {
        let x = at.x as usize + index % across - reach;
        let y = at.y as usize + index / across - reach;
        for (sum, value) in sum.iter_mut().zip(&pixels[4 * (y * side + x)..]) {
            *sum += f32::from(*value) / (across * across) as f32;
        }
    }
    sum
}

fn differs(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum()
}

#[test]
fn every_point_of_the_world_has_its_pixel_and_north_is_up() {
    for metres in LANDS {
        let chart = Chart::new(metres, style());
        let (side, rim, half) = (chart.side, chart.rim, 0.5 * metres);
        for (at, pixel) in [
            (Vec3::ZERO, Vec2::splat(0.5 * side)),
            // The north-western corner, however high it is, then the one in the north-east and the one in the south-west.
            (vec3(-half, 22.0, -half), Vec2::splat(rim)),
            (vec3(half, 0.0, -half), vec2(side - rim, rim)),
            (vec3(-half, 0.0, half), vec2(rim, side - rim)),
            (
                vec3(0.0, 0.0, -0.25 * metres),
                vec2(0.5 * side, 0.25 * side + 0.5 * rim),
            ),
        ] {
            assert!(
                chart.pixel(at).distance(pixel) < 0.01,
                "{at} of {metres} m: {}",
                chart.pixel(at)
            );
            assert!((chart.share(at) * side).distance(pixel) < 0.01);
            assert!(chart.land(pixel).distance(vec2(at.x, at.z)) < 0.01, "and back");
        }
        assert_eq!(
            chart.land(Vec2::ZERO),
            Vec2::splat(-half),
            "the rim belongs to the border of the land"
        );
    }
}

/// The pond lies in the north-east and the platform in the south-west, and that is where they are in the picture.
#[test]
fn the_picture_shows_things_where_they_are() {
    let style = small();
    for metres in LANDS {
        let (pond, platform) = (
            vec3(0.2, 0.0, -0.25) * metres,
            vec3(-0.22, 0.0, 0.2) * metres + Vec3::Y * 9.0,
        );
        let realm = land(metres, pond, platform, Vec::new());
        let pixels = finish(&realm, &Vines::default(), &style);
        assert_eq!(pixels.len(), 4 * style.side * style.side);
        let chart = Chart::new(metres, &style);
        let seen = |at: Vec3| color(&pixels, style.side, chart.pixel(at), 1);
        let (water, wood, plain) = (seen(pond), seen(platform), seen(vec3(-0.2, 0.0, -0.25) * metres));
        let blue = |[red, _, blue]: [f32; 3]| blue - red;
        assert!(
            blue(water) > blue(plain) + 40.0,
            "{metres} m: water {water:?} on {plain:?}"
        );
        assert!(
            differs(wood, plain) > 40.0,
            "{metres} m: a platform {wood:?} on {plain:?}"
        );
        for other in [vec3(0.2, 0.0, 0.25), vec3(-0.2, 0.0, -0.25), vec3(-0.2, 0.0, 0.25)] {
            assert!(
                differs(seen(other * metres), water) > 25.0,
                "{metres} m: no water at {other}"
            );
        }
        // The sheet is torn at its edges, and nothing shows through it.
        assert_eq!(pixels[3], 0);
        let middle = style.side * style.side / 2;
        assert!(
            pixels[4 * (middle - style.side)..4 * middle - 80]
                .iter()
                .skip(83)
                .step_by(4)
                .all(|alpha| *alpha == 255)
        );
    }
}

#[test]
fn the_same_world_gives_the_same_picture() {
    let (realm, vines) = course();
    let style = small();
    assert!(finish(&realm, &vines, &style) == finish(&realm, &vines, &style));
}

/// 90 000 solids, 300 platforms and as many vines, as in the forest of 700 m, and every sketch. A slice of 5 ms ends with the step that is under
/// way, and no frame may wait for longer than 8 ms. How long a step takes depends on the computer and on who else uses it. So what counts is
/// what there is to do ([`Drawing::looks`]). The whole picture takes about 0.4 s on the laptop of the project and two or three times as long in
/// its browser. So a step with a 400th of all work ends there in 3 ms.
#[test]
fn no_step_makes_the_game_falter() {
    let mut rng = ts_core::Rng::new(1, "map test");
    let metres = 728.0;
    let mut place = || vec3(rng.range(-330.0, 330.0), 0.0, rng.range(-330.0, 330.0));
    let capsules = (0..4_500).flat_map(|_| {
        let foot = place();
        (0..20).map(move |piece| {
            let low = foot + Vec3::Y * (1.5 * piece as f32 - 1.0);
            Capsule::new(low, low + Vec3::Y * 6.0, 0.5)
        })
    });
    let mut realm = land(metres, vec3(-200.0, 0.0, 40.0), Vec3::ZERO, capsules.collect());
    let floors: Vec<_> = (0..300)
        .map(|_| Floor {
            center: place() + Vec3::Y * 9.0,
            radius: 2.2,
        })
        .collect();
    let vines = Vines(
        floors
            .iter()
            .map(|floor| Vine::new(floor.center + vec3(8.0, 12.0, 0.0), 9.0))
            .collect(),
    );
    let height = |x: f32, z: f32| realm.solids.ground(x, z);
    let solids = Solids::new(metres, 729, height, realm.solids.capsules().to_vec(), floors);
    realm.solids = solids.with_water(|x, _| (x < -150.0).then_some(0.5));
    realm.places.landmarks = style()
        .places
        .keys()
        .map(|name| Landmark {
            name,
            center: place(),
            radius: 110.0,
        })
        .collect();
    let mut drawing = Drawing::new(&realm, style());
    let mut steps = Vec::new();
    loop {
        let (stage, (before, price)) = (drawing.stage(), drawing.looks(&realm, &vines));
        let is_going_on = drawing.go_on(&realm, &vines);
        steps.push((price + drawing.looks(&realm, &vines).0 - before, stage));
        if !is_going_on {
            break;
        }
    }
    steps.sort_by(|a, b| b.cmp(a));
    let whole: usize = steps.iter().map(|step| step.0).sum();
    println!(
        "{} steps with {whole} looks, the longest ones: {:?}",
        steps.len(),
        &steps[..8]
    );
    let (in_play, at_rest) = style().slices;
    assert!(in_play <= at_rest && at_rest <= 5.0);
    assert!(400 * steps[0].0 < whole, "{:?} of {whole}", steps[0]);
}

/// Names of two sizes at places that lie as close together as nowhere in the forest, with round signs on them.
#[test]
fn names_cover_neither_each_other_nor_the_signs() {
    let (side, edge) = (632.0, 12.0);
    let mut rng = ts_core::Rng::new(4, "map test");
    let mut spot = || vec2(rng.range(30.0, side - 30.0), rng.range(30.0, side - 30.0));
    let places: Vec<Vec2> = (0..24).map(|_| spot()).collect();
    let badges: Vec<Badge> = places.iter().map(|place| Badge::loose(*place, 10.0)).collect();
    let signs = spread(&badges);
    let mut room = Room::new(side, edge);
    let mut taken: Vec<Rect> = Vec::new();
    for (index, sign) in signs.iter().enumerate() {
        for other in &signs[..index] {
            let far = sign.distance(*other);
            assert!(far > 20.0, "two signs with a distance of {far}");
        }
        room.take(*sign, Vec2::splat(20.0));
        taken.push(Rect::from_center_size(*sign, Vec2::splat(20.0)));
    }
    let name = |(index, (sign, place)): (usize, (&Vec2, &Vec2))| Name {
        place: *place,
        at: *sign,
        sign: 10.0,
        sizes: rooms_for("Il Bosco Sommerso", if index % 5 == 0 { 21.0 } else { 14.0 }, 0.0),
        across: None,
    };
    let names: Vec<Name> = signs.iter().zip(&places).enumerate().map(name).collect();
    let spots = room.write(&names);
    assert_eq!(spots.len(), names.len());
    for spot in spots {
        let rect = spot.rect;
        let is_inside = rect.min.min_element() >= edge && rect.max.max_element() <= side - edge;
        assert!(is_inside, "{rect:?}");
        for other in &taken {
            assert!(rect.intersect(*other).is_empty(), "{rect:?} on {other:?}");
        }
        taken.push(rect);
    }
}

/// Where nothing else is, a sign stands on its point. Others make room, but never so much that their point is not under them any more.
#[test]
fn signs_make_room_for_each_other() {
    let at = vec2(300.0, 200.0);
    let hero = Badge::fixed(at, 15.0);
    assert_eq!(spread(&[Badge::loose(at, 11.0)]), [at]);
    // Nothing but a touch: a small step is enough.
    let beside = at + vec2(24.0, 0.0);
    let [still, aside] = spread(&[hero, Badge::loose(beside, 11.0)])[..] else {
        panic!("two signs")
    };
    assert_eq!(still, at);
    assert!((2.0..4.0).contains(&aside.distance(beside)), "{aside}");
    // All on the very same point
    let crowd = [
        Badge::loose(at, 11.0),
        Badge::loose(at, 11.0),
        Badge::loose(at, 10.0),
        hero,
    ];
    let middles = spread(&crowd);
    for (index, (badge, middle)) in crowd.iter().zip(&middles).enumerate() {
        assert!(middle.distance(at) < badge.leeway + 0.01, "{middle}");
        for other in &middles[..index] {
            assert!(middle.distance(*other) > 5.0, "{middles:?}");
        }
    }
}

/// A tree has many solids and one place on the map. Stumps, fallen trees and roots that lean far over are none.
#[test]
fn trees_are_found_by_their_trunks() {
    let foot = vec3(31.0, 0.0, -52.0);
    let upright =
        |at: Vec3, low: f32, high: f32, radius: f32| Capsule::new(at + Vec3::Y * low, at + Vec3::Y * high, radius);
    let other = vec3(-60.0, 0.0, 12.0);
    let capsules = vec![
        upright(foot, -1.0, 9.0, 1.1),
        upright(foot + Vec3::X * 0.4, 9.0, 20.0, 0.8),
        upright(foot, -1.0, 4.0, 1.7),
        upright(foot + Vec3::X * 1.6, -1.0, 3.0, 0.4),
        upright(other, -2.0, 4.0, 0.5),
        // A stump, a fallen tree, a leaning root and a branch
        upright(vec3(20.0, 0.0, 20.0), -0.5, 1.0, 0.6),
        Capsule::new(vec3(40.0, 0.5, 40.0), vec3(52.0, 0.5, 40.0), 0.8),
        Capsule::new(vec3(-20.0, 0.0, 30.0), vec3(-15.0, 4.0, 30.0), 0.4),
        upright(vec3(-40.0, 0.0, -40.0), 9.0, 14.0, 0.5),
    ];
    let realm = land(160.0, vec3(0.0, 0.0, 60.0), Vec3::Y * 9.0, capsules);
    let mut trunks = Trunks::new(160.0);
    trunks.note(&realm.solids, realm.solids.capsules());
    let expected = [(1.7, vec2(foot.x, foot.z)), (0.5, vec2(other.x, other.z))];
    assert!(trunks.trees(0..trunks.rows()).eq(expected));
    // In steps nothing gets lost and nothing comes twice.
    let steps = (0..trunks.rows()).flat_map(|row| trunks.trees(row..row + 1));
    assert!(steps.eq(expected));
}

#[test]
fn a_vine_joins_the_two_platforms_on_its_sides() {
    let floors = [
        vec3(-8.0, 9.0, 0.0),
        vec3(9.0, 9.0, 1.0),
        vec3(-12.0, 9.0, 3.0),
        vec3(60.0, 9.0, 0.0),
    ];
    let vine = vec3(0.0, 20.0, 0.0);
    assert_eq!(joined(vine, floors.into_iter()), Some([floors[0], floors[1]]));
    assert_eq!(
        joined(vine, [floors[0], floors[2]].into_iter()),
        None,
        "nothing on the other side"
    );
    assert_eq!(joined(vine + Vec3::X * 300.0, floors.into_iter()), None);
}

/// Every place of today's forest has colours of its own, and a zone reaches farther than a place.
#[test]
fn places_colour_the_land_around_them() {
    let style = small();
    let mut realm = land(308.0, vec3(100.0, 0.0, 100.0), vec3(-100.0, 9.0, 100.0), Vec::new());
    let vines = Vines::default();
    let wild = finish(&realm, &vines, &style);
    let chart = Chart::new(308.0, &style);
    for name in [
        "luogo-villaggio",
        "luogo-fangaia",
        "luogo-cantiere",
        "luogo-tana",
        "luogo-ceiba",
    ] {
        let changed = |realm: &Realm, far: f32| {
            let pixels = finish(realm, &vines, &style);
            let at = chart.pixel(vec3(far, 0.0, -20.0));
            // So many pixels that a tuft of grass does not matter.
            let [now, before] = [&pixels, &wild].map(|pixels| color(pixels, style.side, at, 9));
            differs(now, before)
        };
        let landmark = |radius| Landmark {
            name,
            center: Vec3::ZERO,
            radius,
        };
        realm.places.landmarks = vec![landmark(20.0)];
        let (near, far) = (changed(&realm, 24.0), changed(&realm, 70.0));
        realm.places.landmarks = vec![landmark(100.0)];
        let zone = changed(&realm, 70.0);
        assert!(
            near > 10.0 && zone > 10.0 && far < 0.4 * near.min(zone),
            "{name}: {near}, {far}, zone {zone}"
        );
    }
}
