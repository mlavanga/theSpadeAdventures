//! Where to go: the compass with the next goal at the top, the enemy that the hero aims at below it, and the seeds at the upper left.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Body, Enemy, Game, Hero, Life, MainCamera, Places, Realm, Target};
use ts_core::{Progress, SEEDS};
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::eye::Eye;
use crate::look::{Dark, GOLD, IVORY, LIFE, NIGHT, Symbol, dark, rim, strong, symbol, words};

/// Width of the compass. It shows a little more than half a turn, so that east and west are there while the camera looks north.
const WIDTH: f32 = 460.0;
const HALF: f32 = WIDTH / 2.0;
const PIXELS_PER_RADIAN: f32 = WIDTH / (1.16 * PI);
/// Angle between two marks.
const MARK: f32 = FRAC_PI_2 / PER_QUARTER as f32;
const PER_QUARTER: i32 = 6;
/// The marks go so many quarters of a turn around on both sides, so that the strip never ends.
const QUARTERS: i32 = 3;

#[derive(Resource)]
pub struct Compass {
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
    target: Entity,
    target_name: Entity,
    target_life: Entity,
    /// Above the head of the enemy
    pointer: Entity,
    seeds: [Entity; SEEDS as usize],
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let place = Node {
        position_type: PositionType::Absolute,
        top: px(18),
        left: percent(50),
        margin: UiRect::left(px(-HALF)),
        width: px(WIDTH),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    };
    let place = commands.spawn((place, Pickable::IGNORE, ChildOf(root))).id();
    let board = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::bottom(px(5)),
        ..default()
    };
    let ground = dark(Dark::Middle, 0.80);
    let board = commands.spawn((board, ground, Pickable::IGNORE, ChildOf(place))).id();
    let window = Node {
        width: px(WIDTH),
        height: px(34),
        overflow: Overflow::clip(),
        ..default()
    };
    let window = commands.spawn((window, Pickable::IGNORE, ChildOf(board))).id();
    let strip = Node {
        position_type: PositionType::Absolute,
        left: px(HALF),
        height: percent(100),
        ..default()
    };
    let strip = commands
        .spawn((strip, UiTransform::IDENTITY, Pickable::IGNORE, ChildOf(window)))
        .id();
    let marks = QUARTERS * PER_QUARTER;
    for index in (-marks..=marks).filter(|index| index % PER_QUARTER != 0) {
        mark(commands, strip, index);
    }
    let letters = std::array::from_fn(|quarter| {
        let index = (quarter as i32 - QUARTERS) * PER_QUARTER;
        (mark(commands, strip, index), along(index))
    });
    // The way that the camera looks.
    let needle = Node {
        position_type: PositionType::Absolute,
        left: px(HALF - 1.0),
        bottom: px(0),
        width: px(2),
        height: px(7),
        ..default()
    };
    commands.spawn((needle, BackgroundColor(IVORY), Pickable::IGNORE, ChildOf(window)));

    let holder = Node {
        width: px(WIDTH),
        height: px(20),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let holder = commands.spawn((holder, Pickable::IGNORE, ChildOf(board))).id();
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

    let target = Node {
        margin: UiRect::top(px(8)),
        padding: UiRect::axes(px(18), px(6)),
        border_radius: BorderRadius::all(px(9)),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(5),
        ..default()
    };
    let target = commands
        .spawn((
            target,
            BackgroundColor(NIGHT.with_alpha(0.72)),
            Pickable::IGNORE,
            ChildOf(place),
        ))
        .id();
    let target_name = commands.spawn((strong("", 17.0, IVORY), ChildOf(target))).id();
    let track = Node {
        width: px(240),
        height: px(9),
        border_radius: BorderRadius::all(px(3)),
        overflow: Overflow::clip(),
        ..default()
    };
    let track = commands
        .spawn((
            track,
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
            ChildOf(track),
        ))
        .id();

    let row = Node {
        position_type: PositionType::Absolute,
        left: px(28),
        top: px(22),
        padding: UiRect::axes(px(12), px(6)),
        border_radius: BorderRadius::all(px(12)),
        column_gap: px(8),
        ..default()
    };
    let row = commands
        .spawn((
            row,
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
        strip,
        letters,
        marker,
        goal,
        distance,
        rise,
        rise_arrow,
        rise_metres,
        target,
        target_name,
        target_life,
        pointer,
        seeds,
    });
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

/// The next thing to do, to which the golden marker leads. It is remembered: between two seeds at nearly the same distance the nearest one is
/// another one after every few steps, and nobody follows a marker that jumps.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goal {
    /// A game has just begun, or nothing is left to do.
    #[default]
    None,
    Seed(u8),
    /// The heart of the forest
    Heart,
}

