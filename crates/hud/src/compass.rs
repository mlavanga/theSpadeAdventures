//! Where to go: the compass with the next goal at the top, the enemy that the hero aims at below it, and the seeds at the upper left.
//!
//! A click on the compass sends the hero to the golden marker. While he goes somewhere by himself, a line below it says so.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::ecs::system::SystemParam;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use ts_contracts::{Body, Enemy, Game, GoalAt, Hero, Journey, Life, MainCamera, Phase, Realm, Target, Travel};
use ts_core::SEEDS;
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::eye::{Eye, place, size};
use crate::form::{Form, Shapes};
use crate::goal::Goal;
use crate::look::{Dark, GOLD, IVORY, LIFE, NIGHT, Symbol, dark, rim, strong, symbol, words};
use crate::{lord, notes, pads, task, vitals};

/// Width of the compass. It shows a little more than half a turn, so that east and west are there while the camera looks north. With fingers
/// the life stands beside it, and it shows less.
const WIDTH: f32 = 460.0;
const NARROW: f32 = 240.0;
/// Its ground gets brighter towards both ends, and there the marker is lost before the sky. So with fingers the ground goes on so far.
const BEYOND: f32 = 40.0;
const PIXELS_PER_RADIAN: f32 = WIDTH / (1.16 * PI);
/// Angle between two marks.
const MARK: f32 = FRAC_PI_2 / PER_QUARTER as f32;
const PER_QUARTER: i32 = 6;
/// The marks go so many quarters of a turn around on both sides, so that the strip never ends.
const QUARTERS: i32 = 3;

#[derive(Resource)]
pub struct Compass {
    place: Entity,
    board: Entity,
    window: Entity,
    needle: Entity,
    holder: Entity,
    strip: Entity,
    /// And where each of them is on the strip
    letters: [(Entity, f32); 2 * QUARTERS as usize + 1],
    marker: Entity,
    goal: Entity,
    distance: Entity,
    /// How much higher or lower it is: the whole, its arrow and its number
    rise: Entity,
    rise_arrow: Entity,
    rise_metres: Entity,
    /// What can be clicked, as long as there is a goal. Everything else lets the pointer through to the forest.
    press: Entity,
    journey: Entity,
    journey_words: Entity,
    target: Entity,
    target_name: Entity,
    target_track: Entity,
    target_life: Entity,
    /// Above the head of the enemy
    pointer: Entity,
    row: Entity,
    seeds: [Entity; SEEDS as usize],
}

