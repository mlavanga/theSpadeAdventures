//! The plan over the large forest, whose places lie closer together on the sheet than those of any other.

use bevy::math::Rect;
use bevy::prelude::*;
use ts_collision::Solids;
use ts_contracts::{Landmark, Places, Realm, course};
use ts_core::Rng;

use super::Sign;
use super::plan::{Plan, SIDE, Scene, USUAL, Written};
use crate::look::larger;
use crate::map::Map;

/// What docs/design/world.md calls the places. Most of them have no text yet.
const NAMES: [(&str, &str); 25] = [
    ("luogo-villaggio", "Il Villaggio Sospeso"),
    ("luogo-fangaia", "La Fangaia"),
    ("luogo-cantiere", "Il Cantiere d'Acciaio"),
    ("luogo-tana", "La Tana Profonda"),
    ("luogo-ceiba", "La Grande Ceiba"),
    ("luogo-ninfee", "Lo Stagno delle Ninfee"),
    ("luogo-funghi", "Il Cerchio dei Funghi"),
    ("luogo-giunchi", "Le Palafitte dei Giunchi"),
    ("luogo-isola", "L'Isola Sommersa"),
    ("luogo-trono", "Il Trono di Fango"),
    ("luogo-sommerso", "Il Bosco Sommerso"),
    ("luogo-porta", "La Porta di Ferro"),
    ("luogo-gru", "La Gru Spezzata"),
    ("luogo-piazzale", "Il Piazzale dei Ceppi"),
    ("luogo-deposito", "Il Deposito dei Tronchi"),
    ("luogo-arco", "L'Arco delle Radici"),
    ("luogo-nido", "Il Nido"),
    ("luogo-radura", "La Radura delle Ossa"),
    ("luogo-bozzoli", "La Galleria dei Bozzoli"),
    ("luogo-pietre", "Il Cerchio delle Pietre"),
    ("luogo-sorgente", "La Sorgente Nascosta"),
    ("luogo-guado", "Il Guado"),
    ("luogo-gigante", "Il Gigante Caduto"),
    ("luogo-lucciole", "La Conca delle Lucciole"),
    ("luogo-torre", "La Torre di Guardia"),
];

/// Its places and zones as its file has them, wherever that is: item W7 moves it. An altar stands about as far away from the middle of its place
/// as crates/worldgen puts it.
fn forest() -> Realm {
    let files = ["../worldgen/large.ron", "../../assets/data/world.ron"];
    let mut texts = files
        .iter()
        .filter_map(|file| std::fs::read_to_string(format!("{}/{file}", env!("CARGO_MANIFEST_DIR"))).ok());
    let text = texts
        .find(|text| text.contains("\n    zones: ["))
        .expect("the large forest has a file");
    let (mut landmarks, mut altars) = (Vec::new(), Vec::new());
    for entry in text.split("(name: \"").skip(1) {
        let after = |start: &str| entry.split_once(start).map_or("", |(_, rest)| rest);
        let number = |text: &str| -> f32 {
            let end = text.find(|letter: char| !(letter.is_ascii_digit() || "-.".contains(letter)));
            let number = end.map_or(text, |end| &text[..end]);
            number.parse().unwrap_or_else(|error| panic!("{error} in {entry}"))
        };
        let (x, z) = after("at: (").split_once(", ").expect("two numbers");
        let center = Vec3::new(number(x), 0.0, number(z));
        let role = after("role: ");
        let far = match role {
            // A zone, or a place that is only a sight
            "" => None,
            role if role.starts_with("Sight") => None,
            role if role.starts_with("Arena") => Some(40.0),
            _ => Some(10.0),
        };
        let inwards = Vec2::from_angle(0.4).rotate((-center.xz()).normalize_or(Vec2::NEG_X));
        altars.extend(far.map(|far| center + Vec3::new(inwards.x, 0.0, inwards.y) * far));
        landmarks.push(Landmark {
            name: entry.split('"').next().unwrap_or("").to_owned().leak(),
            center,
            radius: number(after("radius: ")),
        });
    }
    // Whatever has no name is part of a zone.
    landmarks.retain(|landmark| !landmark.name.is_empty());
    let zones = landmarks.iter().filter(|landmark| landmark.is_zone()).count();
    assert!(zones >= 5 && landmarks.len() >= NAMES.len() && altars.len() >= 16);
    Realm {
        solids: Solids::new(728.0, 3, |_, _| 0.0, Vec::new(), Vec::new()),
        places: Places {
            landmarks,
            altars,
            ..course().0.places
        },
    }
}

fn named(landmark: &Landmark) -> (&Landmark, String) {
    let name = NAMES.iter().find(|(key, _)| *key == landmark.name);
    (
        landmark,
        name.map_or("Un Luogo senza Nome", |(_, name)| name).to_owned(),
    )
}

