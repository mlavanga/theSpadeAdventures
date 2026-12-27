//! Room around the camera. The picture fills the whole screen of a phone, and the camera looks out through a hole in it. Whatever the player reads or
//! presses and would lie there moves towards the middle, together with everything that hangs in the same corner, so that the distances stay.
//! Grounds and shades stay where they are and go on below the hole.
//!
//! A thing counts at the place where the player finds it: what glides in at the one to which it goes, and what stays shifted at the one where it
//! stands, like a hint that stands lower for as long as the fight with a lord or a journey lasts. What hangs nowhere and is only shifted about, like
//! the arrow to an enemy beside the picture, goes around the hole.
//!
//! The display and the pages know nothing of that. Nearly everywhere the hole lies in the edge that they leave free anyway, and then nothing
//! moves.

use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{OverflowAxis, UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;
use ts_contracts::{Means, Pad};

/// Logical pixels that stay free around a hole.
const GAP: f32 = 3.0;
/// Things that are further away from it are not looked at, even if they are just gliding to their place.
const NEAR: f32 = 80.0;
/// Nothing moves further than this share of the width of the window.
const MOST: f32 = 0.2;
/// What covers more than this share of the width or of the height is a ground.
const GROUND: f32 = 0.5;
/// Seconds after which a thing that keeps its shift stands there. Nobody sees so short a time, and nothing that glides rests for so long.
const STANDS: f32 = 0.05;

/// Where the screen has holes, in pixels of the window. The system tells it (`system.rs` and `ios.rs`).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Holes(pub Vec<Rect>);

#[cfg(any(target_os = "ios", test))]
impl Holes {
    /// A system that only knows which part of the window is free: what lies to its left and to its right counts as a hole from top to bottom. The
    /// line for the thumb at the lower edge is thinner than the edge that display and pages leave free anyway.
    pub fn beside(window: Rect, free: Rect) -> Self {
        let (size, free) = (
            window.size(),
            Rect::from_corners(free.min - window.min, free.max - window.min),
        );
        let sides = [
            Rect::new(0.0, 0.0, free.min.x, size.y),
            Rect::new(free.max.x, 0.0, size.x, size.y),
        ];
        Self(sides.into_iter().filter(|side| !side.is_empty()).collect())
    }
}

pub struct HolePlugin;

impl Plugin for HolePlugin {
    fn build(&self, app: &mut App) {
        let has_holes = |holes: Res<Holes>| holes.is_changed() || !holes.0.is_empty();
        // The display has put its things in order by then, and the engine places them right after this.
        let move_all = (forget, make_room)
            .chain()
            .after(UiSystems::Prepare)
            .before(UiSystems::Content);
        // Only now places, shifts, margins and what can be seen belong together. What is found counts for the next picture.
        let look = (find, go_around)
            .chain()
            .after(make_room)
            .after(UiSystems::Layout)
            .after(VisibilitySystems::VisibilityPropagate);
        app.init_resource::<Holes>()
            .init_resource::<Room>()
            .add_systems(PostUpdate, (move_all, look).run_if(has_holes));
    }
}

/// What moves together: everything of one layer that hangs at the same side and at the same height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    layer: i32,
    is_left: bool,
    height: Height,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Height {
    Top,
    Middle,
    Bottom,
}

/// What a place depends on besides the hole: the size of the window, the scale of the interface, which is another one on the pages than in the
/// forest, and what the player uses.
type Screen = (UVec2, f32, Means);

/// The way of each corner in pixels of the design. It never gets shorter, or a hint that comes and goes would push its neighbours to and fro.
/// And it is kept for every screen, or a page would jump whenever it opens.
#[derive(Resource, Default)]
struct Room {
    ways: Vec<(Screen, Corner, f32)>,
    screen: Screen,
}

impl Room {
    fn way(&self, corner: Corner) -> f32 {
        let is_it = |(screen, of, _): &&(Screen, Corner, f32)| *screen == self.screen && *of == corner;
        self.ways.iter().find(is_it).map_or(0.0, |(.., way)| *way)
    }

    fn lengthen(&mut self, corner: Corner, to: f32) {
        let screen = self.screen;
        let mut ways = self.ways.iter_mut();
        match ways.find(|(on, of, _)| *on == screen && *of == corner) {
            Some((.., way)) => *way = way.max(to),
            None => self.ways.push((screen, corner, to)),
        }
    }
}

/// On whatever has moved.
#[derive(Component, Clone, Copy, Debug)]
struct Moved {
    /// The margin that it has without a hole, and the one that it got here. If it has another one, somebody has changed it since.
    own: UiRect,
    now: UiRect,
    /// Its ways to the right and to the left.
    ways: [f32; 2],
}

/// A group of things that hangs at the edge of the window by itself.
struct Group {
    entity: Entity,
    layer: i32,
    /// By how much the thing and everything around it are shifted just now.
    drift: Vec2,
}

/// A thing near a hole: by how much it is shifted, and for how many seconds this has been so, to the side and down.
type Drift = (Entity, Vec2, Vec2);

type Branch = (
    &'static Node,
    &'static ComputedNode,
    &'static UiTransform,
    Option<&'static ChildOf>,
    Option<&'static GlobalZIndex>,
    Option<&'static Moved>,
);

#[derive(SystemParam)]
struct Tree<'w, 's> {
    nodes: Query<'w, 's, Branch>,
}

impl Tree<'_, '_> {
    /// The outermost thing around this one that does not fill the window. Nothing if it moves with something else, like a name on the map.
    fn group(&self, of: Entity, window: Vec2) -> Option<Group> {
        let (mut at, mut group, mut drift) = (of, None, Vec2::ZERO);
        loop {
            let (node, size, moved_by, parent, layer, _) = self.nodes.get(at).ok()?;
            if !fills_all(node) {
                group = Some(at);
            }
            drift += moved_by.translation.resolve(
                size.inverse_scale_factor.recip(),
                size.size,
                window,
                size.em_size,
                size.rem_size,
            );
            let Some(parent) = parent else {
                return group.map(|entity| Group {
                    entity,
                    layer: layer.map_or(0, |layer| layer.0),
                    drift,
                });
            };
            at = parent.parent();
            if self.nodes.get(at).is_ok_and(|(node, ..)| cuts_off(node)) {
                return None;
            }
        }
    }

    fn corner(&self, group: &Group, is_left: bool) -> Option<Corner> {
        let (node, ..) = self.nodes.get(group.entity).ok()?;
        let edge = if is_left { node.left } else { node.right };
        let hangs = node.position_type == PositionType::Absolute && matches!(edge, Val::Px(edge) if edge >= 0.0);
        hangs.then(|| Corner {
            layer: group.layer,
            is_left,
            height: match (node.top == Val::Auto, node.bottom == Val::Auto) {
                (false, true) => Height::Top,
                (true, false) => Height::Bottom,
                _ => Height::Middle,
            },
        })
    }

    /// Whether it hangs nowhere: it begins beyond the edge of the window, and only its shift brings it to its place.
    fn floats(&self, thing: Entity, window: Vec2) -> bool {
        let begins_beyond = |node: &Node| matches!(node.left, Val::Px(edge) if edge < 0.0);
        self.group(thing, window).is_some_and(|group| group.entity == thing)
            && self.nodes.get(thing).is_ok_and(|(node, ..)| begins_beyond(node))
    }
}

fn fills_all(node: &Node) -> bool {
    [node.width, node.height]
        .iter()
        .all(|side| matches!(side, Val::Percent(share) if *share >= 100.0))
}

fn cuts_off(node: &Node) -> bool {
    [node.overflow.x, node.overflow.y] == [OverflowAxis::Clip; 2]
}

type Looks = (
    Entity,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Has<Text>,
    Option<&'static ImageNode>,
    Option<&'static Pad>,
    Option<&'static Pickable>,
);

/// Whatever the player reads or presses.
#[derive(SystemParam)]
struct Things<'w, 's>(Query<'w, 's, Looks>);

impl Things<'_, '_> {
    /// All that can be seen within this part of the window, with the place that each takes.
    fn within(&self, area: Rect, window: Vec2) -> impl Iterator<Item = (Entity, Rect)> {
        let things = self.0.iter();
        things.filter_map(move |(entity, node, place, visibility, is_text, image, pad, pointer)| {
            // A ground is stretched, and a picture is not.
            let is_picture = image.is_some_and(|image| !matches!(image.image_mode, NodeImageMode::Stretch));
            let is_button = pad.is_some() || pointer.is_none_or(|pointer| pointer.is_hoverable);
            let size = node.size;
            let is_ground = size.x > GROUND * window.x || size.y > GROUND * window.y;
            let is_there = visibility.get() && size.min_element() > 0.0;
            let place = Rect::from_center_size(place.translation, size);
            let counts = is_there && !is_ground && (is_text || is_picture || is_button);
            (counts && !place.intersect(area).is_empty()).then_some((entity, place))
        })
    }
}

/// Another hole: everything goes back to its place and starts again.
fn forget(
    (holes, scale, means): (Res<Holes>, Res<UiScale>, Res<Means>),
    windows: Query<&Window, With<PrimaryWindow>>,
    mut room: ResMut<Room>,
) {
    let size = windows.iter().next().map_or(UVec2::ZERO, Window::physical_size);
    let screen = (size, scale.0, *means);
    if room.screen != screen {
        room.screen = screen;
    }
    if holes.is_changed() {
        room.ways.clear();
    }
}

/// Finds what lies under a hole, and how far its corner has to move.
fn find(
    (holes, time): (Res<Holes>, Res<Time<Real>>),
    windows: Query<&Window, With<PrimaryWindow>>,
    things: Things,
    tree: Tree,
    mut room: ResMut<Room>,
    mut drifts: Local<[Vec<Drift>; 2]>,
) {
    let Some(window) = windows.iter().next() else { return };
    let (size, scale) = (window.physical_size().as_vec2(), window.scale_factor());
    let [before, now] = &mut *drifts;
    std::mem::swap(before, now);
    now.clear();
    for hole in &holes.0 {
        let is_left = hole.center().x < 0.5 * size.x;
        let taken = hole.inflate(GAP * scale);
        for (entity, place) in things.within(hole.inflate(NEAR * scale), size) {
            let Some(group) = tree.group(entity, size) else {
                continue;
            };
            // To the side and down each by itself: a hint still glides in from the left while it stands lower already.
            let last = before.iter().find(|(of, ..)| *of == entity);
            let rests = last.map_or(Vec2::ZERO, |(_, drift, rests)| {
                let is_same = group.drift.cmpeq(*drift);
                Vec2::select(is_same, *rests + time.delta_secs(), Vec2::ZERO)
            });
            now.push((entity, group.drift, rests));
            let is_gliding = rests.cmplt(Vec2::splat(STANDS));
            let left = Vec2::select(is_gliding, group.drift, Vec2::ZERO);
            let place = Rect::from_center_size(place.center() - left, place.size());
            let Some(corner) = tree
                .corner(&group, is_left)
                .filter(|_| !place.intersect(taken).is_empty())
            else {
                continue;
            };
            let Ok((_, node, .., moved)) = tree.nodes.get(group.entity) else {
                continue;
            };
            let per_pixel = node.inverse_scale_factor;
            let [from_left, from_right] = moved.map_or([0.0; 2], |moved| moved.ways);
            // Where it would be if nothing had moved yet, and from there past the hole.
            let way = if is_left {
                from_left + (taken.max.x - place.min.x) * per_pixel
            } else {
                from_right + (place.max.x - taken.min.x) * per_pixel
            };
            room.lengthen(corner, way.min(MOST * size.x * per_pixel).ceil());
        }
    }
}

/// Leads whatever floats past the hole: beside it by the whole way, and above and below it by less and less, so that nothing jumps. The engine works
/// out all places anew for each picture, so this costs no other layout and leaves nothing behind.
fn go_around(
    holes: Res<Holes>,
    windows: Query<&Window, With<PrimaryWindow>>,
    tree: Tree,
    mut things: ParamSet<(Things, Query<&mut UiGlobalTransform>)>,
    mut ways: Local<Vec<(Entity, f32)>>,
) {
    let Some(window) = windows.iter().next() else { return };
    let (size, scale) = (window.physical_size().as_vec2(), window.scale_factor());
    let seen = things.p0();
    for hole in &holes.0 {
        let is_left = hole.center().x < 0.5 * size.x;
        let taken = hole.inflate(GAP * scale);
        let near = seen.within(hole.inflate(NEAR * scale), size);
        ways.extend(
            near.filter(|(thing, _)| tree.floats(*thing, size))
                .filter_map(|(thing, place)| {
                    let apart = (taken.min.y - place.max.y).max(place.min.y - taken.max.y);
                    let (way, side) = if is_left {
                        (taken.max.x - place.min.x, 1.0)
                    } else {
                        (place.max.x - taken.min.x, -1.0)
                    };
                    let way = way - apart.max(0.0);
                    (way > 0.0).then_some((thing, side * way))
                }),
        );
    }
    let mut places = things.p1();
    for (thing, way) in ways.drain(..) {
        if let Ok(mut place) = places.get_mut(thing) {
            let mut beside = **place;
            beside.translation.x += way;
            *place = beside.into();
        }
    }
}

/// Moves the corners. A margin does that without touching the place that somebody else has given to a thing.
fn make_room(
    mut commands: Commands,
    room: Res<Room>,
    windows: Query<&Window, With<PrimaryWindow>>,
    moved: Query<(), With<Moved>>,
    mut nodes: ParamSet<(Tree, Query<(Entity, Ref<Node>)>, Query<&mut Node>)>,
    mut groups: Local<Vec<Entity>>,
    mut changes: Local<Vec<(Entity, Moved)>>,
) {
    if room.ways.is_empty() && moved.is_empty() {
        return;
    }
    let Some(window) = windows.iter().next() else { return };
    let size = window.physical_size().as_vec2();
    groups.clear();
    groups.extend(nodes.p1().iter().filter_map(|(entity, node)| {
        let is_new = room.is_changed() || node.is_changed();
        let hangs = node.position_type == PositionType::Absolute && !fills_all(&node);
        (is_new && hangs).then_some(entity)
    }));
    let tree = nodes.p0();
    changes.clear();
    changes.extend(groups.iter().filter_map(|entity| {
        let (node, .., moved) = tree.nodes.get(*entity).ok()?;
        let group = tree.group(*entity, size).filter(|group| group.entity == *entity);
        let ways = [true, false].map(|is_left| {
            let corner = group.as_ref().and_then(|group| tree.corner(group, is_left));
            corner.map_or(0.0, |corner| room.way(corner))
        });
        let own = match moved {
            Some(moved) if moved.now == node.margin => moved.own,
            _ => node.margin,
        };
        let now = UiRect {
            left: further(own.left, ways[0]),
            right: further(own.right, ways[1]),
            ..own
        };
        (now != node.margin).then_some((*entity, Moved { own, now, ways }))
    }));
    let mut nodes = nodes.p2();
    for (entity, moved) in changes.drain(..) {
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.margin = moved.now;
            commands.entity(entity).try_insert(moved);
        }
    }
}