/// Gives back its place, for whatever stands there instead of it.
pub fn hang(commands: &mut Commands, root: Entity) -> Entity {
    let place = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(root))).id();
    let ground = dark(Dark::Middle, 0.88);
    let board = (Node::default(), ground, Pickable::IGNORE, ChildOf(place));
    let board = commands.spawn(board).id();
    let window = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(board))).id();
    let strip = (Node::default(), UiTransform::IDENTITY, Pickable::IGNORE);
    let strip = commands.spawn((strip, ChildOf(window))).id();
    let marks = QUARTERS * PER_QUARTER;
    for index in (-marks..=marks).filter(|index| index % PER_QUARTER != 0) {
        mark(commands, strip, index);
    }
    let letters = std::array::from_fn(|quarter| {
        let index = (quarter as i32 - QUARTERS) * PER_QUARTER;
        (mark(commands, strip, index), along(index))
    });
    // The way that the camera looks.
    let needle = (Node::default(), BackgroundColor(IVORY), Pickable::IGNORE);
    let needle = commands.spawn((needle, ChildOf(window))).id();

    let holder = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(board))).id();
    let marker = commands
        .spawn((
            symbol(Symbol::Marker, 20.0, GOLD),
            UiTransform::IDENTITY,
            ChildOf(holder),
        ))
        .id();
    let line = Node {
        column_gap: px(8),
        ..default()
    };
    let line = commands.spawn((line, Pickable::IGNORE, ChildOf(board))).id();
    let goal = commands.spawn((strong("", 16.0, GOLD), rim(), ChildOf(line))).id();
    let distance = commands.spawn((words("", 16.0, IVORY), rim(), ChildOf(line))).id();
    // It hangs beside the words, which stay in the middle whether it is there or not.
    let beside = Node {
        position_type: PositionType::Absolute,
        left: percent(100),
        height: percent(100),
        margin: UiRect::left(px(10)),
        align_items: AlignItems::Center,
        column_gap: px(4),
        ..default()
    };
    let rise = commands
        .spawn((beside, Visibility::Hidden, Pickable::IGNORE, ChildOf(line)))
        .id();
    let rise_arrow = commands
        .spawn((symbol(Symbol::Arrow, 16.0, GOLD), UiTransform::IDENTITY, ChildOf(rise)))
        .id();
    let rise_metres = commands.spawn((words("", 16.0, IVORY), rim(), ChildOf(rise))).id();
    // In the place of the enemy below: as soon as one is near, the journey is over.
    let journey = commands
        .spawn((
            Node::default(),
            BackgroundColor(NIGHT.with_alpha(0.84)),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(board),
        ))
        .id();
    let journey_words = commands.spawn((words("", 16.0, IVORY), ChildOf(journey))).id();
    let all = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let press = commands
        .spawn((all, Visibility::Hidden, ChildOf(board)))
        .observe(set_out)
        .id();

    let target = commands
        .spawn((
            Node::default(),
            BackgroundColor(NIGHT.with_alpha(0.84)),
            Pickable::IGNORE,
            ChildOf(place),
        ))
        .id();
    let target_name = commands.spawn((strong("", 17.0, IVORY), ChildOf(target))).id();
    let target_track = commands
        .spawn((
            Node::default(),
            BackgroundColor(IVORY.with_alpha(0.14)),
            Pickable::IGNORE,
            ChildOf(target),
        ))
        .id();
    let filling = Node {
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let target_life = commands
        .spawn((
            filling,
            BackgroundColor(LIFE),
            UiTransform::IDENTITY,
            Pickable::IGNORE,
            ChildOf(target_track),
        ))
        .id();

    let row = commands
        .spawn((
            Node::default(),
            BackgroundColor(NIGHT.with_alpha(0.80)),
            Pickable::IGNORE,
            ChildOf(root),
        ))
        .id();
    let pointer = Node {
        position_type: PositionType::Absolute,
        left: px(-0.5 * POINTER),
        top: px(-POINTER),
        width: px(POINTER),
        height: px(POINTER),
        ..default()
    };
    // Gold is for what the hero looks for, red for whom he fights.
    let pointer = commands
        .spawn((symbol(Symbol::Aim, POINTER, LIFE), UiTransform::IDENTITY, ChildOf(root)))
        .insert(pointer)
        .id();
    let seeds = std::array::from_fn(|_| {
        commands
            .spawn((symbol(Symbol::Seed, 38.0, MISSING), UiTransform::IDENTITY, ChildOf(row)))
            .id()
    });
    commands.insert_resource(Compass {
        place,
        board,
        window,
        needle,
        holder,
        strip,
        letters,
        marker,
        goal,
        distance,
        rise,
        rise_arrow,
        rise_metres,
        press,
        journey,
        journey_words,
        target,
        target_name,
        target_track,
        target_life,
        pointer,
        row,
        seeds,
    });
    place
}

fn width(form: Form) -> f32 {
    form.pick(WIDTH, NARROW)
}