/// Another seed becomes the goal when the hero comes by: when it is nearer than so many metres, and nearer than this share of the way to the
/// one that is shown.
const NEAR: f32 = 40.0;
const NEARER: f32 = 0.6;

impl Goal {
    /// What it is now for somebody at this place: a seed until it has been taken, then the nearest one that is missing, then the heart.
    /// Nothing after the end.
    fn next(self, game: &Progress, places: &Places, from: Vec3) -> Self {
        if game.is_won {
            return Self::None;
        }
        let far = |seed: u8| places.seeds[usize::from(seed)].distance(from);
        let missing = (0..SEEDS).filter(|seed| !game.has_seed(*seed));
        let Some(nearest) = missing.min_by(|a, b| far(*a).total_cmp(&far(*b))) else {
            return Self::Heart;
        };
        let shown = match self {
            Self::Seed(seed) => seed,
            // The guards of the first one are made for whoever is new here (assets/data/encounters.ron).
            _ if game.seeds_found == 0 => 0,
            // Whoever goes on with his game sees the same as before.
            _ => nearest,
        };
        let comes_by = far(nearest) < NEAR.min(NEARER * far(shown));
        Self::Seed(if comes_by || game.has_seed(shown) {
            nearest
        } else {
            shown
        })
    }

    pub fn place(self, places: &Places) -> Option<Vec3> {
        match self {
            Self::None => None,
            Self::Seed(seed) => places.seeds.get(usize::from(seed)).copied(),
            Self::Heart => Some(places.heart),
        }
    }

    fn name(self) -> Option<Key> {
        match self {
            Self::None => None,
            Self::Seed(_) => Some(key!("meta-seme")),
            Self::Heart => Some(key!("meta-cuore")),
        }
    }
}

/// Another game begins or goes on.
pub fn forget(mut goal: ResMut<Goal>) {
    *goal = Goal::None;
}

pub fn choose(
    game: Option<Res<Game>>,
    realm: Option<Res<Realm>>,
    heroes: Query<&Body, With<Hero>>,
    mut goal: ResMut<Goal>,
) {
    if let (Some(game), Some(realm), Some(hero)) = (game, realm, heroes.iter().next()) {
        let next = goal.next(&game.0, &realm.places, hero.mover.feet);
        goal.set_if_neq(next);
    }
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
}

fn metres(metres: u32) -> String {
    fill(key!("misura-metri"), &[("metri", metres.into())])
}