fn further(margin: Val, way: f32) -> Val {
    match margin {
        Val::Px(margin) => px(margin + way),
        _ if way > 0.0 => px(way),
        _ => margin,
    }
}

/// For the scripts that play: what the player should see and lies under a hole.
#[cfg(feature = "testhooks")]
#[derive(SystemParam)]
pub struct Hidden<'w, 's> {
    holes: Option<Res<'w, Holes>>,
    things: Things<'w, 's>,
    names: Query<'w, 's, (Option<&'static Text>, Option<&'static Pad>)>,
}

#[cfg(feature = "testhooks")]
impl Hidden<'_, '_> {
    /// The holes with their corners in logical pixels.
    pub fn holes(&self, window: &Window) -> Vec<[f32; 4]> {
        let holes = self.holes.iter().flat_map(|holes| &holes.0);
        let per_pixel = window.scale_factor().recip();
        holes
            .map(|hole| [hole.min.x, hole.min.y, hole.max.x, hole.max.y].map(|at| at * per_pixel))
            .collect()
    }

    /// The words of whatever lies there, or what it does.
    pub fn names(&self, window: &Window) -> Vec<String> {
        let holes = self.holes.iter().flat_map(|holes| &holes.0);
        let size = window.physical_size().as_vec2();
        holes
            .flat_map(|hole| self.things.within(*hole, size))
            .map(|(entity, _)| match self.names.get(entity) {
                Ok((Some(text), _)) => text.0.clone(),
                Ok((_, Some(pad))) => format!("{:?}", pad.0),
                _ => "a picture or a button".into(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::audio::AudioPlugin;
    use bevy::render::RenderPlugin;
    use bevy::render::settings::WgpuSettings;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::{ExitCondition, WindowResolution};
    use bevy::winit::WinitPlugin;
    use ts_contracts::ContractsPlugin;
    use ts_core::Control;

    use super::*;

    /// A Galaxy S26 Ultra on its side: 2340 x 1080 pixels, and nearly three of them for each logical one.
    const SIZE: Vec2 = Vec2::new(2340.0, 1080.0);
    const PER_LOGICAL: f32 = 2.8125;
    /// Where its camera is.
    const SLIM: Rect = Rect {
        min: Vec2::new(0.0, 510.0),
        max: Vec2::new(104.0, 570.0),
    };
    /// A hole in the corner, as the virtual phone has it, and the same one with the phone turned round.
    const LOWER_LEFT: Rect = Rect {
        min: Vec2::new(0.0, 944.0),
        max: Vec2::new(136.0, 1080.0),
    };
    const UPPER_RIGHT: Rect = Rect {
        min: Vec2::new(2204.0, 0.0),
        max: Vec2::new(2340.0, 136.0),
    };

    struct Phone(App);

    #[derive(Component)]
    struct Name(&'static str);

    impl Phone {
        fn new() -> Self {
            let mut resolution = WindowResolution::new(SIZE.x as u32, SIZE.y as u32);
            resolution.set_scale_factor(PER_LOGICAL);
            let window = WindowPlugin {
                primary_window: Some(Window {
                    resolution,
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            };
            let render = RenderPlugin {
                render_creation: WgpuSettings {
                    backends: None,
                    ..default()
                }
                .into(),
                ..default()
            };
            let mut app = App::new();
            app.add_plugins(
                DefaultPlugins
                    .set(window)
                    .set(render)
                    .disable::<WinitPlugin>()
                    .disable::<AudioPlugin>()
                    .disable::<bevy::log::LogPlugin>(),
            )
            .add_plugins((ContractsPlugin, HolePlugin));
            app.world_mut().spawn(Camera2d);
            app.finish();
            app.cleanup();
            // Words that name no font get the one of the game. The engine has none of its own, and without a font words have no width.
            let letters = Font::from_bytes(ts_i18n::FONT_REGULAR.to_vec());
            let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
            fonts.insert(&Handle::default(), letters).unwrap();
            let mut phone = Self(app);
            phone.pace(1.0 / 60.0);
            phone
        }

        /// So many seconds lie between two pictures.
        fn pace(&mut self, seconds: f32) {
            let pace = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds));
            self.0.insert_resource(pace);
        }

        /// A layer over the whole window.
        fn layer(&mut self, number: i32) -> Entity {
            let looks = (full(), GlobalZIndex(number), Pickable::IGNORE);
            self.0.world_mut().spawn(looks).id()
        }

        fn add(&mut self, name: &'static str, parent: Entity, what: impl Bundle) -> Entity {
            let place = ChildOf(parent);
            self.0.world_mut().spawn((Name(name), what, place)).id()
        }

        /// A round button with its middle so many logical pixels from the right edge and from the upper one.
        fn button(&mut self, name: &'static str, parent: Entity, right: f32, top: f32) -> Entity {
            let node = Node {
                right: px(right),
                top: px(top),
                ..square(48.0)
            };
            self.add(name, parent, (node, Pad(Control::Pausa), Pickable::IGNORE))
        }

        fn holes(&mut self, holes: &[Rect]) {
            self.0.insert_resource(Holes(holes.to_vec()));
            self.settle();
        }

        /// A fifth of a second. Nothing may need longer to come free.
        fn settle(&mut self) {
            for _ in 0..12 {
                self.0.update();
            }
        }

        /// The next picture, with this thing shifted by so many logical pixels.
        fn shift(&mut self, name: &str, by: Vec2) {
            let world = self.0.world_mut();
            let mut things = world.query::<(&Name, &mut UiTransform)>();
            let (_, mut place) = things.iter_mut(world).find(|(of, _)| of.0 == name).unwrap();
            place.translation = Val2::px(by.x, by.y);
            self.0.update();
        }

        fn place(&mut self, name: &str) -> Rect {
            let world = self.0.world_mut();
            let mut things = world.query::<(&Name, &ComputedNode, &UiGlobalTransform)>();
            let (_, node, place) = things.iter(world).find(|(of, ..)| of.0 == name).unwrap();
            Rect::from_center_size(place.translation, node.size)
        }

        fn is_free(&mut self, name: &str, hole: Rect) -> bool {
            self.place(name).intersect(hole).is_empty()
        }

        /// It stands beside the hole, and not further away than needed, up to the next whole pixel of the design.
        fn is_beside(&mut self, name: &str, hole: Rect) {
            let place = self.place(name);
            let gap = (hole.min.x - place.max.x).max(place.min.x - hole.max.x) / PER_LOGICAL;
            assert!((GAP - 0.5..GAP + 1.5).contains(&gap), "{gap}: {place:?}");
        }
    }

    /// How a thing glides in from the left, from the first picture to the last: at first quickly and then ever slower, within so many pictures.
    fn glide(way: f32, pictures: usize) -> impl Iterator<Item = f32> {
        (1..=pictures).map(move |picture| -way * (1.0 - picture as f32 / pictures as f32).powi(2))
    }

    fn full() -> Node {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        }
    }

    fn square(size: f32) -> Node {
        Node {
            position_type: PositionType::Absolute,
            width: px(size),
            height: px(size),
            ..default()
        }
    }

    #[test]
    fn a_button_under_the_hole_moves_with_its_corner_and_the_rest_stays() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("pause", glass, 17.0, 17.0);
        phone.button("map", glass, 80.0, 17.0);
        let below = Node {
            right: px(17),
            bottom: px(17),
            ..square(80.0)
        };
        phone.add("attack", glass, (below, Pad(Control::Azione), Pickable::IGNORE));
        let other = phone.layer(50);
        phone.button("elsewhere", other, 200.0, 17.0);
        phone.settle();
        let names = ["pause", "map", "attack", "elsewhere"];
        let before = names.map(|name| phone.place(name));
        assert!(!phone.is_free("pause", UPPER_RIGHT));
        phone.holes(&[UPPER_RIGHT]);
        assert!(phone.is_free("pause", UPPER_RIGHT), "{:?}", phone.place("pause"));
        let ways = [0, 1, 2, 3].map(|index| before[index].min - phone.place(names[index]).min);
        assert!(ways[0].x > 0.0 && ways[0].y == 0.0, "{ways:?}");
        assert!((ways[0] - ways[1]).length() <= 1.0, "the distance stays: {ways:?}");
        assert_eq!([ways[2], ways[3]], [Vec2::ZERO; 2]);
        phone.is_beside("pause", UPPER_RIGHT);
    }

    #[test]
    fn nothing_moves_on_a_phone_whose_hole_lies_in_the_free_edge() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("power", glass, 17.0, 120.0);
        phone.button("hint", glass, 17.0, 212.0);
        phone.settle();
        let before = ["power", "hint"].map(|name| phone.place(name));
        let turned = Rect::from_center_size(SIZE - SLIM.center(), SLIM.size());
        for hole in [SLIM, turned] {
            phone.holes(&[hole]);
            assert_eq!(["power", "hint"].map(|name| phone.place(name)), before);
        }
    }

    /// The display lets a hint stand lower by a shift as long as the fight with a lord or a journey lasts (`LOWER` in `crates/hud/src/hints.rs`).
    /// The numbers are those of a Galaxy S26 Ultra. That is no gliding: the hint stays there and is read there.
    #[test]
    fn a_hint_that_stands_lower_for_a_whole_fight_comes_free_as_well() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        let sign = Node {
            left: px(26),
            top: px(132),
            ..square(35.0)
        };
        let lower = UiTransform::from_translation(Val2::px(0.0, 29.0));
        phone.add("hint", glass, (sign, lower, Pad(Control::Azione), Pickable::IGNORE));
        phone.settle();
        assert!(!phone.is_free("hint", SLIM));
        phone.holes(&[SLIM]);
        assert!(phone.is_free("hint", SLIM), "{:?}", phone.place("hint"));
        phone.is_beside("hint", SLIM);
    }

    /// The next hint of the fight glides in while it stands lower already. It makes room at once, or its words would jump when they have arrived,
    /// and its gliding does not count: it ends where the hole does.
    #[test]
    fn a_hint_that_glides_in_lower_makes_room_before_it_has_arrived() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        let sign = Node {
            left: px(26),
            top: px(132),
            ..square(35.0)
        };
        let looks = (
            UiTransform::IDENTITY,
            Visibility::Hidden,
            Pad(Control::Azione),
            Pickable::IGNORE,
        );
        let hint = phone.add("hint", glass, (sign, looks));
        phone.holes(&[SLIM]);
        let above = phone.place("hint");
        phone.0.world_mut().entity_mut(hint).insert(Visibility::Inherited);
        let mut ways = Vec::new();
        for x in glide(20.0, 21) {
            phone.shift("hint", Vec2::new(x, 29.0));
            ways.push(phone.place("hint").min.x - x * PER_LOGICAL);
        }
        phone.is_beside("hint", SLIM);
        assert!(ways[0] - above.min.x <= 1.0, "{ways:?}");
        let late = ways.iter().filter(|way| (*way - ways[20]).abs() > 1.0).count();
        assert!(late <= 6, "it jumps in picture {late} of 21: {ways:?}");
    }