pub fn arrange(form: Res<Form>, compass: Res<Compass>, mut shapes: Shapes) {
    let width = width(*form);
    let half = 0.5 * width;
    let beyond = form.pick(0.0, BEYOND);
    shapes.node(
        compass.place,
        Node {
            position_type: PositionType::Absolute,
            top: px(form.pick(18.0, 8.0)),
            left: percent(50),
            margin: UiRect::left(px(-half - beyond)),
            width: px(width + 2.0 * beyond),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
    );
    shapes.node(
        compass.board,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::new(px(beyond), px(beyond), px(0), px(5)),
            ..default()
        },
    );
    shapes.node(
        compass.window,
        Node {
            width: px(width),
            height: px(form.pick(34.0, 28.0)),
            overflow: Overflow::clip(),
            ..default()
        },
    );
    shapes.node(
        compass.strip,
        Node {
            position_type: PositionType::Absolute,
            left: px(half),
            height: percent(100),
            ..default()
        },
    );
    shapes.node(
        compass.needle,
        Node {
            position_type: PositionType::Absolute,
            left: px(half - 1.0),
            bottom: px(0),
            width: px(2),
            height: px(form.pick(7.0, 5.0)),
            ..default()
        },
    );
    shapes.node(
        compass.holder,
        Node {
            width: px(width),
            height: px(20),
            justify_content: JustifyContent::Center,
            ..default()
        },
    );
    shapes.node(
        compass.journey,
        Node {
            position_type: PositionType::Absolute,
            top: percent(100),
            margin: UiRect::top(px(form.pick(8.0, 3.0))),
            padding: UiRect::axes(px(14), px(form.pick(5.0, 3.0))),
            border_radius: BorderRadius::all(px(9)),
            ..default()
        },
    );
    shapes.node(
        compass.target,
        Node {
            margin: UiRect::top(px(form.pick(8.0, 3.0))),
            padding: UiRect::axes(px(18), px(form.pick(6.0, 4.0))),
            border_radius: BorderRadius::all(px(9)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(form.pick(5.0, 3.0)),
            ..default()
        },
    );
    shapes.letters(compass.target_name, form.pick(17.0, 16.0));
    shapes.node(
        compass.target_track,
        Node {
            width: px(form.pick(240.0, 200.0)),
            height: px(9),
            border_radius: BorderRadius::all(px(3)),
            overflow: Overflow::clip(),
            ..default()
        },
    );
    // With fingers the bars of the hero are right below the seeds.
    let place = form.pick(
        Vec2::new(28.0, 22.0),
        Vec2::new(vitals::BARS - 2.0, vitals::CORNER - 6.0),
    );
    let inside = form.pick(Vec2::new(12.0, 6.0), Vec2::new(8.0, 2.0));
    shapes.node(
        compass.row,
        Node {
            position_type: PositionType::Absolute,
            left: px(place.x),
            top: px(place.y),
            padding: UiRect::axes(px(inside.x), px(inside.y)),
            border_radius: BorderRadius::all(px(12)),
            column_gap: px(form.pick(8.0, 5.0)),
            ..default()
        },
    );
    for seed in compass.seeds {
        shapes.symbol(seed, form.pick(38.0, 22.0));
    }
}

/// Pixels from the north to a mark on the strip.
fn along(index: i32) -> f32 {
    index as f32 * MARK * PIXELS_PER_RADIAN
}

/// One mark of the compass: a letter for each quarter, otherwise a short line.
fn mark(commands: &mut Commands, strip: Entity, index: i32) -> Entity {
    const LETTERS: [Key; 4] = [
        key!("bussola-nord"),
        key!("bussola-est"),
        key!("bussola-sud"),
        key!("bussola-ovest"),
    ];
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(along(index) - 15.0),
        width: px(30),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let place = commands.spawn((place, Pickable::IGNORE, ChildOf(strip))).id();
    if index % PER_QUARTER == 0 {
        let letter = LETTERS[(index / PER_QUARTER).rem_euclid(4) as usize];
        commands.spawn((strong(text(letter), 19.0, IVORY), rim(), ChildOf(place)));
    } else {
        let line = Node {
            width: px(2),
            height: px(9),
            ..default()
        };
        commands.spawn((
            line,
            BackgroundColor(IVORY.with_alpha(0.45)),
            Pickable::IGNORE,
            ChildOf(place),
        ));
    }
    place
}

/// Angle of a direction, clockwise from north.
fn bearing(direction: Vec3) -> f32 {
    f32::atan2(direction.x, -direction.z)
}

/// Angle from where the camera looks to this direction: positive to the right.
pub fn aside(way: Vec3, forward: Vec3) -> f32 {
    (bearing(way) - bearing(forward) + PI).rem_euclid(TAU) - PI
}

/// Far away in steps of five metres, so that the number rests a little.
fn rounded(metres: f32) -> u32 {
    if metres > 20.0 {
        (metres / 5.0).round() as u32 * 5
    } else {
        metres.round() as u32
    }
}

/// Metres by which the goal has to be higher or lower than the hero before the compass tells it: more than a hill, less than a platform.
const RISE: f32 = 3.0;

/// The height that the compass tells, if it has told this one before. Every hummock changes it a little, so a number that is nearly right
/// stays.
fn rise(metres: f32, told: i32) -> i32 {
    let least = if told == 0 { RISE } else { RISE - 0.5 };
    if metres.abs() <= least {
        0
    } else if told != 0 && (metres - told as f32).abs() < 0.8 {
        told
    } else {
        metres.round() as i32
    }
}

/// What stands below the marker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    goal: Goal,
    metres: u32,
    /// Metres by which it is higher, or lower if this is negative. 0 if nobody has to climb.
    rise: i32,
    journey: Under,
}

