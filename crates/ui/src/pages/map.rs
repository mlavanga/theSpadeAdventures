//! The map of the forest: the drawn sheet of [`crate::map`], and on it whatever is somewhere else tomorrow: the hero, the way, the names of
//! the places that he has found. The game rests meanwhile, so nothing on it moves. [`Plan`] says what lies where, and this file draws it.
//!
//! Under fingers the sheet lies in a [`Frame`] and may be larger than that: [`View`] says which part of it can be seen.

mod plan;

use std::cmp::Ordering;
use std::f32::consts::FRAC_PI_4;

use bevy::ecs::system::SystemParam;
use bevy::math::{Rect, Rot2};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use ts_contracts::{Body, GoalAt, Hero, Journey, Landmark, Person, Realm};
use ts_i18n::{Key, fill, key, text};

use self::plan::{DOT, Plan, SIDE, SPACING, STEP, Scene, Set, USUAL, Written};
use super::{ENDS, Facts, HEAD, Parent, Slide, column, heading, hints, row, say, shade, tap};
use crate::flow::{Action, Chosen};
use crate::items::{Sight, hand, is_of_a_finger};
use crate::look::{GOLD, IVORY, MIST, Symbol, exact, larger, rim, strong, symbol, words};
use crate::map::{Map, paper, pen};
use crate::screen::Form;

/// The way of the hero.
const RED: Color = Color::srgb(0.62, 0.13, 0.08);
/// How far the bright edge around the letters of a zone reaches.
const HALO: f32 = 1.8;

/// What the map shows.
#[derive(SystemParam)]
pub struct Land<'w, 's> {
    map: Res<'w, Map>,
    realm: Option<Res<'w, Realm>>,
    goal: Res<'w, GoalAt>,
    journey: Res<'w, Journey>,
    hero: Query<'w, 's, &'static Body, With<Hero>>,
    people: Query<'w, 's, &'static Transform, With<Person>>,
    view: ResMut<'w, View>,
}

impl Land<'_, '_> {
    /// Whether the picture has just been finished.
    pub fn is_new(&self) -> bool {
        self.map.is_changed()
    }

    /// Where the hero is and where he looks.
    fn hero(&self, realm: &Realm) -> (Vec3, f32) {
        let body = self.hero.iter().next();
        body.map_or((realm.places.start, realm.places.start_yaw), |body| {
            (body.mover.feet, body.yaw)
        })
    }

    /// The map opens with the hero in the middle and with room for names around him.
    pub fn look_at_the_hero(&mut self, form: Form) {
        let Some(realm) = self.realm.as_deref() else { return };
        let frame = frame(form).size();
        let hero = self.map.chart(realm).share(self.hero(realm).0);
        let side = least(frame) * form.pick(1.0, 1.25);
        *self.view = View { side, middle: hero }.within(frame);
    }
}

/// The part of the sheet that fingers have chosen.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Side of the whole sheet in pixels of the page
    pub side: f32,
    /// The point of the sheet in the middle of the frame, as a share of its side
    pub middle: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self {
            side: SIDE,
            middle: Vec2::splat(0.5),
        }
    }
}

/// The sheet always fills its frame. At most it is so many times as large as that needs.
const MOST: f32 = 2.6;

fn least(frame: Vec2) -> f32 {
    // In a window of a few pixels nothing is left between the edges.
    frame.max_element().max(1.0)
}

impl View {
    /// What lies under `from` moves to `to`, and the sheet grows. Both points count from the middle of the frame.
    pub fn grip(&mut self, from: Vec2, to: Vec2, growth: f32, frame: Vec2) {
        let point = self.middle + from / self.side;
        self.side = (self.side * growth).clamp(least(frame), MOST * least(frame));
        self.middle = point - to / self.side;
        *self = self.within(frame);
    }

    /// Nothing but the sheet can be seen.
    fn within(self, frame: Vec2) -> Self {
        let side = self.side.clamp(least(frame), MOST * least(frame));
        let edge = (0.5 * frame / side).min(Vec2::splat(0.5));
        Self {
            side,
            middle: self.middle.clamp(edge, 1.0 - edge),
        }
    }

