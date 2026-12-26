//! What lies where on the sheet of the map: the hero, his goal and his way, the signs of altars, people and unknown places, and the names of
//! the places that were found. Lengths are in pixels of the page.

use bevy::prelude::*;
use ts_contracts::{Landmark, Realm};

use super::Sign;
use crate::map::{Badge, Chart, Name, Room, Spot, rooms_for, spread};

/// Side of the sheet on the page of a computer.
pub const SIDE: f32 = 636.0;
/// Edge of the sheet that stays free of names.
const EDGE: f32 = 12.0;
/// Size of the names of places and of whole zones, and what is added between the letters of a zone.
pub const PLACE: f32 = 14.0;
pub const ZONE: f32 = 21.0;
pub const USUAL: [f32; 2] = [PLACE, ZONE];
pub const SPACING: f32 = 1.5;
/// Sizes of the dot of a place without an altar, and of those of the way.
pub const DOT: f32 = 7.0;
pub const STEP: f32 = 6.0;
/// Side of a small drawing of the sheet.
const SKETCH: f32 = 34.0;
/// People who stand closer together than this on the map share one sign.
const TOGETHER: f32 = 20.0;

/// What is to be shown, in the world.
pub struct Scene<'a> {
    pub realm: &'a Realm,
    pub chart: Chart,
    /// Side of the sheet on the page. Signs and names keep their size on a larger one and have more room.
    pub side: f32,
    /// How large the names of places and those of zones are written, if there is room for that. Otherwise they have their [`USUAL`] size.
    pub letters: [f32; 2],
    /// Where he stands and where he looks.
    pub hero: (Vec3, f32),
    pub goal: Option<Vec3>,
    /// The corners of his way that are still ahead.
    pub route: &'a [Vec3],
    pub people: Vec<Vec3>,
    /// Where the sheet has small drawings, as shares of its side.
    pub sketches: &'a [Vec2],
    /// The places and zones that he has found, and what they are called.
    pub found: Vec<(&'a Landmark, String)>,
}

impl Scene<'_> {
    pub fn pixel(&self, at: Vec3) -> Vec2 {
        self.chart.share(at) * self.side
    }

    /// So many pixels of the drawn sheet on the page.
    fn length(&self, pixels: f32) -> f32 {
        pixels * self.side / self.chart.side
    }
}

/// Everything that lies on the sheet.
pub struct Plan {
    pub side: f32,
    /// The dots of the way.
    pub way: Vec<Vec2>,
    /// The places that were found and are not shown by their altar, and where they are in the world.
    pub dots: Vec<(Vec2, Vec3)>,
    /// The last one lies on top.
    pub signs: Vec<Set>,
    pub names: Vec<Written>,
}

/// A sign on the sheet.
pub struct Set {
    pub sign: Sign,
    /// The point of the world that it stands for, and where that lies on the sheet.
    pub place: Vec3,
    pub pixel: Vec2,
    /// Its own middle, a little aside from there if others need room.
    pub middle: Vec2,
}

/// The name of a place that was found.
pub struct Written {
    pub name: String,
    /// Size of its letters
    pub letters: f32,
    pub is_zone: bool,
    pub spot: Spot,
    pub place: Vec3,
}

impl Plan {
    pub fn new(scene: Scene) -> Self {
        let signs = signs(&scene);
        let way = way(&scene);
        let side = scene.side;
        let mut room = Room::new(side, EDGE);
        // Nothing covers the compass that is painted on the sheet.
        let (compass, around) = scene.chart.compass();
        room.take(scene.length(1.0) * compass, Vec2::splat(1.5 * scene.length(around)));
        for set in &signs {
            room.take(set.middle, Vec2::splat(set.sign.look().0));
            if set.sign.is_place() {
                let place = place_of(set.place, &scene.realm.places.landmarks);
                let owner = scene.found.iter().position(|(found, _)| place == Some(found.name));
                // A name is nearer to its own place than to the sign of another one and to the point under it.
                room.mark(set.middle, owner);
                room.mark(set.pixel, owner);
            }
        }
        for dot in &way {
            room.spare(*dot, Vec2::splat(2.0 * STEP));
        }
        for sketch in scene.sketches {
            room.spare(*sketch * side, Vec2::splat(SKETCH));
        }
        let mut dots = Vec::new();
        let mut names = Vec::new();
        for (index, (landmark, name)) in scene.found.iter().enumerate() {
            let place = scene.pixel(landmark.center);
            if landmark.is_zone() {
                names.push(Name {
                    place,
                    at: place,
                    sign: 0.0,
                    sizes: sizes(landmark, name, scene.letters),
                    across: Some(scene.length(landmark.radius * scene.chart.scale())),
                });
                continue;
            }
            room.mark(place, Some(index));
            let (at, sign) = altar_at(place, &signs).unwrap_or_else(|| {
                room.take(place, Vec2::splat(DOT));
                dots.push((place, landmark.center));
                (place, 0.5 * DOT)
            });
            names.push(Name {
                place,
                at,
                sign: sign.max(cover(at, &signs)),
                sizes: sizes(landmark, name, scene.letters),
                across: None,
            });
        }
        let mut letters = scene.letters;
        let mut spots = room.write(&names);
        if letters != USUAL && room.is_crowded(&spots) {
            letters = USUAL;
            for (name, (landmark, words)) in names.iter_mut().zip(&scene.found) {
                name.sizes = sizes(landmark, words, letters);
            }
            spots = room.write(&names);
        }
        let written = |((landmark, name), spot): ((&Landmark, String), Spot)| Written {
            name,
            letters: letters[usize::from(landmark.is_zone())],
            is_zone: landmark.is_zone(),
            spot,
            place: landmark.center,
        };
        Self {
            side,
            way,
            dots,
            signs,
            names: scene.found.into_iter().zip(spots).map(written).collect(),
        }
    }
}