pub fn show(
    compass: Res<Compass>,
    goal: Res<Goal>,
    realm: Option<Res<Realm>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<&Transform, With<Hero>>,
    mut brush: Brush,
    mut told: Local<Told>,
) {
    let (Some(camera), Some(hero)) = (cameras.iter().next(), heroes.iter().next()) else {
        return;
    };
    let heading = bearing(camera.forward().into());
    let turned = -(heading * PIXELS_PER_RADIAN).round();
    brush.shift(compass.strip, turned, 0.0);
    // Cut off at the end, an O would be a C.
    for (letter, at) in compass.letters {
        brush.show(letter, (at + turned).abs() < HALF - 11.0);
    }
    let place = realm.and_then(|realm| goal.place(&realm.places));
    brush.show(compass.marker, place.is_some());
    let before = *told;
    let mut now = Told {
        goal: *goal,
        ..default()
    };
    if let Some(place) = place {
        let way = place - hero.translation;
        let x = aside(way, camera.forward().into()) * PIXELS_PER_RADIAN;
        let x = x.clamp(-HALF + 10.0, HALF - 10.0);
        brush.shift(compass.marker, x.round(), 0.0);
        now.metres = rounded(way.length());
        now.rise = rise(way.y, before.rise);
    }
    *told = now;
    if now.goal != before.goal {
        brush.write(compass.goal, now.goal.name().map(text).unwrap_or_default());
    }
    if (now.goal, now.metres) != (before.goal, before.metres) {
        let far = place.map(|_| metres(now.metres));
        brush.write(compass.distance, far.unwrap_or_default());
    }
    if now.rise != before.rise {
        brush.show(compass.rise, now.rise != 0);
        brush.turn(compass.rise_arrow, if now.rise < 0 { PI } else { 0.0 });
        brush.write(compass.rise_metres, metres(now.rise.unsigned_abs()));
    }
}

/// Where the arrow of an enemy stands, and how far it is turned. Over his head it points down. If he is out of the picture, or as good as,
/// it stays at the edge and points to him. `aside` is the angle from where the camera looks to him, for the one behind it.
fn held(head: Option<Vec2>, aside: f32, screen: Vec2) -> (Vec2, f32) {
    // At the lower edge the bars, the weapons and the powers come first.
    let (first, last) = (Vec2::new(30.0, 48.0), screen - Vec2::new(30.0, 130.0));
    // From the side to the middle of the lower edge while he goes behind the camera
    let behind = || screen * Vec2::new(0.5 + 1.5 * aside.sin(), 0.5 - 1.5 * aside.cos());
    let head = head.unwrap_or_else(behind);
    let mut place = head.clamp(first, last.max(first));
    if place.x < 210.0 && place.y < 115.0 {
        // Below the seeds, not on them
        place.y = 115.0;
    }
    let way = head - place;
    let turn = if way == Vec2::ZERO {
        0.0
    } else {
        f32::atan2(-way.x, way.y)
    };
    (place, turn)
}

/// Size of the arrow above the enemy, and its distance from the head in metres.
const POINTER: f32 = 36.0;
const ABOVE: f32 = 0.35;

pub fn show_target(
    time: Res<Time>,
    compass: Res<Compass>,
    target: Res<Target>,
    enemies: Query<(&Enemy, &Life, Option<&Body>, Option<&Transform>)>,
    eye: Eye,
    mut brush: Brush,
    mut shown: Local<Option<Entity>>,
) {
    let aimed = target.0.and_then(|entity| Some((entity, enemies.get(entity).ok()?)));
    brush.show(compass.target, aimed.is_some());
    let mut place = None;
    if let Some((entity, (enemy, life, body, transform))) = aimed {
        if shown.replace(entity) != Some(entity) {
            brush.write(compass.target_name, text(names::enemy(enemy.kind)));
        }
        brush.fill(compass.target_life, life.share());
        if let (Some(body), Some(transform)) = (body, transform) {
            let head = transform.translation + Vec3::Y * (body.mover.shape.height + ABOVE);
            let aside = eye.way(head).map(|(way, forward)| aside(way, forward));
            place = aside
                .zip(eye.screen())
                .map(|(aside, screen)| held(eye.see(head), aside, screen));
        }
    }
    brush.show(compass.pointer, place.is_some());
    if let Some((place, turn)) = place {
        brush.shift(
            compass.pointer,
            place.x,
            place.y - 4.0 * (time.elapsed_secs() * 5.0).sin().abs(),
        );
        brush.turn(compass.pointer, turn);
    }
}