/// What the hero does by himself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Under {
    #[default]
    Nothing,
    Looks,
    /// So many metres are left.
    Way(u32),
}

/// Sends the hero to the golden marker.
fn set_out(
    mut click: On<PointerClick>,
    phase: Option<Res<State<Phase>>>,
    goal: Res<GoalAt>,
    mut travels: MessageWriter<Travel>,
) {
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    if is_running
        && click.button == PointerButton::Primary
        && let Some(place) = goal.0
    {
        travels.write(Travel(place));
        click.propagate(false);
    }
}

fn metres(metres: u32) -> String {
    fill(key!("misura-metri"), &[("metri", metres.into())])
}

pub fn show(
    compass: Res<Compass>,
    (goal, at): (Res<Goal>, Res<GoalAt>),
    (journey, target, rival): (Res<Journey>, Res<Target>, Res<lord::Rival>),
    realm: Option<Res<Realm>>,
    form: Res<Form>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<&Transform, With<Hero>>,
    mut brush: Brush,
    mut told: Local<Told>,
) {
    if compass.is_changed() {
        *told = default();
    }
    let half = 0.5 * width(*form);
    let (Some(camera), Some(hero)) = (cameras.iter().next(), heroes.iter().next()) else {
        return;
    };
    let heading = bearing(camera.forward().into());
    let turned = -(heading * PIXELS_PER_RADIAN).round();
    brush.shift(compass.strip, turned, 0.0);
    // Cut off at the end, an O would be a C.
    for (letter, at) in compass.letters {
        brush.show(letter, (at + turned).abs() < half - 11.0);
    }
    // Nobody looks for the way while a lord is there, and the tallest one had his head behind it.
    brush.show(compass.board, rival.0.is_none());
    let place = at.0;
    brush.show(compass.marker, place.is_some());
    brush.show(compass.press, place.is_some());
    let before = *told;
    let mut now = Told {
        goal: *goal,
        journey: match &*journey {
            Journey { to: None, .. } => Under::Nothing,
            _ if target.0.is_some() || rival.0.is_some() => Under::Nothing,
            Journey { is_looking: true, .. } => Under::Looks,
            Journey { metres, .. } => Under::Way(rounded(*metres)),
        },
        ..default()
    };
    if let Some(place) = place {
        let way = place - hero.translation;
        let x = aside(way, camera.forward().into()) * PIXELS_PER_RADIAN;
        let x = x.clamp(-half + 10.0, half - 10.0);
        brush.shift(compass.marker, x.round(), 0.0);
        now.metres = rounded(way.length());
        now.rise = rise(way.y, before.rise);
    }
    *told = now;
    if now.goal != before.goal {
        let name = realm.and_then(|realm| now.goal.name(&realm.places));
        brush.write(compass.goal, name.map(text).unwrap_or_default());
    }
    if (now.goal, now.metres) != (before.goal, before.metres) {
        let far = place.map(|_| metres(now.metres));
        brush.write(compass.distance, far.unwrap_or_default());
    }
    if now.journey != before.journey {
        brush.show(compass.journey, now.journey != Under::Nothing);
        match now.journey {
            // The words stay for whoever sees it go.
            Under::Nothing => {}
            Under::Looks => brush.write(compass.journey_words, text(key!("viaggio-cerca"))),
            Under::Way(metres) => {
                let way = fill(key!("viaggio-verso"), &[("metri", metres.into())]);
                brush.write(compass.journey_words, way);
            }
        }
    }
    if now.rise != before.rise {
        brush.show(compass.rise, now.rise != 0);
        brush.turn(compass.rise_arrow, if now.rise < 0 { PI } else { 0.0 });
        brush.write(compass.rise_metres, metres(now.rise.unsigned_abs()));
    }
}