    /// Where a sheet lies that was drawn with this side. Until it is drawn anew it grows like a picture.
    fn transform(self, drawn: f32, frame: Vec2) -> UiTransform {
        let middle = 0.5 * frame + (0.5 - self.middle) * self.side;
        let way = middle - 0.5 * drawn;
        UiTransform {
            translation: Val2::px(way.x, way.y),
            scale: Vec2::splat(self.side / drawn),
            ..default()
        }
    }
}

/// The room of the sheet on a screen for fingers, in pixels of the page. The legend stands on its left.
fn frame(form: Form) -> Rect {
    let [left, edge] = form.pick([424.0, 20.0], [ENDS + LEGEND + 14.0, 12.0]);
    Rect {
        min: Vec2::new(left, edge),
        max: form.room - Vec2::new(ENDS, edge),
    }
}

/// Width of the legend on a phone
const LEGEND: f32 = 232.0;

/// The room in which the sheet moves.
#[derive(Component)]
pub struct Frame;

/// The sheet that can be clicked, and whatever on it stands for a point of the world. The last one lies on top.
#[derive(Component)]
pub struct Paper {
    things: Vec<(Rect, Vec3)>,
    /// The side with which it was drawn.
    pub side: f32,
}

impl Paper {
    /// What is meant by a point of the sheet, given as shares of its side: the nearest thing within reach, or the ground.
    pub fn place(&self, share: Vec2, reach: f32, map: &Map, realm: &Realm) -> Vec3 {
        let at = share * self.side;
        let far = |rect: &Rect| at.distance(at.clamp(rect.min, rect.max));
        let within = self.things.iter().rev().filter(|(rect, _)| far(rect) <= reach);
        let nearest = within.min_by(|(one, _), (other, _)| {
            let middle = |rect: &Rect| at.distance(rect.center());
            let (one, other) = ([far(one), middle(one)], [far(other), middle(other)]);
            // Without any reach the one on top counts.
            let by_middle = if reach > 0.0 {
                one[1].total_cmp(&other[1])
            } else {
                Ordering::Equal
            };
            one[0].total_cmp(&other[0]).then(by_middle)
        });
        nearest.map_or_else(
            || {
                let chart = map.chart(realm);
                let at = chart.land(share * chart.side);
                Vec3::new(at.x, realm.solids.ground(at.x, at.y), at.y)
            },
            |(_, place)| *place,
        )
    }
}

/// What a sign on the map stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sign {
    /// With his yaw
    Hero(f32),
    Goal,
    Altar,
    People,
    Unknown,
}

impl Sign {
    /// Its size, its ground and its edge.
    fn look(self) -> (f32, Color, Color) {
        match self {
            Self::Hero(_) => (31.0, Color::srgb(0.10, 0.17, 0.11), GOLD),
            Self::Goal => (27.0, Color::srgb(0.32, 0.11, 0.05), GOLD),
            Self::Altar => (22.0, Color::srgb(0.07, 0.27, 0.31), IVORY),
            Self::People => (22.0, Color::srgb(0.33, 0.20, 0.09), IVORY),
            Self::Unknown => (20.0, pen(), paper()),
        }
    }

    /// Whether it stands exactly on its point and everything else makes room for it.
    fn is_fixed(self) -> bool {
        matches!(self, Self::Hero(_) | Self::Goal)
    }

    /// Whether a name next to it could be taken for its own.
    fn is_place(self) -> bool {
        matches!(self, Self::Goal | Self::Altar | Self::Unknown)
    }

