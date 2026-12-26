//! The pages under fingers. One finger chooses what it taps, moves the list, a scale or the map, or swipes to the next hero. Two fingers make the
//! map larger. A finger that has moved something chooses nothing, and nothing stays lit where it was.
//!
//! The clicks of the engine are of no use here: they come however far a finger has moved, and not at all if it goes down and up within one
//! frame. So the observers of the pointer leave fingers to this file.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::SystemParam;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, DefaultUiCamera, UiGlobalTransform};
use bevy::window::PrimaryWindow;
use ts_contracts::{PlaySound, Realm, Sound};
use ts_core::HeroId;

use crate::flow::{Action, Chosen, Page, Pages};
use crate::items::{Item, Press, Sight};
use crate::look::{Dark, GOLD, approach, blend, dark};
use crate::map::Map;
use crate::options::{Change, Choice, STEPS};
use crate::pages::map::{Frame, Paper, View};
use crate::screen::Form;

/// Logical pixels that a finger may stray and still mean what it touched first, and those of a swipe.
const SLOP: f32 = 10.0;
const SWIPE: f32 = 40.0;
/// Seconds after which a page takes fingers. The second tap of a double one is not meant for it.
const SETTLES: f32 = 0.2;
/// Seconds in which a list that glides loses about two thirds of its speed, and the pixels per second at which it rests.
const GLIDES: f32 = 0.32;
const RESTS: f32 = 14.0;
/// Seconds of the last way that count for the speed of a list when the finger lifts.
const FEELS: f32 = 0.04;
/// A mouse, as long as the player uses fingers. Browsers report a pen like that.
const PEN: u64 = u64::MAX;

pub fn build(app: &mut App) {
    app.init_resource::<Hand>().init_resource::<Rolled>();
}

/// A scale that follows the finger, and how many of its steps are lit.
#[derive(Component, Clone, Copy, Debug)]
pub struct Slider {
    pub choice: Choice,
    pub lit: u8,
}

/// The ground of something to press, which shines while a finger is on it. This is its colour at rest.
#[derive(Component)]
pub struct Soft(Color);

/// So whatever can be pressed is seen without any light that wanders over it. It is dark enough for bright words in front of the sky.
pub const SOFT: Color = Color::srgba(0.30, 0.30, 0.27, 0.80);
/// Of what can be pressed on a ground that is soft itself.
pub const SOFTER: Color = Color::srgba(0.96, 0.94, 0.88, 0.10);

/// The ground of something to press.
pub fn soft(ground: Color) -> impl Bundle {
    (Soft(ground), BackgroundColor(ground))
}

/// What moves in its room. There is at most one of them on a page.
#[derive(Component)]
pub struct Roll;

/// The dark end of a list that goes on: the lower one or the upper one.
#[derive(Component)]
pub struct End {
    is_below: bool,
}

/// The thin bar beside a list, as long as the share of it that can be seen.
#[derive(Component)]
pub struct Bar;

/// How far the list of the page has moved. This outlives its nodes, because a page is drawn anew whenever something on it changes.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Rolled {
    /// Pixels of the page that have gone out at the top, and how many more it becomes per second.
    pub at: f32,
    speed: f32,
    /// Height of its room, and how far it can move at most.
    room: f32,
    pub most: f32,
}