/// The parts of the display, for the signs that point at enemies.
#[derive(SystemParam)]
pub struct Room<'w, 's> {
    compass: Res<'w, Compass>,
    plate: Res<'w, lord::Plate>,
    rival: Res<'w, lord::Rival>,
    form: Res<'w, Form>,
    line: Res<'w, task::Line>,
    task: Res<'w, task::Shown>,
    board: Res<'w, notes::Board>,
    notes: Res<'w, notes::Notes>,
    nodes: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
}

impl Room<'_, '_> {
    fn taken(&self) -> Taken {
        let part = |node: Entity| self.nodes.get(node).map(|(node, _)| size(node)).unwrap_or_default();
        // Hidden ones have a size as well.
        let [board, below] = match self.rival.0 {
            Some(_) => [Vec2::ZERO, part(self.plate.ground())],
            None => [self.compass.board, self.compass.target].map(part),
        };
        let top = self.form.pick(28.0, 13.0);
        let middle = Vec2::new(0.5 * board.x.max(below.x), top + board.y + below.y);
        let note = self.board.level(&self.notes);
        Taken {
            note: note
                .and_then(|note| self.nodes.get(note).ok())
                .map_or_else(Rect::default, place),
            ..Taken::by(*self.form, self.line.room(*self.form, &self.task, &self.nodes), middle)
        }
    }

    /// Where a sign for somebody stands who is seen here, or who is so far `aside` of where the camera looks if he is behind it.
    pub fn hold(&self, at: Option<Vec2>, aside: f32, screen: Vec2) -> Vec2 {
        held(at, at, aside, screen, self.taken()).0
    }
}

/// What the sign of an enemy must not lie on.
#[derive(Clone, Copy)]
struct Taken {
    /// Pixels at the lower edge: the hero, his bars, his weapons and his powers come first.
    below: f32,
    /// From this corner to here stand the seeds and the task, and with fingers the life.
    upper_left: Vec2,
    /// The compass with whatever hangs below it: so far to both sides of the middle, and so far down.
    upper_middle: Vec2,
    /// And so far from these two corners the buttons for fingers.
    upper_right: Vec2,
    lower_right: Vec2,
    /// Empty as long as no new level is announced
    note: Rect,
}

impl Taken {
    fn by(form: Form, upper_left: Vec2, upper_middle: Vec2) -> Self {
        let [upper_right, lower_right] = pads::taken(form);
        Self {
            below: form.pick(130.0, 76.0),
            upper_left,
            upper_middle,
            upper_right,
            lower_right,
            note: Rect::default(),
        }
    }
}