    /// Draws it into a node of its size.
    fn draw(self, parent: &mut Parent, place: Node) {
        let (size, ground, edge) = self.look();
        let node = Node {
            width: px(size),
            height: px(size),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(percent(50)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..place
        };
        let mut sign = parent.spawn((
            node,
            BackgroundColor(ground.with_alpha(0.94)),
            BorderColor::all(edge),
            Pickable::IGNORE,
        ));
        match self {
            Self::Hero(yaw) => {
                // The yaw counts anticlockwise from the north, and the screen clockwise.
                let turned = UiTransform::from_rotation(Rot2::radians(-yaw));
                sign.with_child((symbol(Symbol::Arrow, 0.72 * size, GOLD), turned));
            }
            Self::Goal => {
                sign.with_child(symbol(Symbol::Marker, 0.7 * size, GOLD));
            }
            Self::Altar => {
                sign.with_child(symbol(Symbol::Altar, 0.72 * size, IVORY));
            }
            Self::People => {
                sign.with_child(symbol(Symbol::Talk, 0.68 * size, IVORY));
            }
            Self::Unknown => {
                sign.with_child(strong(text(key!("mappa-ignoto-segno")), 0.68 * size, paper()));
            }
        }
    }
}

/// Lays the sheet where the fingers want it.
pub fn follow_the_view(
    view: Res<View>,
    form: Res<Form>,
    frames: Query<(), With<Frame>>,
    mut papers: Query<(&Paper, &mut UiTransform)>,
) {
    if frames.is_empty() || !view.is_changed() {
        return;
    }
    for (paper, mut transform) in &mut papers {
        transform.set_if_neq(view.transform(paper.side, frame(*form).size()));
    }
}

pub fn map(sheet: &mut Parent, slide: Slide, facts: &Facts, back: Key) {
    let form = *facts.form;
    shade(sheet, 0.90);
    if !form.is_small {
        hints(sheet, form, None, Some(back));
    }
    let land = &facts.land;
    let Some(realm) = land.realm.as_deref() else { return };
    // Whatever has no name is part of a place that has one.
    let named = realm
        .places
        .landmarks
        .iter()
        .filter(|landmark| !landmark.name.is_empty());
    let found = facts.running().map_or(&[][..], |game| &game.places_found);
    let is_found = |landmark: &&Landmark| found.iter().any(|name| name == landmark.name);
    let places = named.clone().filter(|landmark| !landmark.is_zone());
    let (all, seen) = (places.clone().count() as u32, places.filter(is_found).count() as u32);
    let name = |landmark: &Landmark| say(facts, landmark.name, &[]);
    let room = frame(form);
    let view = land.view.within(room.size());
    let drawn = if form.is_touch { view.side } else { SIDE };
    let plan = Plan::new(Scene {
        realm,
        side: drawn,
        letters: facts.fits(USUAL, USUAL.map(larger)),
        chart: land.map.chart(realm),
        hero: land.hero(realm),
        goal: land.goal.0,
        route: &land.journey.route,
        people: land.people.iter().map(|person| person.translation).collect(),
        sketches: &land.map.sketches,
        found: named
            .filter(is_found)
            .map(|landmark| (landmark, name(landmark)))
            .collect(),
    });

    let legend = |side: &mut Parent| {
        let [size, gap] = form.pick([18.0, 12.0], [16.0, 8.0]);
        let mut legend = |sign: Sign, label: Key| {
            let room = Node {
                width: px(34),
                justify_content: JustifyContent::Center,
                ..row(0.0)
            };
            side.spawn((row(gap), Pickable::IGNORE)).with_children(|line| {
                line.spawn((room, Pickable::IGNORE))
                    .with_children(|room| sign.draw(room, Node::default()));
                line.spawn((words(text(label), size, IVORY), rim()));
            });
        };
        legend(Sign::Hero(0.0), key!("mappa-tu"));
        if land.goal.0.is_some() {
            legend(Sign::Goal, key!("mappa-meta"));
        }
        legend(Sign::Altar, key!("mappa-altare"));
        if !land.people.is_empty() {
            legend(Sign::People, key!("mappa-persone"));
        }
        if seen < all {
            legend(Sign::Unknown, key!("mappa-ignoto"));
        }
        let score = fill(
            key!("mappa-trovati"),
            &[("trovati", seen.into()), ("tutti", all.into())],
        );
        let below = Node {
            margin: UiRect::top(px(form.pick(14, 5))),
            ..default()
        };
        let size = form.pick(17.0, 15.0);
        side.spawn((words(score, size, MIST), rim(), below.clone()));
        if form.is_touch {
            side.spawn((words(text(key!("mappa-dita")), size, MIST), rim(), below.clone()));
        }
        if land.map.travels {
            let travels = if form.is_touch {
                key!("mappa-viaggio-tocco")
            } else {
                key!("mappa-viaggio")
            };
            side.spawn((words(text(travels), size, MIST), rim(), below));
        }
    };
    let paper_node = Node {
        width: px(drawn),
        height: px(drawn),
        flex_shrink: 0.0,
        ..default()
    };
    // Only for whoever is faster than the pen there is no picture.
    let picture = land.map.picture.clone();
    let ground = picture.is_none().then(|| BackgroundColor(paper()));
    let draw = |sheet: &mut Parent, laid: UiTransform, node: Node| {
        let mut paper_sheet = sheet.spawn((plan.paper(), node, laid));
        if let Some(picture) = picture {
            paper_sheet.insert(ImageNode::new(picture));
        }
        if let Some(ground) = ground {
            paper_sheet.insert(ground);
        }
        if land.map.travels && !form.is_touch {
            paper_sheet.insert(hand());
        }
        paper_sheet.with_children(|paper| plan.draw(paper));
    };

    if form.is_touch {
        let side = Node {
            position_type: PositionType::Absolute,
            left: px(form.pick(64.0, ENDS)),
            top: px(form.pick(0.0, HEAD + 4.0)),
            bottom: form.pick(px(64), auto()),
            width: px(form.pick(330.0, LEGEND)),
            justify_content: form.pick(JustifyContent::Center, JustifyContent::FlexStart),
            ..column(form.pick(9.0, 5.0))
        };
        if form.is_small {
            let head = Node {
                position_type: PositionType::Absolute,
                left: px(ENDS),
                top: px(10),
                ..row(14.0)
            };
            sheet.spawn((head, Pickable::IGNORE)).with_children(|head| {
                tap(head, Action::Back, None, form.finger());
                head.spawn((strong(text(key!("mappa-titolo")), 27.0, IVORY), rim()));
            });
        }
        sheet.spawn((side, slide, Pickable::IGNORE)).with_children(|side| {
            if !form.is_small {
                heading(side, key!("mappa-titolo"));
            }
            legend(side);
        });
        let place = Node {
            position_type: PositionType::Absolute,
            left: px(room.min.x),
            top: px(room.min.y),
            width: px(room.width()),
            height: px(room.height()),
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        };
        sheet.spawn((Frame, place, Pickable::IGNORE)).with_children(|frame| {
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                ..paper_node
            };
            draw(frame, view.transform(drawn, room.size()), node);
        });
        return;
    }
    let both = Node {
        position_type: PositionType::Absolute,
        left: px(40),
        right: px(40),
        top: px(0),
        // The hints stay free.
        bottom: px(64),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..row(64.0)
    };
    sheet.spawn((both, slide, Pickable::IGNORE)).with_children(|both| {
        let side = Node {
            width: px(330),
            ..column(9.0)
        };
        both.spawn((side, Pickable::IGNORE)).with_children(|side| {
            heading(side, key!("mappa-titolo"));
            legend(side);
        });
        draw(both, UiTransform::default(), paper_node);
    });
}

