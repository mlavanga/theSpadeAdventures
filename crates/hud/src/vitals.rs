//! Life, energy and level at the lower left, and the red edge of the screen.

use bevy::prelude::*;
use ts_contracts::{Energy, Game, Hero, Life, Wound};
use ts_rules::next_level;

use crate::brush::Brush;
use crate::look::{ENERGY, GOLD, IVORY, LIFE, NIGHT, Symbol, approach, strong, symbol};

/// Below this share of life the edge glows until the hero has recovered.
const LOW: f32 = 0.3;
/// Seconds until the light bar behind the life has followed it, and until the edge is clear after a blow.
const GHOST: f32 = 1.4;
const FADES: f32 = 0.7;

#[derive(Resource)]
pub struct Vitals {
    emblem: Entity,
    level: Entity,
    life: Entity,
    ghost: Entity,
    energy: Entity,
    experience: Entity,
}

#[derive(Component)]
pub struct Edge;

/// A track with a filling, each `Brush::fill`ed on its own. Returns the fillings.
fn bar<const N: usize>(commands: &mut Commands, parent: Entity, size: Vec2, fillings: [Color; N]) -> [Entity; N] {
    let round = BorderRadius::all(px(3));
    let track = Node {
        width: px(size.x),
        height: px(size.y),
        border: UiRect::all(px(1)),
        border_radius: round,
        overflow: Overflow::clip(),
        ..default()
    };
    let track = commands
        .spawn((
            track,
            BackgroundColor(NIGHT.with_alpha(0.82)),
            BorderColor::all(IVORY.with_alpha(0.30)),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id();
    fillings.map(|color| {
        let filling = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        };
        let looks = (BackgroundColor(color), UiTransform::IDENTITY, Pickable::IGNORE);
        commands.spawn((filling, looks, ChildOf(track))).id()
    })
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let edge = RadialGradient {
        stops: edge_stops(0.4),
        ..default()
    };
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    commands.spawn((
        Edge,
        full,
        BackgroundGradient::from(edge),
        Pickable::IGNORE,
        ChildOf(root),
    ));

    let place = Node {
        position_type: PositionType::Absolute,
        left: px(28),
        bottom: px(26),
        align_items: AlignItems::Center,
        column_gap: px(14),
        ..default()
    };
    let place = commands.spawn((place, Pickable::IGNORE, ChildOf(root))).id();
    let disc = |size: f32, border: f32| Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(border)),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let medal = commands
        .spawn((
            disc(66.0, 2.0),
            BackgroundColor(NIGHT.with_alpha(0.86)),
            BorderColor::all(GOLD),
            Pickable::IGNORE,
            ChildOf(place),
        ))
        .id();
    let emblem = commands
        .spawn((symbol(Symbol::Emblem, 42.0, IVORY), ChildOf(medal)))
        .id();
    let badge = Node {
        position_type: PositionType::Absolute,
        right: px(-8),
        bottom: px(-6),
        ..disc(28.0, 2.0)
    };
    let badge = commands
        .spawn((
            badge,
            BackgroundColor(NIGHT),
            BorderColor::all(GOLD),
            Pickable::IGNORE,
            ChildOf(medal),
        ))
        .id();
    let level = commands.spawn((strong("", 15.0, GOLD), ChildOf(badge))).id();
    let bars = Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(6),
        ..default()
    };
    let bars = commands.spawn((bars, Pickable::IGNORE, ChildOf(place))).id();
    let [ghost, life] = bar(
        commands,
        bars,
        Vec2::new(270.0, 18.0),
        [Color::srgb(0.95, 0.80, 0.62), LIFE],
    );
    let [energy] = bar(commands, bars, Vec2::new(226.0, 12.0), [ENERGY]);
    let [experience] = bar(commands, bars, Vec2::new(226.0, 6.0), [GOLD]);
    commands.insert_resource(Vitals {
        emblem,
        level,
        life,
        ghost,
        energy,
        experience,
    });
}

pub fn show(
    time: Res<Time<Real>>,
    vitals: Res<Vitals>,
    game: Option<Res<Game>>,
    heroes: Query<(&Hero, &Life, &Energy)>,
    mut brush: Brush,
    mut ghost: Local<f32>,
    mut level: Local<Option<u32>>,
) {
    if let Some(game) = game
        && let game = &game.0
    {
        if level.replace(game.level) != Some(game.level) {
            brush.write(vitals.level, game.level.to_string());
        }
        let gained = next_level(game.level).map_or(1.0, |all| game.experience as f32 / all as f32);
        brush.fill(vitals.experience, gained);
    }
    if let Some((hero, life, energy)) = heroes.iter().next() {
        brush.image(vitals.emblem, Some(Symbol::Hero(hero.id).area()));
        let share = life.share();
        *ghost = if *ghost < share {
            share
        } else {
            approach(*ghost, share, time.delta_secs(), GHOST)
        };
        brush.fill(vitals.life, share);
        brush.fill(vitals.ghost, *ghost);
        brush.fill(vitals.energy, energy.now / energy.full);
    }
}

/// Dark, so that the forest stays visible through it.
const BLOOD: Color = Color::srgb(0.50, 0.015, 0.01);

fn edge_stops(strength: f32) -> Vec<ColorStop> {
    vec![
        ColorStop::new(BLOOD.with_alpha(0.0), percent(58)),
        ColorStop::new(BLOOD.with_alpha(strength), percent(100)),
    ]
}

/// The edge of the screen flashes red with every wound and glows while life is short.
pub fn redden(
    time: Res<Time<Real>>,
    heroes: Query<(Entity, &Life), With<Hero>>,
    mut wounds: MessageReader<Wound>,
    mut strength: Local<f32>,
    mut edges: Query<(&mut BackgroundGradient, &mut Visibility), With<Edge>>,
) {
    let Some((hero, life)) = heroes.iter().next() else {
        return;
    };
    let mut goal = 0.0;
    if life.now > 0.0 && life.share() < LOW {
        goal = 0.46 + 0.14 * (time.elapsed_secs() * 4.0).sin();
    }
    *strength = approach(*strength, goal, time.delta_secs(), FADES);
    // Who is only pushed is not hurt.
    for wound in wounds
        .read()
        .filter(|wound| wound.strike.to == hero && wound.lost > 0.0)
    {
        // A scratch is a hint, a heavy blow is a scare.
        *strength = strength.max((0.45 + 2.0 * wound.lost / life.full).min(0.92));
    }
    for (mut gradient, mut visibility) in &mut edges {
        let is_there = *strength > 0.01;
        visibility.set_if_neq(if is_there {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if is_there
            && let Some(Gradient::Radial(gradient)) = gradient.0.first_mut()
            && let Some(stop) = gradient.stops.last_mut()
        {
            stop.color = BLOOD.with_alpha(*strength);
        }
    }
}