    /// The arrow that points to an enemy beside the picture hangs nowhere: the display only shifts it along the edge, up and down with him. The ring
    /// under the thumb is made in the same way, but it has to stay where the thumb is.
    #[test]
    fn the_arrow_of_an_enemy_goes_around_the_hole_in_a_bow() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        let arrow = Node {
            left: px(-18),
            top: px(-36),
            ..square(36.0)
        };
        let looks = (ImageNode::default(), UiTransform::IDENTITY, Pickable::IGNORE);
        phone.add("arrow", glass, (arrow, looks));
        let ring = Node {
            left: px(-50),
            top: px(-50),
            ..square(100.0)
        };
        phone.add("ring", glass, (ring, UiTransform::IDENTITY, Pickable::IGNORE));
        let screen = SIZE / PER_LOGICAL;
        let turned = Rect::from_center_size(SIZE - SLIM.center(), SLIM.size());
        for (hole, x) in [(SLIM, 30.0), (turned, screen.x - 30.0)] {
            phone.holes(&[hole]);
            phone.shift("ring", Vec2::new(x, 0.5 * screen.y));
            let mut asides = Vec::new();
            for y in (60..330).step_by(2) {
                phone.shift("arrow", Vec2::new(x, y as f32));
                let place = phone.place("arrow");
                assert!(place.intersect(hole).is_empty(), "{y}: {place:?}");
                asides.push((place.center().x / PER_LOGICAL - x).abs());
            }
            assert!(asides[0] < 0.5 && asides[asides.len() - 1] < 0.5, "{asides:?}");
            let jumps = asides.windows(2).map(|two| (two[1] - two[0]).abs());
            assert!(jumps.fold(0.0, f32::max) <= 2.5, "{asides:?}");
            // An enemy that stands still beside the hole: his arrow stands as well.
            let halfway = Vec2::new(x, hole.center().y / PER_LOGICAL);
            phone.shift("arrow", halfway);
            let place = phone.place("arrow");
            phone.settle();
            assert_eq!(phone.place("arrow"), place);
            let ring = phone.place("ring").center() / PER_LOGICAL;
            assert!(ring.distance(Vec2::new(x, 0.5 * screen.y)) < 1.0, "{ring}");
        }
    }

    #[test]
    fn a_phone_that_is_turned_round_gives_every_corner_its_place_back() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("pause", glass, 17.0, 17.0);
        let life = Node {
            position_type: PositionType::Absolute,
            left: px(17),
            bottom: px(17),
            ..default()
        };
        phone.add("life", glass, (life, Text::new("Vita"), Pickable::IGNORE));
        phone.settle();
        let before = ["pause", "life"].map(|name| phone.place(name));
        phone.holes(&[UPPER_RIGHT]);
        assert_eq!(phone.place("life"), before[1]);
        phone.holes(&[LOWER_LEFT]);
        assert_eq!(phone.place("pause"), before[0]);
        assert!(phone.is_free("life", LOWER_LEFT), "{:?}", phone.place("life"));
        phone.holes(&[]);
        assert_eq!(["pause", "life"].map(|name| phone.place(name)), before);
    }

    /// An iPhone keeps the same free on both sides, for the camera and for the round corners, and a line at the lower edge.
    #[test]
    fn both_sides_of_an_iphone_stay_free_and_an_ipad_has_none() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("pause", glass, 17.0, 17.0);
        let life = Node {
            position_type: PositionType::Absolute,
            left: px(17),
            bottom: px(17),
            ..default()
        };
        phone.add("life", glass, (life, Text::new("Vita"), Pickable::IGNORE));
        phone.settle();
        let names = ["pause", "life"];
        let before = names.map(|name| phone.place(name));
        let window = Rect::from_corners(Vec2::ZERO, SIZE);
        let free = Rect::new(166.0, 0.0, SIZE.x - 166.0, SIZE.y - 59.0);
        let Holes(sides) = Holes::beside(window, free);
        assert_eq!(
            sides,
            [
                Rect::new(0.0, 0.0, 166.0, SIZE.y),
                Rect::new(SIZE.x - 166.0, 0.0, SIZE.x, SIZE.y)
            ]
        );
        phone.holes(&sides);
        phone.is_beside("pause", sides[1]);
        phone.is_beside("life", sides[0]);
        let below = Rect::new(0.0, 0.0, SIZE.x, SIZE.y - 56.0);
        assert_eq!(Holes::beside(window, below), Holes::default());
        phone.holes(&[]);
        assert_eq!(names.map(|name| phone.place(name)), before);
    }

    #[test]
    fn grounds_and_shades_go_on_below_the_hole() {
        let mut phone = Phone::new();
        let sheet = phone.layer(50);
        let shade = Node {
            width: percent(90),
            ..full()
        };
        let soft = ImageNode {
            image_mode: NodeImageMode::Stretch,
            ..default()
        };
        phone.add("shade", sheet, (shade, soft, Pickable::IGNORE));
        // The whole page listens on the title.
        phone.add("everything", sheet, full());
        phone.settle();
        let before = ["shade", "everything"].map(|name| phone.place(name));
        phone.holes(&[LOWER_LEFT, UPPER_RIGHT]);
        assert_eq!(["shade", "everything"].map(|name| phone.place(name)), before);
    }

    /// The names on the map belong to their places, and whoever wants to read one moves the map.
    #[test]
    fn what_lies_on_the_map_stays_there() {
        let mut phone = Phone::new();
        let sheet = phone.layer(50);
        let frame = Node {
            left: px(0),
            top: px(0),
            overflow: Overflow::clip(),
            ..square(900.0)
        };
        let frame = phone.add("frame", sheet, (frame, Pickable::IGNORE));
        let paper = phone.add("paper", frame, (full(), Pickable::IGNORE));
        let name = Node {
            left: px(4),
            top: px(345),
            ..square(30.0)
        };
        phone.add("place", paper, (name, Text::new("Radura"), Pickable::IGNORE));
        phone.settle();
        let before = phone.place("place");
        assert!(!phone.is_free("place", LOWER_LEFT));
        phone.holes(&[LOWER_LEFT]);
        assert_eq!(phone.place("place"), before);
    }

    #[test]
    fn a_hint_that_comes_and_goes_pushes_its_neighbours_only_once() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("neighbour", glass, 90.0, 17.0);
        let hint = phone.button("hint", glass, 17.0, 17.0);
        let show = |phone: &mut Phone, is_shown| {
            let looks = if is_shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            phone.0.world_mut().entity_mut(hint).insert(looks);
            phone.settle();
            phone.place("neighbour")
        };
        let before = show(&mut phone, false);
        phone.holes(&[UPPER_RIGHT]);
        assert_eq!(phone.place("neighbour"), before);
        let after = show(&mut phone, true);
        assert!(after.max.x < before.max.x);
        assert_eq!(
            [false, true, false].map(|is_shown| show(&mut phone, is_shown)),
            [after; 3]
        );
    }

    /// A page between both edges gets narrower, and what stands in its middle comes free as well.
    #[test]
    fn a_page_makes_room_on_the_side_of_the_hole() {
        let mut phone = Phone::new();
        let sheet = phone.layer(50);
        let page = Node {
            position_type: PositionType::Absolute,
            left: px(20),
            right: px(20),
            top: px(0),
            bottom: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::FlexEnd,
            ..default()
        };
        let page = phone.add("page", sheet, (page, Pickable::IGNORE));
        let wide = Node {
            width: percent(100),
            ..default()
        };
        let line = phone.add("line", page, (wide, Pickable::IGNORE));
        phone.add("words", line, (Text::new("Riprendi la partita"), Pickable::IGNORE));
        phone.settle();
        let before = phone.place("page");
        phone.holes(&[LOWER_LEFT]);
        assert!(phone.is_free("words", LOWER_LEFT), "{:?}", phone.place("words"));
        assert_eq!(phone.place("page").max.x, before.max.x);
        assert!(phone.place("page").min.x > before.min.x);
    }

    /// Pages glide in, and are made anew whenever something on them changes.
    #[test]
    fn a_new_page_stands_beside_the_hole_from_its_first_picture_on() {
        let mut phone = Phone::new();
        let open = |phone: &mut Phone| {
            let sheet = phone.layer(50);
            let node = Node {
                left: px(17),
                bottom: px(17),
                ..square(60.0)
            };
            phone.add("back", sheet, (node, UiTransform::IDENTITY));
            sheet
        };
        phone.0.insert_resource(Holes(vec![LOWER_LEFT]));
        // As `Slide` in `crates/ui` does it. For one picture the clock stands still, as it does now and then after a hitch.
        let come_in = |phone: &mut Phone| {
            let mut places = Vec::new();
            for (number, x) in glide(34.0, 14).enumerate() {
                phone.shift("back", Vec2::new(x, 0.0));
                places.push(phone.place("back").min.x - x * PER_LOGICAL);
                if number == 4 {
                    phone.pace(0.0);
                    phone.0.update();
                    phone.pace(1.0 / 60.0);
                }
            }
            places
        };
        let sheet = open(&mut phone);
        come_in(&mut phone);
        phone.settle();
        phone.is_beside("back", LOWER_LEFT);
        let place = phone.place("back");
        phone.0.world_mut().entity_mut(sheet).despawn();
        open(&mut phone);
        for at in come_in(&mut phone) {
            assert!((at - place.min.x).abs() <= 1.0, "{at} instead of {}", place.min.x);
        }
        phone.settle();
        assert_eq!(phone.place("back"), place);
    }

    /// The pages are larger than the display, and back in the forest everything has its place at once.
    #[test]
    fn a_page_with_another_scale_makes_nothing_jump() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        phone.button("pause", glass, 17.0, 17.0);
        phone.holes(&[UPPER_RIGHT]);
        let place = phone.place("pause");
        phone.0.insert_resource(UiScale(1.25));
        phone.settle();
        assert!(phone.is_free("pause", UPPER_RIGHT));
        phone.0.insert_resource(UiScale(1.0));
        phone.0.update();
        assert_eq!(phone.place("pause"), place);
    }

    /// The display puts its things in order again when the player changes from fingers to keys.
    #[test]
    fn a_place_that_somebody_else_gives_to_a_thing_counts() {
        let mut phone = Phone::new();
        let glass = phone.layer(10);
        let pause = phone.button("pause", glass, 17.0, 17.0);
        phone.holes(&[UPPER_RIGHT]);
        let moved = phone.place("pause");
        let node = Node {
            right: px(17),
            top: px(17),
            ..square(48.0)
        };
        phone.0.world_mut().entity_mut(pause).insert(node);
        phone.settle();
        assert_eq!(phone.place("pause"), moved);
        let far = Node {
            right: px(300),
            top: px(17),
            ..square(48.0)
        };
        phone.0.world_mut().entity_mut(pause).insert(far);
        phone.0.insert_resource(Means::Touch);
        phone.settle();
        phone.holes(&[]);
        let free = SIZE.x - 300.0 * PER_LOGICAL;
        assert!((phone.place("pause").max.x - free).abs() <= 1.0);
    }
}