impl Plan {
    /// The sheet, which knows that signs, dots and names stand for their places. The hero stands for none, so what lies under him can be
    /// clicked.
    fn paper(&self) -> Paper {
        let square = |middle: Vec2, side: f32| Rect::from_center_size(middle, Vec2::splat(side));
        let names = self.names.iter().filter(|name| !name.is_zone);
        let names = names.map(|name| (name.spot.rect, name.place));
        let dots = self.dots.iter().map(|(at, place)| (square(*at, 2.0 * DOT), *place));
        let signs = self.signs.iter().filter(|set| !matches!(set.sign, Sign::Hero(_)));
        let signs = signs.map(|set| (square(set.middle, set.sign.look().0), set.place));
        Paper {
            things: names.chain(dots).chain(signs).collect(),
            side: self.side,
        }
    }

    fn draw(&self, sheet: &mut Parent) {
        for dot in &self.way {
            spot(sheet, *dot, STEP, RED, paper());
        }
        for written in &self.names {
            if let Some(tie) = written.spot.tie {
                line(sheet, tie);
            }
        }
        for (at, _) in &self.dots {
            spot(sheet, *at, DOT, GOLD, pen());
        }
        let signs = |is_fixed: bool| self.signs.iter().filter(move |set| set.sign.is_fixed() == is_fixed);
        for Set { sign, middle, .. } in signs(false) {
            sign.draw(sheet, place(*middle, Vec2::splat(sign.look().0)));
        }
        for written in &self.names {
            written.draw(sheet);
        }
        for Set { sign, middle, .. } in signs(true) {
            sign.draw(sheet, place(*middle, Vec2::splat(sign.look().0)));
        }
    }
}