impl Rolled {
    fn goes_on(self, is_below: bool) -> Visibility {
        let is_more = if is_below {
            self.at < self.most - 1.0
        } else {
            self.at > 1.0
        };
        if is_more {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    }

    /// Top and height of the bar.
    fn bar(self) -> [Val; 2] {
        let share = self.room / (self.room + self.most).max(1.0);
        [self.at * share, self.room * share].map(px)
    }
}

/// Something that may be longer than its room and then moves under the finger. Dark ends and a thin bar say that it goes on.
pub fn list(
    parent: &mut ChildSpawnerCommands,
    rolled: &Rolled,
    node: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let room = Node {
        flex_direction: FlexDirection::Column,
        min_height: px(0),
        flex_shrink: 1.0,
        ..default()
    };
    parent.spawn((room.clone(), Pickable::IGNORE)).with_children(|frame| {
        let rolls = Node {
            overflow: Overflow::scroll_y(),
            ..room
        };
        frame
            .spawn((Roll, rolls, ScrollPosition(Vec2::Y * rolled.at), Pickable::IGNORE))
            .with_children(|rolls| {
                // Whatever is directly in it would be pressed together until it fits.
                let whole = Node {
                    flex_shrink: 0.0,
                    ..node
                };
                rolls.spawn((whole, Pickable::IGNORE)).with_children(content);
            });
        for is_below in [false, true] {
            let place = Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: if is_below { auto() } else { px(0) },
                bottom: if is_below { px(0) } else { auto() },
                height: px(34),
                ..default()
            };
            let ground = dark(if is_below { Dark::Bottom } else { Dark::Top }, 0.92);
            frame.spawn((
                End { is_below },
                place,
                ground,
                rolled.goes_on(is_below),
                Pickable::IGNORE,
            ));
        }
        let [top, height] = rolled.bar();
        let bar = Node {
            position_type: PositionType::Absolute,
            right: px(-9),
            width: px(4),
            top,
            height,
            border_radius: BorderRadius::all(px(2)),
            ..default()
        };
        let is_there = rolled.most > 1.0;
        frame.spawn((
            Bar,
            bar,
            BackgroundColor(GOLD.with_alpha(0.55)),
            if is_there {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
            Pickable::IGNORE,
        ));
    });
}

/// What the fingers on the page do. There are never more than two.
#[derive(Resource, Debug, Default)]
pub struct Hand {
    fingers: Vec<Finger>,
    /// The page that they touch, and how long it has been there.
    page: Option<Page>,
    seconds: f32,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    /// Where it went down, where it was in the last frame, and where it is: in pixels of the screen.
    from: Vec2,
    last: Vec2,
    at: Vec2,
    is_lifted: bool,
    under: Under,
    does: Does,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// It may still mean what lies under it.
    Waits,
    Rolls,
    Slides,
    MovesTheMap,
    Swipes,
    Nothing,
}

/// What it went down on.
#[derive(Clone, Copy, Debug, Default)]
struct Under {
    thing: Option<(Entity, Thing)>,
    track: Option<Track>,
    is_on_list: bool,
    is_on_map: bool,
}

#[derive(Clone, Copy, Debug)]
enum Thing {
    Item(Item),
    Press(Action),
}

/// Where a scale lies, in pixels of the screen. The scale itself is drawn anew with every step.
#[derive(Clone, Copy, Debug)]
struct Track {
    choice: Choice,
    left: f32,
    width: f32,
    lit: u8,
}

impl Track {
    /// The step under the finger, if it is another one than before.
    fn step(&mut self, at: Vec2) -> Option<Action> {
        let share = (at.x - self.left) / self.width.max(1.0);
        let step = (share.clamp(0.0, 1.0) * f32::from(STEPS)).round() as u8;
        let is_new = self.lit != step;
        self.lit = step;
        is_new.then_some(Action::Change(self.choice, Change::To(step)))
    }
}

impl Finger {
    /// It has left its place, so it moves something from now on. A scale lies along the way of the finger, a list across it.
    fn begin(&mut self, page: Page, slop: f32) {
        let way = self.at - self.from;
        let is_level = way.x.abs() > way.y.abs();
        self.does = if self.under.track.is_some() && is_level {
            Does::Slides
        } else if self.under.is_on_map {
            Does::MovesTheMap
        } else if page == Page::Heroes && is_level {
            Does::Swipes
        } else if self.under.is_on_list {
            Does::Rolls
        } else {
            Does::Nothing
        };
        // Nothing jumps.
        self.last = self.from + way.clamp_length_max(slop);
    }
}

impl Hand {
    /// What shines because a finger rests on it: its node, and its number if it is one of the items.
    pub fn pressed(&self) -> Option<(Entity, Option<usize>)> {
        let finger = self.fingers.iter().find(|finger| finger.does == Does::Waits)?;
        finger.under.thing.map(|(entity, thing)| match thing {
            Thing::Item(item) => (entity, Some(item.index)),
            Thing::Press(_) => (entity, None),
        })
    }