/// Where the arrow of an enemy stands, and how far it is turned. Over his head it points down. If he is out of the picture, or as good as,
/// it stays at the edge and points to him: to his waist, because his head may be behind the compass while he stands below it. `aside` is the
/// angle from where the camera looks to him, for the one behind it.
fn held(head: Option<Vec2>, waist: Option<Vec2>, aside: f32, screen: Vec2, taken: Taken) -> (Vec2, f32) {
    let (first, last) = (Vec2::new(30.0, 48.0), screen - Vec2::new(30.0, taken.below));
    // From the side to the middle of the lower edge while he goes behind the camera
    let behind = || screen * Vec2::new(0.5 + 1.5 * aside.sin(), 0.5 - 1.5 * aside.cos());
    let head = head.unwrap_or_else(behind);
    let mut place = head.clamp(first, last.max(first));
    // Below or above of what stands in the corners, not on it
    let near = Vec2::new(0.5 * POINTER, POINTER + BOBS);
    let free = taken.upper_left + near;
    if place.x < free.x && place.y < free.y {
        place.y = free.y;
    }
    let free = taken.upper_middle + near;
    if (place.x - 0.5 * screen.x).abs() < free.x && place.y < free.y {
        place.y = free.y;
    }
    let from_right = screen.x - place.x;
    let free = taken.upper_right + near;
    if from_right < free.x && place.y < free.y {
        place.y = free.y;
    }
    let free = Vec2::new(taken.lower_right.x + near.x, screen.y - taken.lower_right.y);
    if from_right < free.x && place.y > free.y {
        place.y = free.y;
    }
    let note = Rect::from_corners(taken.note.min - near.with_y(0.0), taken.note.max + near);
    if !taken.note.is_empty() && note.contains(place) {
        // Above it, or below it, or beside it where the buttons leave no room for that.
        let places = [
            place.with_y(note.min.y),
            place.with_y(note.max.y),
            place.with_x(note.min.x),
        ];
        let is_free = |at: &Vec2| {
            let from_right = screen.x - at.x;
            let is_below = from_right >= taken.upper_right.x + near.x || at.y >= taken.upper_right.y + near.y;
            is_below && (from_right >= free.x || at.y <= free.y)
        };
        place = places.into_iter().find(is_free).unwrap_or(places[2]);
    }
    let way = waist.unwrap_or(head) - place;
    let turn = if head == place { 0.0 } else { f32::atan2(-way.x, way.y) };
    (place, turn)
}

/// Size of the arrow above the enemy, by how much it goes up and down, and its distance from the head in metres.
pub const POINTER: f32 = 36.0;
const BOBS: f32 = 4.0;
const ABOVE: f32 = 0.35;

pub fn show_target(
    time: Res<Time>,
    target: Res<Target>,
    enemies: Query<(&Enemy, &Life, Option<&Body>, Option<&Transform>)>,
    room: Room,
    eye: Eye,
    mut brush: Brush,
    mut shown: Local<Option<Entity>>,
) {
    let (compass, rival) = (&room.compass, &room.rival);
    let aimed = target.0.and_then(|entity| Some((entity, enemies.get(entity).ok()?)));
    // Beside the bar of a lord nobody else has one.
    let is_named = aimed.is_some() && rival.0.is_none();
    brush.show(compass.target, is_named);
    let mut place = None;
    if let Some((entity, (enemy, life, body, transform))) = aimed {
        if shown.replace(entity) != Some(entity) || compass.is_changed() {
            brush.write(compass.target_name, text(names::enemy(enemy.kind)));
        }
        brush.fill(compass.target_life, life.share());
        if let (Some(body), Some(transform)) = (body, transform) {
            let height = body.mover.shape.height;
            let head = transform.translation + Vec3::Y * (height + ABOVE);
            let aside = eye.way(head).map(|(way, forward)| aside(way, forward));
            let waist = eye.see(transform.translation + Vec3::Y * 0.5 * height);
            // A lord is as large as a tree and has his name above him: who sees him needs no arrow.
            let is_plain = |screen: Vec2| {
                let is_seen = waist.is_some_and(|at| Rect::from_corners(Vec2::ZERO, screen).contains(at));
                rival.0 == Some(entity) && is_seen
            };
            place = aside
                .zip(eye.screen().filter(|screen| !is_plain(*screen)))
                .map(|(aside, screen)| held(eye.see(head), waist, aside, screen, room.taken()));
        }
    }
    brush.show(compass.pointer, place.is_some());
    if let Some((place, turn)) = place {
        brush.shift(
            compass.pointer,
            place.x,
            place.y - BOBS * (time.elapsed_secs() * 5.0).sin().abs(),
        );
        brush.turn(compass.pointer, turn);
    }
}

