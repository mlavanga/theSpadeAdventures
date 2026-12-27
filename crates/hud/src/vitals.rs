//! Life, energy and level at the lower left, with fingers at the upper left, and the red edge of the screen.

use bevy::prelude::*;
use ts_contracts::{Energy, Game, Hero, Life, Options, Wound};
use ts_rules::next_level;

use crate::brush::Brush;
use crate::form::{Form, Shapes};
use crate::look::{ENERGY, GOLD, IVORY, LIFE, NIGHT, Symbol, approach, strong, symbol};

/// Below this share of life the edge glows until the hero has recovered.
const LOW: f32 = 0.3;
/// Seconds until the light bar behind the life has followed it, and until the edge is clear after a blow.
pub const GHOST: f32 = 1.4;
pub const BEHIND: Color = Color::srgb(0.95, 0.80, 0.62);
const FADES: f32 = 0.6;

#[derive(Resource)]
pub struct Vitals {
    place: Entity,
    medal: Entity,
    badge: Entity,
    bars: Entity,
    /// Of life, energy and experience
    tracks: [Entity; 3],
    emblem: Entity,
    level: Entity,
    life: Entity,
    ghost: Entity,
    energy: Entity,
    experience: Entity,
}

#[derive(Component)]
pub struct Edge;

/// One of the three bars, or that of a lord
#[derive(Component)]
pub struct Track;

/// A track with a filling, each `Brush::fill`ed on its own. Returns the track and the fillings.
pub fn bar<const N: usize>(commands: &mut Commands, parent: Entity, fillings: [Color; N]) -> (Entity, [Entity; N]) {
    let track = commands
        .spawn((
            Track,
            Node::default(),
            BackgroundColor(NIGHT.with_alpha(0.82)),
            BorderColor::all(IVORY.with_alpha(0.30)),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id();
    let fillings = fillings.map(|color| {
        let filling = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        };
        let looks = (BackgroundColor(color), UiTransform::IDENTITY, Pickable::IGNORE);
        commands.spawn((filling, looks, ChildOf(track))).id()
    });
    (track, fillings)
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    commands.spawn((
        Edge,
        full,
        BackgroundGradient::from(edge(0.4)),
        Pickable::IGNORE,
        ChildOf(root),
    ));

    let place = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(root))).id();
    let golden = |ground: Color| {
        (
            Node::default(),
            BackgroundColor(ground),
            BorderColor::all(GOLD),
            Pickable::IGNORE,
        )
    };
    let medal = commands.spawn((golden(NIGHT.with_alpha(0.86)), ChildOf(place))).id();
    let emblem = commands
        .spawn((symbol(Symbol::Emblem, 42.0, IVORY), ChildOf(medal)))
        .id();
    let badge = commands.spawn((golden(NIGHT), ChildOf(medal))).id();
    let level = commands.spawn((strong("", 15.0, GOLD), ChildOf(badge))).id();
    let bars = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(place))).id();
    let (first, [ghost, life]) = bar(commands, bars, [BEHIND, LIFE]);
    let (second, [energy]) = bar(commands, bars, [ENERGY]);
    let (third, [experience]) = bar(commands, bars, [GOLD]);
    commands.insert_resource(Vitals {
        place,
        medal,
        badge,
        bars,
        tracks: [first, second, third],
        emblem,
        level,
        life,
        ghost,
        energy,
        experience,
    });
}

/// With fingers: how far the medal is from both edges, how large it is, and where the bars beside it end. The seeds stand above them.
pub const CORNER: f32 = 16.0;
pub const MEDAL: f32 = 60.0;
pub const BARS: f32 = CORNER + MEDAL + 14.0;
pub const END: Vec2 = Vec2::new(BARS + 186.0, CORNER + MEDAL);

