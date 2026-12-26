//! What the hero can do now: both weapons and both powers at the lower right, his Linfa beside his life, and what Enter does at the lower
//! middle, all of it with its keys. For fingers there is `pads` instead.

use std::borrow::Cow;
use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_contracts::{Body, Conditions, Energy, Game, Hero, Life, MainAction, Means, Recharge, Vines};
use ts_core::{Control, PersonId};
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::caps::cap;
use crate::eye::{Eye, size};
use crate::form::{Only, Shapes};
use crate::look::{Dark, GOLD, IVORY, MIST, NIGHT, Symbol, approach, dark, rim, strong, symbol};
use crate::ranks::Dots;

/// One weapon, one power, or the Linfa.
#[derive(Clone, Copy)]
struct Slot {
    /// The whole, with its key
    column: Entity,
    frame: Entity,
    symbol: Entity,
}

#[derive(Clone, Copy)]
struct PowerSlot {
    slot: Slot,
    /// Of its rank
    dots: Dots,
    /// Dark part of the circle that is still recharging
    clock: Entity,
    seconds: Entity,
}

#[derive(Resource)]
pub struct Hands {
    powers: [PowerSlot; 2],
    weapons: [Slot; 2],
    /// Linfa, and how many flasks of it are left
    flask: Slot,
    flasks: Entity,
    /// What Enter does: the place in the middle, the prompt with the key, and its words
    middle: Entity,
    prompt: Entity,
    action: Entity,
}

/// What the keys of the weapons and of the superpowers do, in the order of the hero's own.
const WEAPONS: [Control; 2] = [Control::ArmaUno, Control::ArmaDue];
const POWERS: [Control; 2] = [Control::PotereUno, Control::PotereDue];
/// Size of the frame of a power.
const POWER: f32 = 72.0;

fn slot(commands: &mut Commands, row: Entity, size: f32, control: Control) -> Slot {
    let column = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(7),
        ..default()
    };
    let column = commands.spawn((column, Pickable::IGNORE, ChildOf(row))).id();
    let frame = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::all(px(size * 0.24)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let looks = (
        BackgroundColor(NIGHT.with_alpha(0.82)),
        BorderColor::all(IVORY.with_alpha(0.3)),
        UiTransform::IDENTITY,
        Pickable::IGNORE,
    );
    let frame = commands.spawn((frame, looks, ChildOf(column))).id();
    let symbol = commands
        .spawn((symbol(Symbol::Emblem, size * 0.64, IVORY), ChildOf(frame)))
        .id();
    commands.spawn((cap(control, 12.0), ChildOf(column)));
    Slot { column, frame, symbol }
}

