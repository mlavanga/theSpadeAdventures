//! Where to go: the compass with the next goal at the top, the enemy that the hero aims at below it, and the seeds at the upper left.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Body, Enemy, Game, Hero, Life, MainCamera, Realm, Target};
use ts_core::{Progress, SEEDS};
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::eye::Eye;
use crate::look::{GOLD, IVORY, LIFE, NIGHT, Symbol, rim, strong, symbol, words};

/// Width of the compass. It shows a little more than half a turn, so that east and west are there while the camera looks north.
const WIDTH: f32 = 460.0;
const HALF: f32 = WIDTH / 2.0;
const PIXELS_PER_RADIAN: f32 = WIDTH / (1.16 * PI);
/// Angle between two marks.
const MARK: f32 = PI / 12.0;
/// The marks go so many quarters of a turn around on both sides, so that the strip never ends.
const QUARTERS: i32 = 3;

#[derive(Resource)]
pub struct Compass {
    strip: Entity,
    marker: Entity,
    goal: Entity,
    distance: Entity,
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
    let faded = LinearGradient::to_right(vec![
        ColorStop::new(NIGHT.with_alpha(0.0), percent(0)),
        ColorStop::new(NIGHT.with_alpha(0.80), percent(24)),
        ColorStop::new(NIGHT.with_alpha(0.80), percent(76)),
        ColorStop::new(NIGHT.with_alpha(0.0), percent(100)),
    ]);
    let board = commands
        .spawn((board, BackgroundGradient::from(faded), Pickable::IGNORE, ChildOf(place)))
        .id();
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
    let marks = QUARTERS * (FRAC_PI_2 / MARK).round() as i32;
    for index in -marks..=marks {
        mark(commands, strip, index);
    }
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
    // By itself the arrow looks to the right.
    let arrow = UiTransform::from_rotation(Rot2::FRAC_PI_2);
    let pointer = commands
        .spawn((
            pointer,
            UiTransform::IDENTITY,
            Pickable::IGNORE,
            ChildOf(root),
            children![(symbol(Symbol::Chevron, POINTER, GOLD), arrow)],
        ))
        .id();
    let seeds = std::array::from_fn(|_| {
        commands
            .spawn((symbol(Symbol::Seed, 38.0, MISSING), UiTransform::IDENTITY, ChildOf(row)))
            .id()
    });
    commands.insert_resource(Compass {
        strip,
        marker,
        goal,
        distance,
        target,
        target_name,
        target_life,
        pointer,
        seeds,
    });
}

/// One mark of the compass: a letter for each quarter, otherwise a short line.
fn mark(commands: &mut Commands, strip: Entity, index: i32) {
    const LETTERS: [Key; 4] = [
        key!("bussola-nord"),
        key!("bussola-est"),
        key!("bussola-sud"),
        key!("bussola-ovest"),
    ];
    let per_quarter = (FRAC_PI_2 / MARK).round() as i32;
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(index as f32 * MARK * PIXELS_PER_RADIAN - 15.0),
        width: px(30),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let place = commands.spawn((place, Pickable::IGNORE, ChildOf(strip))).id();
    if index % per_quarter == 0 {
        let letter = LETTERS[(index / per_quarter).rem_euclid(4) as usize];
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
}

/// The next thing to do: the nearest seed that is missing, then the heart of the forest. Nothing after the end.
fn goal(game: &Progress, realm: &Realm, from: Vec3) -> Option<(Key, Vec3)> {
    if game.is_won {
        return None;
    }
    let missing = (0..SEEDS).filter(|seed| !game.has_seed(*seed));
    let seeds = missing.map(|seed| realm.places.seeds[usize::from(seed)]);
    let nearest = seeds.min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)));
    let heart = (key!("meta-cuore"), realm.places.heart);
    Some(nearest.map_or(heart, |seed| (key!("meta-seme"), seed)))
}

/// Angle of a direction, clockwise from north.
fn bearing(direction: Vec3) -> f32 {
    f32::atan2(direction.x, -direction.z)
}

/// Far away in steps of five metres, so that the number rests a little.
fn rounded(metres: f32) -> u32 {
    if metres > 20.0 {
        (metres / 5.0).round() as u32 * 5
    } else {
        metres.round() as u32
    }
}

pub fn show(
    compass: Res<Compass>,
    game: Option<Res<Game>>,
    realm: Option<Res<Realm>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<&Transform, With<Hero>>,
    mut brush: Brush,
    // What stands there before the first goal is known is the specimen of the loading screen.
    mut shown: Local<Option<Option<(Key, u32)>>>,
) {
    let (Some(camera), Some(hero)) = (cameras.iter().next(), heroes.iter().next()) else {
        return;
    };
    let heading = bearing(camera.forward().into());
    brush.shift(compass.strip, -(heading * PIXELS_PER_RADIAN).round(), 0.0);
    let (Some(game), Some(realm)) = (game, realm) else {
        return;
    };
    let goal = goal(&game.0, &realm, hero.translation);
    brush.show(compass.marker, goal.is_some());
    let Some((name, place)) = goal else {
        if shown.replace(None) != Some(None) {
            brush.write(compass.goal, "");
            brush.write(compass.distance, "");
        }
        return;
    };
    let way = place - hero.translation;
    let aside = (bearing(way) - heading + PI).rem_euclid(TAU) - PI;
    let x = (aside * PIXELS_PER_RADIAN).clamp(-HALF + 10.0, HALF - 10.0);
    brush.shift(compass.marker, x.round(), 0.0);
    let metres = rounded(way.length());
    let before = shown.replace(Some((name, metres))).flatten();
    if before.map(|(name, _)| name) != Some(name) {
        brush.write(compass.goal, text(name));
    }
    if before.map(|(_, metres)| metres) != Some(metres) {
        brush.write(
            compass.distance,
            fill(key!("misura-metri"), &[("metri", metres.into())]),
        );
    }
}

/// Size of the arrow above the enemy, and its distance from the head in metres.
const POINTER: f32 = 26.0;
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
            place = eye.see(transform.translation + Vec3::Y * (body.mover.shape.height + ABOVE));
        }
    }
    brush.show(compass.pointer, place.is_some());
    if let Some(place) = place {
        brush.shift(
            compass.pointer,
            place.x,
            place.y - 4.0 * (time.elapsed_secs() * 5.0).sin().abs(),
        );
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
mod tests {
    use ts_core::{Difficulty, HeroId};

    use super::*;

    #[test]
    fn the_goal_is_the_nearest_missing_seed_and_then_the_heart() {
        let (realm, _) = ts_contracts::course();
        let mut game = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        let from = realm.places.seeds[1];
        assert_eq!(goal(&game, &realm, from).unwrap().1, realm.places.seeds[1]);
        game.seeds_found = 0b010;
        assert_ne!(goal(&game, &realm, from).unwrap().1, realm.places.seeds[1]);
        game.seeds_found = 0b111;
        assert_eq!(goal(&game, &realm, from).unwrap().1, realm.places.heart);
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