    fn hear(&mut self, id: u64, phase: TouchPhase, at: Vec2, find: impl FnOnce() -> Option<Finger>) {
        if phase == TouchPhase::Started {
            if self.fingers.len() < 2
                && let Some(finger) = find()
            {
                self.fingers.push(finger);
            }
            return;
        }
        let mut fingers = self.fingers.iter_mut();
        let Some(finger) = fingers.find(|finger| finger.id == id && !finger.is_lifted) else {
            return;
        };
        match phase {
            TouchPhase::Canceled => (finger.does, finger.is_lifted) = (Does::Nothing, true),
            TouchPhase::Ended => (finger.at, finger.is_lifted) = (at, true),
            _ => finger.at = at,
        }
    }
}

type Spot = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Option<&'static CalculatedClip>,
);

fn contains(
    (node, transform, visibility, clip): (
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
    ),
    at: Vec2,
) -> bool {
    visibility.get() && clip.is_none_or(|clip| clip.contains_point(at)) && node.contains_point(*transform, at)
}

/// Whatever a finger can meet on a page.
#[derive(SystemParam)]
pub struct Meets<'w, 's> {
    things: Query<'w, 's, (Entity, Spot, Option<&'static Item>, Option<&'static Press>), Or<(With<Item>, With<Press>)>>,
    sliders: Query<'w, 's, (&'static Slider, Spot)>,
    lists: Query<'w, 's, Spot, With<Roll>>,
    frames: Query<'w, 's, Spot, With<Frame>>,
    papers: Query<'w, 's, (&'static Paper, &'static ComputedNode, &'static UiGlobalTransform)>,
    map: Res<'w, Map>,
    realm: Option<Res<'w, Realm>>,
}

impl Meets<'_, '_> {
    fn under(&self, at: Vec2) -> Under {
        let things = self.things.iter().filter(|(_, spot, ..)| contains(*spot, at));
        // The smaller one lies on the larger one.
        let size = |node: &ComputedNode| node.size.element_product();
        let thing = things.min_by(|(_, one, ..), (_, other, ..)| size(one.0).total_cmp(&size(other.0)));
        let thing = thing.and_then(|(entity, _, item, press)| {
            let item = item.map(|item| Thing::Item(*item));
            Some((entity, item.or_else(|| press.map(|press| Thing::Press(press.0)))?))
        });
        let mut sliders = self.sliders.iter();
        let track = sliders
            .find(|(_, spot)| contains(*spot, at))
            .map(|(slider, spot)| Track {
                choice: slider.choice,
                left: spot.1.translation.x - 0.5 * spot.0.size.x,
                width: spot.0.size.x,
                lit: slider.lit,
            });
        Under {
            thing,
            track,
            is_on_list: self.lists.iter().any(|spot| contains(spot, at)),
            is_on_map: self.frames.iter().any(|spot| contains(spot, at)),
        }
    }

    /// The place of the world under the finger, or that of the nearest sign or name in its reach.
    fn place(&self, at: Vec2, reach: f32) -> Option<Vec3> {
        let realm = self.realm.as_deref().filter(|_| self.map.travels)?;
        let (paper, node, transform) = self.papers.iter().next()?;
        let share = node.normalize_point(*transform, at)? + 0.5;
        Some(paper.place(share, reach * node.inverse_scale_factor, &self.map, realm))
    }
}

pub fn feel(
    mut touches: MessageReader<TouchInput>,
    time: Res<Time<Real>>,
    (interface, cameras): (DefaultUiCamera, Query<&Camera>),
    (windows, mouse): (
        Query<&Window, With<PrimaryWindow>>,
        Option<Res<ButtonInput<MouseButton>>>,
    ),
    (form, scale): (Res<Form>, Res<UiScale>),
    sight: Sight,
    meets: Meets,
    mut hand: ResMut<Hand>,
    mut rolled: ResMut<Rolled>,
    mut view: ResMut<View>,
    mut pages: ResMut<Pages>,
    mut chosen: MessageWriter<Chosen>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let camera = interface.get().and_then(|camera| cameras.get(camera).ok());
    // Pixels of the screen for a logical one, and pixels of the page for one of the screen.
    let Some(density) = camera.and_then(Camera::target_scaling_factor) else {
        return;
    };
    let share = 1.0 / (density * scale.0).max(f32::EPSILON);
    let delta = time.delta_secs().max(1e-4);
    let top = pages.top();
    if hand.page != top {
        // What lies on the screen since the page before means nothing here.
        hand.fingers.clear();
        (hand.page, hand.seconds) = (top, 0.0);
    }
    hand.seconds += delta;
    let Some(page) = top else {
        touches.clear();
        return;
    };

    let is_open = hand.seconds > SETTLES && sight.is_clear();
    let is_gliding = rolled.speed != 0.0;
    let meet = |id: u64, at: Vec2| {
        is_open.then(|| {
            let under = meets.under(at);
            // Whoever stops a list wants nothing of what comes to rest under his finger.
            let does = if is_gliding && under.is_on_list {
                Does::Rolls
            } else {
                Does::Waits
            };
            Finger {
                id,
                from: at,
                last: at,
                at,
                is_lifted: false,
                under,
                does,
            }
        })
    };
    for touch in touches.read() {
        let at = touch.position * density;
        hand.hear(touch.id, touch.phase, at, || meet(touch.id, at));
    }
    let pointer = windows.iter().next().and_then(Window::physical_cursor_position);
    if form.is_touch
        && let (Some(mouse), Some(at)) = (mouse, pointer)
    {
        let pen = [
            (mouse.just_pressed(MouseButton::Left), TouchPhase::Started),
            (mouse.pressed(MouseButton::Left), TouchPhase::Moved),
            (mouse.just_released(MouseButton::Left), TouchPhase::Ended),
        ];
        for (_, phase) in pen.into_iter().filter(|(is_so, _)| *is_so) {
            hand.hear(PEN, phase, at, || meet(PEN, at));
        }
    }

    if let [one, two] = &mut hand.fingers[..] {
        // Two of them mean the map or nothing.
        let is_pinch = one.under.is_on_map && two.under.is_on_map;
        if is_pinch && one.does != Does::Nothing {
            one.does = Does::MovesTheMap;
        }
        two.does = if is_pinch { Does::MovesTheMap } else { Does::Nothing };
    }
    for finger in &mut hand.fingers {
        if finger.does == Does::Waits && finger.at.distance(finger.from) > SLOP * density {
            finger.begin(page, SLOP * density);
        }
        match finger.does {
            Does::Rolls => {
                let way = (finger.last.y - finger.at.y) * share;
                rolled.at += way;
                rolled.speed = approach_speed(rolled.speed, way / delta, delta);
            }
            Does::Slides => {
                let step = finger.under.track.as_mut().and_then(|track| track.step(finger.at));
                chosen.write_batch(step.map(Chosen));
            }
            _ => {}
        }
    }
    if let Some((frame, place, ..)) = meets.frames.iter().next() {
        let size = frame.size * frame.inverse_scale_factor;
        let from_middle = |at: Vec2| (at - place.translation) * frame.inverse_scale_factor;
        let mut fingers = hand.fingers.iter().filter(|finger| finger.does == Does::MovesTheMap);
        let ways = [fingers.next(), fingers.next()].map(|finger| finger.map(|finger| [finger.last, finger.at]));
        match ways {
            [Some([last, at]), None] if last != at => view.grip(from_middle(last), from_middle(at), 1.0, size),
            [Some([a, b]), Some([c, d])] if [a, c] != [b, d] => {
                let growth = b.distance(d).max(1.0) / a.distance(c).max(1.0);
                view.grip(from_middle(a.midpoint(c)), from_middle(b.midpoint(d)), growth, size);
            }
            _ => {}
        }
    }

    for finger in hand.fingers.iter_mut().filter(|finger| finger.is_lifted) {
        match finger.does {
            Does::Swipes => {
                let way = finger.at.x - finger.from.x;
                let next = pages.lit() as isize - way.signum() as isize;
                if way.abs() > SWIPE * density && (0..HeroId::ALL.len() as isize).contains(&next) {
                    move_light(&mut pages, &mut sounds, next as usize);
                }
            }
            Does::Waits => {
                let under = &mut finger.under;
                let action = if let Some(track) = &mut under.track {
                    track.step(finger.at)
                } else if let Some((_, Thing::Item(item))) = under.thing {
                    if page == Page::Heroes && pages.lit() != item.index {
                        // First the hero comes and is looked at.
                        move_light(&mut pages, &mut sounds, item.index);
                        None
                    } else {
                        pages.light(item.index);
                        Some(item.action)
                    }
                } else if let Some((_, Thing::Press(action))) = under.thing {
                    Some(action)
                } else if under.is_on_map {
                    meets.place(finger.at, 22.0 * density).map(Action::Travel)
                } else {
                    None
                };
                chosen.write_batch(action.map(Chosen));
            }
            _ => {}
        }
    }
    hand.fingers.retain(|finger| !finger.is_lifted);
    for finger in &mut hand.fingers {
        finger.last = finger.at;
    }
    let holds = |does: Does| hand.fingers.iter().filter(|finger| finger.does == does).count();
    if holds(Does::Rolls) == 0 && rolled.speed != 0.0 {
        rolled.at += rolled.speed * delta;
        rolled.speed *= (-delta / GLIDES).exp();
        if rolled.speed.abs() < RESTS {
            rolled.speed = 0.0;
        }
    }
    // While two fingers stretch the map it grows as a picture. Afterwards names and signs find their room anew.
    let is_stretched = meets.papers.iter().any(|(paper, ..)| paper.side != view.side);
    if is_stretched && !meets.frames.is_empty() && holds(Does::MovesTheMap) < 2 {
        pages.is_stale = true;
    }
}

fn move_light(pages: &mut Pages, sounds: &mut MessageWriter<PlaySound>, item: usize) {
    pages.light(item);
    sounds.write(PlaySound {
        sound: Sound::MenuMove,
        at: None,
    });
}

/// The speed of the last moments: a finger that rests before it lifts pushes nothing.
fn approach_speed(speed: f32, now: f32, delta: f32) -> f32 {
    speed + (now - speed) * (1.0 - (-delta / FEELS).exp())
}

/// Moves the list of the page and shows whether it goes on.
pub fn roll(
    mut rolled: ResMut<Rolled>,
    mut lists: Query<(&mut ScrollPosition, &ComputedNode), With<Roll>>,
    mut ends: Query<(&End, &mut Visibility), Without<Bar>>,
    mut bars: Query<(&mut Node, &mut Visibility), With<Bar>>,
) {
    let Some((mut position, node)) = lists.iter_mut().next() else {
        return;
    };
    // Before it has been laid out it has no size.
    if node.size.y > 0.0 {
        let [room, whole] = [node.size.y, node.content_size.y].map(|pixels| pixels * node.inverse_scale_factor);
        (rolled.room, rolled.most) = (room, (whole - room).max(0.0));
        let at = rolled.at.clamp(0.0, rolled.most);
        if at != rolled.at {
            (rolled.at, rolled.speed) = (at, 0.0);
        }
    }
    let now = *rolled;
    if position.0.y != now.at {
        position.0.y = now.at;
    }
    for (end, mut visibility) in &mut ends {
        visibility.set_if_neq(now.goes_on(end.is_below));
    }
    for (mut node, mut visibility) in &mut bars {
        let [top, height] = now.bar();
        if (node.top, node.height) != (top, height) {
            (node.top, node.height) = (top, height);
        }
        let is_there = now.most > 1.0;
        visibility.set_if_neq(if is_there {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Whatever is pressed shines as long as the finger rests on it, and fades quickly afterwards.
pub fn glow(time: Res<Time<Real>>, hand: Res<Hand>, mut grounds: Query<(Entity, &Soft, &mut BackgroundColor)>) {
    const FADES: f32 = 0.12;
    let pressed = hand.pressed().map(|(entity, _)| entity);
    for (entity, &Soft(rests), mut ground) in &mut grounds {
        let shines = blend(rests, GOLD, 0.45);
        if Some(entity) == pressed {
            ground.set_if_neq(BackgroundColor(shines));
        } else if ground.0 != rests {
            // From the alpha of the one to that of the other.
            let whole = shines.alpha() - rests.alpha();
            let left = approach(
                (ground.0.alpha() - rests.alpha()) / whole,
                0.0,
                time.delta_secs(),
                FADES,
            );
            ground.0 = if left > 0.0 { blend(rests, shines, left) } else { rests };
        }
    }
}