/// Right of the life, as low as the weapons.
fn hang_flask(commands: &mut Commands, root: Entity) -> (Slot, Entity) {
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(386),
        bottom: px(20),
        ..default()
    };
    let place = commands
        .spawn((place, Only(Means::Keys), Pickable::IGNORE, ChildOf(root)))
        .id();
    let slot = slot(commands, place, 42.0, Control::Cura);
    let badge = Node {
        position_type: PositionType::Absolute,
        right: px(-9),
        top: px(-9),
        min_width: px(22),
        height: px(22),
        border: UiRect::all(px(1.5)),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let looks = (BackgroundColor(NIGHT), BorderColor::all(GOLD), Pickable::IGNORE);
    let badge = commands.spawn((badge, looks, ChildOf(slot.frame))).id();
    let flasks = commands.spawn((strong("", 14.0, IVORY), ChildOf(badge))).id();
    (slot, flasks)
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let row = Node {
        position_type: PositionType::Absolute,
        right: px(28),
        bottom: px(20),
        align_items: AlignItems::FlexEnd,
        column_gap: px(12),
        ..default()
    };
    let row = commands
        .spawn((row, Only(Means::Keys), Pickable::IGNORE, ChildOf(root)))
        .id();
    let weapons = WEAPONS.map(|control| slot(commands, row, 54.0, control));
    let gap = Node {
        width: px(12),
        ..default()
    };
    commands.spawn((gap, Pickable::IGNORE, ChildOf(row)));
    let powers = POWERS.map(|control| {
        let slot = slot(commands, row, POWER, control);
        // Below the clock, as the symbol
        let dots = Dots::hang(commands, slot.frame);
        let cover = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            border_radius: BorderRadius::all(px(15)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let clock = ConicGradient::new(UiPosition::CENTER, clock_stops(0.6));
        let clock = commands
            .spawn((
                cover,
                BackgroundGradient::from(clock),
                Pickable::IGNORE,
                ChildOf(slot.frame),
            ))
            .id();
        let seconds = commands.spawn((strong("", 25.0, IVORY), rim(), ChildOf(clock))).id();
        PowerSlot {
            slot,
            dots,
            clock,
            seconds,
        }
    });
    let (flask, flasks) = hang_flask(commands, root);

    let middle = Node {
        position_type: PositionType::Absolute,
        left: percent(50),
        bottom: px(28),
        width: px(520),
        margin: UiRect::left(px(-260)),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let middle = (middle, UiTransform::IDENTITY, Only(Means::Keys), Pickable::IGNORE);
    let middle = commands.spawn((middle, ChildOf(root))).id();
    let prompt = Node {
        align_items: AlignItems::Center,
        column_gap: px(12),
        ..default()
    };
    let prompt = commands.spawn((prompt, Pickable::IGNORE, ChildOf(middle))).id();
    // Bright leaves lie behind the words as often as the dark ground. It does not count for the width of the prompt.
    let around = Node {
        position_type: PositionType::Absolute,
        left: px(-60),
        right: px(-60),
        top: px(-7),
        bottom: px(-7),
        ..default()
    };
    commands.spawn((around, dark(Dark::Middle, 0.62), Pickable::IGNORE, ChildOf(prompt)));
    commands.spawn((cap(Control::Azione, 16.0), ChildOf(prompt)));
    let action = commands
        .spawn((strong(text(key!("invio-attacca")), 21.0, IVORY), rim(), ChildOf(prompt)))
        .id();
    commands.insert_resource(Hands {
        powers,
        weapons,
        flask,
        flasks,
        middle,
        prompt,
        action,
    });
}

pub fn arrange(hands: Res<Hands>, mut shapes: Shapes) {
    for power in hands.powers {
        power.dots.arrange(POWER, &mut shapes);
    }
}

/// Covers the share of the circle that is still recharging. It opens clockwise from the top.
fn clock_stops(left: f32) -> Vec<AngularColorStop> {
    let open = (1.0 - left.clamp(0.0, 1.0)) * TAU;
    let [clear, dark] = [0.0, 0.80].map(|alpha| NIGHT.with_alpha(alpha));
    vec![
        AngularColorStop::new(clear, 0.0),
        AngularColorStop::new(clear, open),
        AngularColorStop::new(dark, open),
        AngularColorStop::new(dark, TAU),
    ]
}

/// What one power showed last.
#[derive(Default, Clone, Copy)]
pub struct Shown {
    seconds: u32,
    rank: usize,
    /// From 1 to 0 after it has become ready
    flash: f32,
}

pub fn show_powers(
    time: Res<Time<Real>>,
    hands: Res<Hands>,
    game: Option<Res<Game>>,
    heroes: Query<(&Hero, &Energy, &Recharge)>,
    mut brush: Brush,
    mut gradients: Query<&mut BackgroundGradient>,
    mut shown: Local<[Shown; 2]>,
) {
    if hands.is_changed() {
        *shown = default();
    }
    let Some((hero, energy, recharge)) = heroes.iter().next() else {
        return;
    };
    let level = game.map_or(1, |game| game.0.level);
    for (index, power) in hands.powers.iter().enumerate() {
        let id = hero.power(index as u8);
        let shown = &mut shown[index];
        let (left, whole) = (recharge.left[index], recharge.whole[index]);
        let seconds = left.ceil().max(0.0) as u32;
        let is_ready = seconds == 0;
        if shown.seconds != seconds {
            if is_ready {
                shown.flash = 1.0;
            } else {
                brush.write(power.seconds, seconds.to_string());
            }
            shown.seconds = seconds;
        }
        shown.flash = approach(shown.flash, 0.0, time.delta_secs(), 0.35);
        brush.show(power.clock, !is_ready);
        if !is_ready
            && let Ok(mut gradient) = gradients.get_mut(power.clock)
            && let Some(Gradient::Conic(gradient)) = gradient.0.first_mut()
        {
            let open = (1.0 - (left / whole.max(0.01)).clamp(0.0, 1.0)) * TAU;
            for stop in gradient.stops.iter_mut().skip(1).take(2) {
                stop.angle = Some(open);
            }
        }
        let can_pay = energy.now >= ts_arsenal::power(id).energy as f32;
        let slot = power.slot;
        brush.image(slot.symbol, Some(Symbol::Power(id).area()));
        let ink = if can_pay { GOLD } else { MIST.with_alpha(0.35) };
        brush.tint(slot.symbol, ink);
        let rank = power.dots.show(id, level, ink, &mut brush);
        // It has grown.
        if std::mem::replace(&mut shown.rank, rank) < rank {
            shown.flash = 1.0;
        }
        brush.edge(
            slot.frame,
            match (is_ready, can_pay) {
                (true, true) => GOLD,
                _ => IVORY.with_alpha(0.28),
            },
        );
        brush.grow(slot.frame, 1.0 + 0.14 * shown.flash);
    }
}

pub fn show_weapons(hands: Res<Hands>, heroes: Query<Ref<Hero>>, mut brush: Brush) {
    let Some(hero) = heroes.iter().next() else {
        return;
    };
    if !(hero.is_changed() || hands.is_changed()) {
        return;
    }
    for (index, (slot, weapon)) in hands.weapons.iter().zip(hero.id.weapons()).enumerate() {
        let is_held = usize::from(hero.held) == index;
        brush.image(slot.symbol, Some(Symbol::Weapon(weapon).area()));
        brush.tint(slot.symbol, if is_held { GOLD } else { IVORY.with_alpha(0.5) });
        brush.edge(slot.frame, if is_held { GOLD } else { IVORY.with_alpha(0.22) });
        let ground = if is_held {
            Color::srgba(0.17, 0.13, 0.055, 0.92)
        } else {
            NIGHT.with_alpha(0.70)
        };
        brush.ground(slot.frame, ground);
    }
}

/// What the flask showed last.
#[derive(Default)]
pub struct Sap {
    flasks: u8,
    /// From 1 to 0 after their number has changed
    flash: f32,
}

/// Whether nothing of a whole flask would be wasted.
pub fn is_welcome(life: &Life, conditions: &Conditions) -> bool {
    life.now > 0.0 && life.share() <= 1.0 - ts_rules::flask().share && conditions.healing <= 0.0
}

/// It is gone when nothing is left. Its frame shines as soon as it is welcome.
pub fn show_flask(
    time: Res<Time<Real>>,
    hands: Res<Hands>,
    game: Option<Res<Game>>,
    heroes: Query<(&Life, &Conditions), With<Hero>>,
    mut brush: Brush,
    mut shown: Local<Sap>,
) {
    if hands.is_changed() {
        *shown = default();
    }
    let slot = hands.flask;
    let flasks = game.map_or(0, |game| game.0.sap);
    if shown.flasks != flasks {
        (shown.flasks, shown.flash) = (flasks, 1.0);
        brush.write(hands.flasks, flasks.to_string());
    }
    brush.show(slot.column, flasks > 0);
    let is_welcome = heroes.iter().any(|(life, conditions)| is_welcome(life, conditions));
    brush.image(slot.symbol, Some(Symbol::Flask.area()));
    brush.tint(slot.symbol, if is_welcome { GOLD } else { IVORY.with_alpha(0.8) });
    brush.edge(slot.frame, if is_welcome { GOLD } else { IVORY.with_alpha(0.28) });
    shown.flash = approach(shown.flash, 0.0, time.delta_secs(), 0.35);
    brush.grow(slot.frame, 1.0 + 0.14 * shown.flash);
}

/// What Enter or the big button does, in words, and with whom.
pub type Says = (Key, Option<PersonId>);

pub fn says(action: MainAction, vines: &Vines, hero: Option<&Body>) -> Says {
    let label = match action {
        MainAction::Attack => key!("invio-attacca"),
        MainAction::Grab(vine) => {
            // A ladder leads to its other end.
            let ladder = vines.0.get(vine).filter(|vine| vine.is_ladder);
            match ladder.zip(hero) {
                Some((ladder, hero)) if hero.mover.feet.y < ladder.anchor.midpoint(ladder.tip).y => key!("invio-sali"),
                Some(_) => key!("invio-scendi"),
                None => key!("invio-afferra"),
            }
        }
        MainAction::LetGo => key!("invio-lascia"),
        MainAction::TakeSeed(_) => key!("invio-seme"),
        MainAction::Rekindle => key!("invio-cuore"),
        MainAction::Talk(who) => return (key!("invio-parla"), Some(who)),
    };
    (label, None)
}

pub fn in_words((label, person): Says) -> Cow<'static, str> {
    match person {
        Some(who) => fill(label, &[("nome", text(names::person(who)).into())]).into(),
        None => text(label),
    }
}

pub fn show_action(
    hands: Res<Hands>,
    action: Res<MainAction>,
    vines: Res<Vines>,
    heroes: Query<&Body, With<Hero>>,
    mut brush: Brush,
    mut shown: Local<Option<Says>>,
) {
    let now = says(*action, &vines, heroes.iter().next());
    if shown.replace(now) == Some(now) && !hands.is_changed() {
        return;
    }
    let color = if *action == MainAction::Attack { IVORY } else { GOLD };
    brush.write(hands.action, in_words(now));
    brush.letters(hands.action, color);
}

/// The prompt needs this much room above the lower edge of the display, and the weapons and powers this much at the right.
const PROMPT: f32 = 68.0;
const RIGHT: f32 = 356.0;
/// Half the width of a hero, compared to the height.
const SLIM: f32 = 0.30;
/// Seconds for which its place has to be free before the prompt comes back, and seconds for the way.
const RESTS: f32 = 0.6;
const STEP: f32 = 0.2;

/// Where the prompt is while the hero covers its place.
#[derive(Default)]
pub struct Aside {
    /// Seconds until it comes back
    rests: f32,
    /// From 0, in the middle, to 1, beside the hero
    share: f32,
    /// Pixels from the middle to the place beside the hero
    way: f32,
}

/// Nothing may cover the hero: if a long fall carries the hero down to the lower edge, the prompt steps aside.
pub fn clear_the_hero(
    time: Res<Time>,
    hands: Res<Hands>,
    eye: Eye,
    heroes: Query<(&Transform, &Body), With<Hero>>,
    nodes: Query<&ComputedNode>,
    mut brush: Brush,
    mut aside: Local<Aside>,
) {
    let seen = heroes.iter().next().and_then(|(soles, body)| {
        let soles = soles.translation;
        let crown = soles + Vec3::Y * body.mover.shape.height;
        Some((eye.see(soles)?, eye.see(crown)?, eye.screen()?))
    });
    let width = nodes.get(hands.prompt).map_or(0.0, |node| size(node).x);
    if let Some(way) = seen.and_then(|(soles, crown, screen)| way_aside(soles, crown, screen, width)) {
        aside.rests = RESTS;
        aside.way = way;
    }
    let delta = time.delta_secs();
    aside.rests = (aside.rests - delta).max(0.0);
    let goal = if aside.rests > 0.0 { 1.0 } else { 0.0 };
    aside.share = approach(aside.share, goal, delta, STEP);
    let eased = aside.share * aside.share * (3.0 - 2.0 * aside.share);
    brush.shift(hands.middle, (aside.way * eased).round(), 0.0);
}

/// How far a prompt of this width has to go from the middle to stand beside the hero, who is seen between these two places. Nothing if
/// the hero does not cover it.
fn way_aside(soles: Vec2, crown: Vec2, screen: Vec2, width: f32) -> Option<f32> {
    let half = SLIM * (soles.y - crown.y).abs();
    let from_middle = soles.x - 0.5 * screen.x;
    let is_low = soles.y > screen.y - PROMPT && crown.y < screen.y;
    let is_near = from_middle.abs() < 0.5 * width + half;
    let room = 0.5 * screen.x - RIGHT - 0.5 * width;
    (is_low && is_near).then(|| (from_middle + half + 0.5 * width).min(room))
}

#[cfg(test)]
impl Hands {
    /// The flask with its key, and the number of those that are left.
    pub fn flask(&self) -> (Entity, Entity) {
        (self.flask.column, self.flasks)
    }

    /// Those of the rank of this power
    pub fn dots(&self, power: usize) -> [Entity; 3] {
        self.powers[power].dots.all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_never_lies_across_the_hero() {
        let screen = Vec2::new(1280.0, 720.0);
        let way = |x: f32, soles: f32| way_aside(Vec2::new(x, soles), Vec2::new(x, soles - 240.0), screen, 150.0);
        // On the ground the hero stands above it, and beside the hero it stays where it is.
        assert_eq!(way(640.0, 625.0), None);
        assert_eq!(way(900.0, 700.0), None);
        // Out of sight there is nothing to cover.
        assert_eq!(way(640.0, 980.0), None);
        for x in [580.0, 640.0, 690.0] {
            let way = way(x, 770.0).expect("the hero is in the way");
            let (left, right) = (640.0 + way - 75.0, 640.0 + way + 75.0);
            assert!(left > x + 45.0, "{x}: the prompt begins at {left}");
            assert!(
                right < 940.0,
                "{x}: the prompt ends at {right}, the weapons begin at 940"
            );
        }
    }
}