/// The hero stands anywhere, and he has found anything from nearly nothing to everything. The check also gets the way from the world to the
/// sheet.
fn on_many_maps(realm: &Realm, letters: [f32; 2], mut check: impl FnMut(&Plan, &dyn Fn(Vec3) -> Vec2)) {
    let map = Map::new();
    let places = &realm.places;
    let mut rng = Rng::new(5, "plan of the map");
    for index in 0..120 {
        let mut found: Vec<_> = places.landmarks.iter().map(named).collect();
        let count = [2, 7, 13, 19, found.len()][index % 5];
        while found.len() > count {
            found.swap_remove(rng.below(found.len()));
        }
        let mut spot = || Vec3::new(rng.range(-340.0, 340.0), 0.0, rng.range(-340.0, 340.0));
        let (feet, corner) = (spot(), spot());
        // Sometimes he has no goal.
        let goal = places.altars.get(index % 20).copied();
        let route: Vec<Vec3> = goal.map_or(Vec::new(), |goal| vec![corner, goal]);
        let chart = map.chart(realm);
        let plan = Plan::new(Scene {
            realm,
            chart,
            side: SIDE,
            letters,
            hero: (feet, 0.0),
            goal,
            route: &route,
            people: vec![places.landmarks[0].center],
            sketches: &[],
            found,
        });
        check(&plan, &|at| chart.share(at) * SIDE);
    }
}

/// Distance between something on the sheet and a point.
fn away(rect: Rect, at: Vec2) -> f32 {
    at.distance(at.clamp(rect.min, rect.max))
}

/// Whoever clicks on a sign finds its place right under it. The hero and his goal stand on the very point.
#[test]
fn every_sign_covers_the_point_that_it_stands_for() {
    let realm = forest();
    on_many_maps(&realm, USUAL, |plan, pixel| {
        for set in &plan.signs {
            let far = set.middle.distance(pixel(set.place));
            let most = if set.sign.is_fixed() {
                0.001
            } else {
                0.5 * set.sign.look().0 - 2.0
            };
            assert!(far <= most, "{:?} is {far} pixels away from its place", set.sign);
        }
        let altars: Vec<_> = plan.signs.iter().filter(|set| set.sign == Sign::Altar).collect();
        for (index, one) in altars.iter().enumerate() {
            for other in &altars[index + 1..] {
                let far = one.middle.distance(other.middle);
                assert!(far > 20.0, "an altar covers another one, {far} pixels away");
            }
        }
    });
}

/// Nobody takes the name of a place for the one of its neighbour: it is nearer to its own place than to any other, or a line leads there. The
/// name of a zone stands in the middle of it more than in that of any other.
#[test]
fn every_name_belongs_to_its_place() {
    let (names, ties) = names_and_lines(USUAL);
    assert!(names > 1500 && 50 * ties < names, "{ties} lines for {names} names");
}

/// Larger letters need more room, and so more lines. Where they do not fit, the names are as large as for everybody.
#[test]
fn every_larger_name_belongs_to_its_place() {
    let (names, ties) = names_and_lines(USUAL.map(larger));
    assert!(names > 1500 && 10 * ties < names, "{ties} lines for {names} names");
    let (mut maps, mut large) = (0, 0);
    on_many_maps(&forest(), USUAL.map(larger), |plan, _| {
        let is_large = |written: &&Written| written.letters > USUAL[usize::from(written.is_zone)];
        let count = plan.names.iter().filter(is_large).count();
        assert!(
            count == 0 || count == plan.names.len(),
            "all names have the same letters"
        );
        assert!(
            count > 0 || plan.names.len() > 7,
            "{} large names fit easily",
            plan.names.len()
        );
        maps += 1;
        large += usize::from(count > 0);
    });
    assert!(2 * large > maps, "only {large} of {maps} maps have larger names");
}

/// Checks all names and counts them and their lines.
fn names_and_lines(letters: [f32; 2]) -> (usize, usize) {
    let realm = forest();
    let (mut names, mut ties) = (0, 0);
    on_many_maps(&realm, letters, |plan, pixel| {
        for written in &plan.names {
            let (name, rect) = (&written.name, written.spot.rect);
            let far = |place: Vec3| {
                if written.is_zone {
                    pixel(place).distance(rect.center())
                } else {
                    away(rect, pixel(place))
                }
            };
            let others = realm.places.landmarks.iter();
            let others = others.filter(|other| other.is_zone() == written.is_zone && other.center != written.place);
            let nearest = others.map(|other| far(other.center)).fold(f32::MAX, f32::min);
            names += 1;
            if let Some([from, to]) = written.spot.tie {
                ties += 1;
                // It begins at the sign of the place.
                let aside = from.distance(pixel(written.place));
                assert!(
                    aside < 22.0,
                    "the line of {name} begins {aside} pixels away from its place"
                );
                assert!(away(rect, to) < 0.01, "the line of {name} ends at {to}");
            } else {
                let own = far(written.place);
                assert!(
                    own < nearest,
                    "{name} is {own} pixels away from its place, and {nearest} from another"
                );
            }
        }
    });
    (names, ties)
}

#[test]
fn names_cover_nothing_on_the_large_map() {
    let realm = forest();
    let check = |plan: &Plan, _: &dyn Fn(Vec3) -> Vec2| {
        for (index, written) in plan.names.iter().enumerate() {
            let (name, rect) = (&written.name, written.spot.rect);
            assert!(rect.min.min_element() > 11.9 && rect.max.max_element() < SIDE - 11.9);
            for other in &plan.names[..index] {
                assert!(rect.intersect(other.spot.rect).is_empty(), "{name} on {}", other.name);
            }
            for set in &plan.signs {
                let sign = Rect::from_center_size(set.middle, Vec2::splat(set.sign.look().0));
                assert!(rect.intersect(sign).is_empty(), "{name} on {:?}", set.sign);
            }
        }
    };
    for letters in [USUAL, USUAL.map(larger)] {
        on_many_maps(&realm, letters, check);
    }
}