/// The rooms that a name needs in one line and in more. That of a place lies on a slip of paper.
fn sizes(landmark: &Landmark, name: &str, [place, zone]: [f32; 2]) -> Vec<Vec2> {
    if landmark.is_zone() {
        return rooms_for(name, zone, SPACING);
    }
    let slip = Vec2::new(10.0, 2.0);
    let rooms = rooms_for(name, place, 0.0);
    rooms.iter().map(|size| size + slip).collect()
}

/// Where every sign stands. The hero and his goal are exactly where they are, and all others make room for them and for each other.
fn signs(scene: &Scene) -> Vec<Set> {
    let places = &scene.realm.places;
    let mut signs: Vec<(Sign, Vec3)> = Vec::new();
    // Whoever stands close to others shares their sign.
    for person in &scene.people {
        let at = scene.pixel(*person);
        if signs
            .iter()
            .all(|(_, other)| scene.pixel(*other).distance(at) > TOGETHER)
        {
            signs.push((Sign::People, *person));
        }
    }
    // Whatever has no name is part of a place that has one.
    let is_unknown = |place: &&Landmark| {
        let is_found = scene.found.iter().any(|(found, _)| found.name == place.name);
        !place.is_zone() && !place.name.is_empty() && !is_found
    };
    let unknown = places.landmarks.iter().filter(is_unknown);
    signs.extend(unknown.map(|place| (Sign::Unknown, place.center)));
    signs.extend(places.altars.iter().map(|altar| (Sign::Altar, *altar)));
    signs.extend(scene.goal.map(|goal| (Sign::Goal, goal)));
    signs.push((Sign::Hero(scene.hero.1), scene.hero.0));
    let badges: Vec<Badge> = signs
        .iter()
        .map(|(sign, place)| {
            let radius = 0.5 * sign.look().0;
            if sign.is_fixed() {
                Badge::fixed(scene.pixel(*place), radius)
            } else {
                Badge::loose(scene.pixel(*place), radius)
            }
        })
        .collect();
    let middles = spread(&badges);
    let sets = signs.into_iter().zip(middles).map(|((sign, place), middle)| Set {
        sign,
        place,
        pixel: scene.pixel(place),
        middle,
    });
    sets.collect()
}

/// Middle and radius of the altar that shows this place just as well as a dot, because it stands right there.
fn altar_at(place: Vec2, signs: &[Set]) -> Option<(Vec2, f32)> {
    let mut altars = signs.iter().filter(|set| set.sign == Sign::Altar);
    let altar = altars.find(|set| set.pixel.distance(place) < 14.0)?;
    Some((altar.middle, 0.5 * altar.sign.look().0))
}

/// How far the hero or his goal reaches around this point, if one of them covers it.
fn cover(at: Vec2, signs: &[Set]) -> f32 {
    let reach = |set: &Set| {
        let (radius, aside) = (0.5 * set.sign.look().0, set.middle.distance(at));
        (aside < radius).then_some(radius + 0.5 * aside)
    };
    let fixed = signs.iter().filter(|set| set.sign.is_fixed());
    fixed.filter_map(reach).fold(0.0, f32::max)
}

/// The name of the place that an altar or the goal belongs to. The altar of an arena stands outside of its circle.
fn place_of(at: Vec3, landmarks: &[Landmark]) -> Option<&'static str> {
    let far = |landmark: &&Landmark| (at - landmark.center).xz().length();
    let near = landmarks
        .iter()
        .filter(|landmark| !landmark.is_zone() && !landmark.name.is_empty() && far(landmark) < 2.0 * landmark.radius);
    let nearest = near.min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.map(|landmark| landmark.name)
}

/// What is left of the way, as a row of dots: from the hero over the corners that are still ahead.
fn way(scene: &Scene) -> Vec<Vec2> {
    /// Between two dots
    const APART: f32 = 10.0;
    let mut dots = Vec::new();
    let (mut from, mut left) = (scene.pixel(scene.hero.0), 0.0);
    for corner in scene.route {
        let to = scene.pixel(*corner);
        let length = from.distance(to);
        while left < length {
            dots.push(from.lerp(to, left / length));
            left += APART;
        }
        left -= length;
        from = to;
    }
    dots
}