/// The place on the sheet for something of this size with its middle here.
fn place(center: Vec2, size: Vec2) -> Node {
    let corner = center - 0.5 * size;
    Node {
        position_type: PositionType::Absolute,
        left: px(corner.x),
        top: px(corner.y),
        width: px(size.x),
        height: px(size.y),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// A round spot of one colour with a rim.
fn spot(sheet: &mut Parent, center: Vec2, size: f32, color: Color, edge: Color) {
    sheet.spawn((
        Node {
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(percent(50)),
            ..place(center, Vec2::splat(size))
        },
        BackgroundColor(color),
        BorderColor::all(edge),
        Pickable::IGNORE,
    ));
}

/// A thin line of ink with a bright edge.
fn line(sheet: &mut Parent, [from, to]: [Vec2; 2]) {
    let way = to - from;
    let turned = UiTransform::from_rotation(Rot2::radians(way.to_angle()));
    for (width, color) in [(4.0, paper()), (1.5, pen())] {
        sheet.spawn((
            place(from.midpoint(to), Vec2::new(way.length(), width)),
            turned,
            BackgroundColor(color),
            Pickable::IGNORE,
        ));
    }
}

impl Written {
    /// On a slip of paper next to its place. The name of a zone is written right on the map, in large letters with a bright edge.
    fn draw(&self, sheet: &mut Parent) {
        let (center, size) = (self.spot.rect.center(), self.spot.rect.size());
        let layout = if self.spot.lines == 1 {
            TextLayout::no_wrap()
        } else {
            TextLayout::justify(Justify::Center)
        };
        if self.is_zone {
            let letters = |color: Color| {
                children![(
                    exact(self.name.as_str(), self.letters, color),
                    LetterSpacing::Px(SPACING),
                    layout
                )]
            };
            let around = (0..8).map(|index| Vec2::from_angle(index as f32 * FRAC_PI_4) * HALO);
            for aside in around {
                sheet.spawn((place(center + aside, size), Pickable::IGNORE, letters(paper())));
            }
            sheet.spawn((place(center, size), Pickable::IGNORE, letters(pen())));
        } else {
            sheet.spawn((
                Node {
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    // Otherwise a word more goes into the first line, and the name reaches from one end to the other.
                    padding: UiRect::horizontal(px(3)),
                    ..place(center, size)
                },
                BackgroundColor(paper().lighter(0.08).with_alpha(0.9)),
                BorderColor::all(pen().with_alpha(0.6)),
                Pickable::IGNORE,
                children![(exact(self.name.as_str(), self.letters, pen()), layout)],
            ));
        }
    }
}

/// The hero is to go where the player clicks on the map, as far as [`Map::travels`] allows it. A click on a sign or a name means its place.
pub fn travel_where_the_map_is_clicked(
    mut click: On<PointerClick>,
    form: Res<Form>,
    papers: Query<&Paper>,
    realm: Option<Res<Realm>>,
    map: Res<Map>,
    sight: Sight,
    mut chosen: MessageWriter<Chosen>,
) {
    let is_other = click.button != PointerButton::Primary || is_of_a_finger(&form, click.pointer.id);
    if !map.travels || is_other || !sight.is_clear() {
        return;
    }
    let (Ok(paper), Some(realm), Some(hit)) = (papers.get(click.entity), realm, click.hit.position) else {
        return;
    };
    // The engine counts from the middle of the sheet, in shares of its sides.
    let place = paper.place(hit.truncate() + 0.5, 0.0, &map, &realm);
    chosen.write(Chosen(Action::Travel(place)));
    click.propagate(false);
}

#[cfg(test)]
mod tests;