/// Colour of a seed that nobody has found yet.
const MISSING: Color = Color::srgba(0.72, 0.75, 0.69, 0.40);

pub fn show_seeds(compass: Res<Compass>, game: Option<Res<Game>>, mut brush: Brush) {
    let Some(game) = game.filter(DetectChanges::is_changed) else {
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

    pub fn pointer(&self) -> Entity {
        self.pointer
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
    use ts_core::{Difficulty, HeroId};

    use super::*;

    /// After a roll the troll was below the picture, and nothing told where.
    #[test]
    fn the_arrow_of_an_enemy_out_of_the_picture_points_to_him_from_its_edge() {
        let screen = Vec2::new(1280.0, 720.0);
        let over = Vec2::new(500.0, 300.0);
        assert_eq!(held(Some(over), 0.0, screen), (over, 0.0));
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
            let (place, turn) = held(head, aside, screen);
            assert!(inner.contains(place), "{head:?}, {aside}: {place}");
            assert!(!Rect::new(0.0, 0.0, 190.0, 80.0).contains(place), "it hides the seeds");
            let points = Rot2::radians(turn) * Vec2::Y;
            assert!(points.dot(way) > 0.9, "{head:?}, {aside}: {points}");
        }
        // It slides along the edge while he goes around behind the camera.
        let around = |step: u32| held(None, PI * (0.5 + step as f32 / 100.0), screen).0;
        for step in 1..=100 {
            let far = around(step).distance(around(step - 1));
            assert!(far < 65.0, "{far} pixels at step {step}");
        }
    }

    #[test]
    fn the_goal_is_a_seed_until_it_is_taken_and_at_last_the_heart() {
        // As in the real forest: the first two are 102 and 106 metres away from the start.
        let places = Places {
            seeds: [
                Vec3::new(-71.5, 1.1, 17.3),
                Vec3::new(70.2, 10.7, 10.8),
                Vec3::new(-2.3, -0.8, -83.3),
            ],
            ..default()
        };
        let start = Vec3::new(0.0, -1.2, 90.0);
        let mut game = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        let begin = |game: &Progress, from: Vec3| Goal::None.next(game, &places, from);
        assert_eq!(begin(&game, start), Goal::Seed(0));
        let first = Goal::Seed(0);
        // 60 metres from the second one and 82 from the first one, then 39 and 103: on the way, but not there yet, and then there.
        assert_eq!(first.next(&game, &places, Vec3::new(10.2, 10.7, 10.8)), first);
        assert_eq!(first.next(&game, &places, Vec3::new(31.2, 10.7, 10.8)), Goal::Seed(1));
        // Somebody who has gone on with his game right between two of them, 35 and 40 metres away: nearer, but not by much.
        let close = Places {
            seeds: [Vec3::X * -40.0, Vec3::X * 35.0, Vec3::Z * 300.0],
            ..default()
        };
        assert_eq!(first.next(&game, &close, Vec3::ZERO), first);
        // It has been taken, and the way leads to the nearest one from here.
        game.seeds_found = 0b001;
        assert_eq!(first.next(&game, &places, places.seeds[0]), Goal::Seed(2));
        assert_eq!(first.next(&game, &places, start), Goal::Seed(1));
        assert_eq!(begin(&game, start), Goal::Seed(1));
        // The second one was the first that he took. The way leads to the third one, and does so when he goes on another day.
        game.seeds_found = 0b010;
        assert_eq!(Goal::Seed(1).next(&game, &places, places.seeds[1]), Goal::Seed(2));
        assert_eq!(begin(&game, places.seeds[1]), Goal::Seed(2));
        game.seeds_found = 0b111;
        assert_eq!(Goal::Seed(1).next(&game, &places, start), Goal::Heart);
        game.is_won = true;
        assert_eq!(Goal::Heart.next(&game, &places, start), Goal::None);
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