/// Colour of a seed that nobody has found yet.
const MISSING: Color = Color::srgba(0.72, 0.75, 0.69, 0.40);

pub fn show_seeds(compass: Res<Compass>, game: Option<Res<Game>>, mut brush: Brush) {
    let Some(game) = game.filter(|game| game.is_changed() || compass.is_changed()) else {
        return;
    };
    for (seed, node) in (0..SEEDS).zip(compass.seeds) {
        brush.tint(node, if game.0.has_seed(seed) { GOLD } else { MISSING });
    }
}

#[cfg(test)]
impl Compass {
    pub fn marker(&self) -> Entity {
        self.marker
    }

    /// The name of what it stands at
    pub fn goal(&self) -> Entity {
        self.goal
    }

    /// What is dark behind it
    pub fn ground(&self) -> Entity {
        self.board
    }

    pub fn press(&self) -> Entity {
        self.press
    }

    pub fn pointer(&self) -> Entity {
        self.pointer
    }

    /// The bar of whoever the hero aims at
    pub fn target(&self) -> Entity {
        self.target
    }

    pub fn strip(&self) -> Entity {
        self.strip
    }

    pub fn letters(&self) -> [(Entity, f32); 7] {
        self.letters
    }
}

#[cfg(test)]
mod tests {
    use ts_contracts::Means;

    use super::*;

    /// After a roll the troll was below the picture, and nothing told where.
    #[test]
    fn the_arrow_of_an_enemy_out_of_the_picture_points_to_him_from_its_edge() {
        let screen = Vec2::new(1280.0, 720.0);
        // The longest line of a quest, in two rows
        let taken = Vec2::new(412.0, 130.0);
        let middle = Vec2::new(230.0, 156.0);
        let taken_by = Taken::by(Form::default(), taken, middle);
        let held = |head: Option<Vec2>, aside: f32| held(head, head, aside, screen, taken_by);
        let over = Vec2::new(500.0, 300.0);
        assert_eq!(held(Some(over), 0.0), (over, 0.0));
        // His head is behind the compass, and he stands below it.
        let (place, turn) = super::held(
            Some(Vec2::new(500.0, 120.0)),
            Some(Vec2::new(510.0, 330.0)),
            0.0,
            screen,
            taken_by,
        );
        assert!(place.y > middle.y + POINTER && turn.abs() < 0.2, "{place}, {turn}");
        let inner = Rect::new(20.0, 40.0, 1260.0, 600.0);
        for (head, aside, way) in [
            (Some(Vec2::new(2000.0, 300.0)), 0.9, Vec2::X),
            (Some(Vec2::new(-400.0, 300.0)), -0.9, -Vec2::X),
            (Some(Vec2::new(-400.0, 20.0)), -0.9, -Vec2::X),
            (Some(Vec2::new(640.0, 1500.0)), 0.0, Vec2::Y),
            (Some(Vec2::new(640.0, -300.0)), 0.0, -Vec2::Y),
            (None, PI, Vec2::Y),
            (None, 0.02 - PI, Vec2::Y),
            (None, 0.52 * PI, Vec2::X),
            (None, -0.52 * PI, -Vec2::X),
        ] {
            let (place, turn) = held(head, aside);
            assert!(inner.contains(place), "{head:?}, {aside}: {place}");
            let covered = Rect::from_corners(place - Vec2::new(18.0, 36.0), place + Vec2::X * 18.0);
            let task = Rect::from_corners(Vec2::ZERO, taken);
            assert!(
                covered.intersect(task).is_empty(),
                "{place}: it hides the seeds or the task"
            );
            let points = Rot2::radians(turn) * Vec2::Y;
            assert!(points.dot(way) > 0.9, "{head:?}, {aside}: {points}");
        }
        // It slides along the edge while he goes around behind the camera.
        let around = |step: u32| held(None, PI * (0.5 + step as f32 / 100.0)).0;
        for step in 1..=100 {
            let far = around(step).distance(around(step - 1));
            assert!(far < 65.0, "{far} pixels at step {step}");
        }
    }