/// Thumbs cover the lower corners, so with fingers it is all at the upper left, and smaller.
pub fn arrange(form: Res<Form>, vitals: Res<Vitals>, mut shapes: Shapes) {
    let place = Node {
        position_type: PositionType::Absolute,
        column_gap: px(14),
        ..default()
    };
    shapes.node(
        vitals.place,
        form.pick(
            Node {
                left: px(28),
                bottom: px(26),
                align_items: AlignItems::Center,
                ..place.clone()
            },
            Node {
                left: px(CORNER),
                top: px(CORNER),
                align_items: AlignItems::FlexEnd,
                ..place
            },
        ),
    );
    let disc = |size: f32| Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    shapes.node(vitals.medal, disc(form.pick(66.0, MEDAL)));
    shapes.symbol(vitals.emblem, form.pick(42.0, 38.0));
    shapes.node(
        vitals.badge,
        Node {
            position_type: PositionType::Absolute,
            right: px(-8),
            bottom: px(form.pick(-6.0, -5.0)),
            ..disc(form.pick(28.0, 26.0))
        },
    );
    shapes.letters(vitals.level, form.pick(15.0, 14.0));
    shapes.node(
        vitals.bars,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(form.pick(6.0, 3.0)),
            ..default()
        },
    );
    let sizes = form.pick(
        [(270.0, 18.0), (226.0, 12.0), (226.0, 6.0)],
        [(END.x - BARS, 15.0), (154.0, 10.0), (154.0, 6.0)],
    );
    for (track, (width, height)) in vitals.tracks.into_iter().zip(sizes) {
        shapes.node(
            track,
            Node {
                width: px(width),
                height: px(height),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
        );
    }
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
    if vitals.is_changed() {
        *level = None;
    }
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

/// The rim of the display at the left, at the right and in the corners. The way of the hero, from the upper to the lower edge, stays clear:
/// whoever is hurt has to see better than ever.
fn edge(strength: f32) -> RadialGradient {
    // Ends a little inside of the corners and far above and below the display.
    let shape = RadialGradientShape::Ellipse(percent(55), percent(88.7));
    let stops = [(0.0, 66), (strength, 100)];
    let stops = stops.map(|(alpha, place)| ColorStop::new(BLOOD.with_alpha(alpha), percent(place)));
    RadialGradient::new(UiPosition::CENTER, shape, stops.into())
}

/// How strongly the rim flashes when a blow takes this share of the full life: a scratch is a hint, a heavy blow is a scare. It is gone
/// within half a second.
fn flash(share: f32) -> f32 {
    (0.30 + 1.2 * share).min(0.70)
}

/// The rim flashes red with every wound and glows while life is short. It beats like a heart then, but not in the calm view.
pub fn redden(
    time: Res<Time<Real>>,
    options: Res<Options>,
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
        let beat = if options.0.is_calm { 0.0 } else { 0.08 };
        goal = 0.28 + beat * (time.elapsed_secs() * 4.0).sin();
    }
    *strength = approach(*strength, goal, time.delta_secs(), FADES);
    // Who is only pushed is not hurt.
    for wound in wounds
        .read()
        .filter(|wound| wound.strike.to == hero && wound.lost > 0.0)
    {
        *strength = strength.max(flash(wound.lost / life.full));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// How red the display is at this place, as a share of the strength. The middle is 0, the edges are 1 and -1.
    fn red(at: Vec2) -> f32 {
        let RadialGradient { shape, stops, .. } = edge(1.0);
        let RadialGradientShape::Ellipse(Val::Percent(wide), Val::Percent(high)) = shape else {
            panic!("the rim is an ellipse");
        };
        let [Val::Percent(from), Val::Percent(to)] = [stops[0].point, stops[1].point] else {
            panic!("its stops are shares");
        };
        let way = 100.0 * (at * 50.0 / Vec2::new(wide, high)).length();
        ((way - from) / (to - from)).clamp(0.0, 1.0)
    }

    #[test]
    fn whoever_is_hurt_still_sees_his_hero_and_the_way() {
        for x in -30..=30 {
            for y in -100..=100 {
                let at = Vec2::new(x as f32, y as f32) / 100.0;
                assert!(red(at) <= 1.0 / 3.0, "{at}: {}", red(at));
            }
        }
        assert_eq!(red(Vec2::ONE), 1.0, "the corners are red");
        assert!(red(Vec2::X) > 0.5, "{}", red(Vec2::X));
        assert!(flash(1.0) * FADES < 0.5, "it is gone within half a second");
    }
}