    #[test]
    fn the_arrow_of_an_enemy_never_lies_on_what_a_finger_presses() {
        for (screen, dp) in [
            ((900.0, 437.8), 1.2162),
            ((932.7, 420.0), 1.0194),
            ((900.0, 562.5), 0.7031),
        ] {
            let screen = Vec2::from(screen);
            let form = Form {
                means: Means::Touch,
                dp,
                lift: if screen.y > 500.0 { 60.0 * dp } else { 0.0 },
            };
            let upper_left = Vec2::new(320.0, 112.0);
            let middle = Vec2::new(160.0, 128.0);
            let taken = Taken::by(form, upper_left, middle);
            let corners = [
                Rect::from_corners(
                    Vec2::new(0.5 * screen.x - middle.x, 0.0),
                    Vec2::new(0.5 * screen.x + middle.x, middle.y),
                ),
                Rect::from_corners(Vec2::ZERO, upper_left),
                Rect::from_corners(
                    Vec2::X * screen,
                    Vec2::new(screen.x - taken.upper_right.x, taken.upper_right.y),
                ),
                Rect::from_corners(screen, screen - taken.lower_right),
            ];
            for step in 0..200 {
                let aside = PI * (step as f32 / 100.0 - 1.0);
                for head in [None, Some(screen * (0.5 + 0.8 * Vec2::new(aside.sin(), -aside.cos())))] {
                    let (place, _) = held(head, head, aside, screen, taken);
                    let arrow = Rect::from_corners(place - Vec2::new(17.0, 35.0), place + Vec2::X * 17.0);
                    for corner in corners {
                        assert!(arrow.intersect(corner).is_empty(), "{place} on {screen}: {corner:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_height_of_the_goal_is_told_when_somebody_has_to_climb_and_rests() {
        assert_eq!([2.9, 3.0, -3.0, 0.0].map(|metres| rise(metres, 0)), [0; 4]);
        assert_eq!((rise(3.2, 0), rise(11.9, 0), rise(-9.8, 0)), (3, 12, -10));
        // Up and down over the hummocks
        assert_eq!([11.4, 12.7, 11.9].map(|metres| rise(metres, 12)), [12; 3]);
        assert_eq!((rise(10.9, 12), rise(2.8, 3), rise(2.4, 3)), (11, 3, 0));
        // From a platform to the ground in one frame
        assert_eq!(rise(-5.0, 12), -5);
    }

    #[test]
    fn north_is_ahead_of_the_camera_at_rest_and_east_to_its_right() {
        assert_eq!(bearing(Vec3::NEG_Z), 0.0);
        assert!((bearing(Vec3::X) - FRAC_PI_2).abs() < 1e-6);
        assert!((bearing(Vec3::NEG_X) + FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn distances_rest_while_the_goal_is_far() {
        assert_eq!((rounded(103.0), rounded(102.0), rounded(12.4)), (105, 100, 12));
    }
}
