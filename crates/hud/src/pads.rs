//! What fingers press, in place of the keys. At the lower right, where a thumb is anyway: the big button for whatever Enter does, and around it
//! the dodge, both superpowers, the Linfa and the other weapon. At the upper right the pages. And the stick, under the thumb that leads the
//! hero.
//!
//! `ts_input` presses whatever carries a [`Pad`] and is seen, and tells in [`Fingers`] which of them are held and where the stick is.
//!
//! The next button: what it does in [`BUTTONS`], where it is in [`places`], and how it looks in [`show`]. All pictures come first, then the
//! rings, then the letters: so the engine draws all buttons at once.

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use bevy::prelude::*;
use ts_contracts::{Body, Conditions, Energy, Fingers, Game, Hero, Life, MainAction, Means, Pad, Recharge, Vines};
use ts_core::Control;

use crate::brush::Brush;
use crate::form::{Form, Only, Shapes};
use crate::hands::{Says, in_words, is_welcome, says};
use crate::look::{Dark, GOLD, IVORY, MIST, NIGHT, Symbol, approach, blend, dark, rim, strong, symbol};
use crate::ranks::Dots;

const COUNT: usize = 9;
/// The one for the weapons does what the hero does not hold.
const BUTTONS: [Control; COUNT] = [
    Control::Azione,
    Control::PotereUno,
    Control::PotereDue,
    Control::Schiva,
    Control::Cura,
    Control::ArmaDue,
    Control::Scheda,
    Control::Mappa,
    Control::Pausa,
];
/// Where they are in this row: the first one of both powers, and of the pages.
const ACTION: usize = 0;
const POWERS: usize = 1;
const DODGE: usize = 3;
const FLASK: usize = 4;
const WEAPON: usize = 5;
const PAGES: usize = 6;

/// Pixels of the design from side to side, on a tablet logical ones ([`Form::by_hand`]).
const SIZES: [f32; COUNT] = [84.0, 62.0, 62.0, 56.0, 48.0, 48.0, 44.0, 44.0, 44.0];
/// Logical pixels that a finger needs, and between two buttons. Both are one more than that, because the engine rounds to whole pixels.
const FINGER: f32 = 45.0;
const GAP: f32 = 9.0;
/// Share of a button that its picture fills.
const PICTURE: f32 = 0.60;
/// Width of the ring of a power that is recharging, and size of the letters of its seconds.
const RING: f32 = 5.0;
const SECONDS: f32 = 25.0;
/// The disc with the number of the flasks, and its letters.
const BADGE: f32 = 22.0;
const FLASKS: f32 = 14.0;
/// The line that says what the big button does: how high it is, how far from the first power, the size of its letters, and how many of them stand
/// in one row. More would reach under the hero.
const LINE: f32 = 30.0;
const BESIDE: f32 = 14.0;
const WORDS: f32 = 18.0;
const ROW: usize = 20;
/// It comes out from behind the buttons: so many pixels in so many seconds.
const SLIDES: f32 = 70.0;
const COMES: f32 = 0.22;
/// Logical pixels from the middle of the stick to its edge, as far as it can be pushed, and to the edge of the disc under the thumb.
const REACH: f32 = 52.0;
const THUMB: f32 = 23.0;

/// Seconds until a button is dark again after the finger has left it, and until it is quiet after something has happened to it.
const FADES: f32 = 0.18;
const QUIET: f32 = 0.35;
/// Its ground while a finger is on it.
const GLOW: Color = Color::srgba(0.96, 0.90, 0.74, 0.46);

#[derive(Clone, Copy)]
struct Button {
    pad: Entity,
    symbol: Entity,
}

/// What lies on a power that is recharging.
#[derive(Clone, Copy)]
struct Clock {
    ring: Entity,
    /// Holds the seconds in the middle.
    holder: Entity,
    seconds: Entity,
}

#[derive(Resource)]
pub struct Pads {
    buttons: [Button; COUNT],
    clocks: [Clock; 2],
    /// Of the rank of each power
    dots: [Dots; 2],
    /// How many flasks of Linfa are left: the disc, and the number
    badge: Entity,
    flasks: Entity,
    /// What the big button does: its place, the whole, its picture and its words
    place: Entity,
    line: Entity,
    sign: Entity,
    words: Entity,
    stick: Entity,
    thumb: Entity,
}

/// Where a round thing is: from its corner of the display to the middle, and from side to side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    at: Vec2,
    size: f32,
}

impl Place {
    /// The pages hang from the upper right corner, everything else stands on the lower right one.
    fn node(self, is_upper: bool, border: f32) -> Node {
        let edges = self.at - 0.5 * self.size;
        let (top, bottom) = if is_upper {
            (px(edges.y), Val::Auto)
        } else {
            (Val::Auto, px(edges.y))
        };
        Node {
            position_type: PositionType::Absolute,
            right: px(edges.x),
            top,
            bottom,
            width: px(self.size),
            height: px(self.size),
            border: UiRect::all(px(border)),
            border_radius: BorderRadius::MAX,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        }
    }
}

/// The place at these distances from two others, on the side that is away from the corner.
fn beyond(a: Vec2, from_a: f32, b: Vec2, from_b: f32) -> Vec2 {
    let (way, far) = (b - a).normalize_and_length();
    let along = (from_a * from_a - from_b * from_b + far * far) / (2.0 * far);
    let across = (from_a * from_a - along * along).max(0.0).sqrt();
    let side = way.perp();
    a + way * along + side * side.dot(a + b).signum() * across
}

/// As close around the thumb as fingers allow: the big button in the corner. The dodge touches it on the way that the thumb takes by itself,
/// and so do the powers on both sides. The Linfa and the weapon, which nobody needs in a hurry, stand behind them.
fn places(form: Form) -> [Place; COUNT] {
    let (edge, gap) = (form.edge(), GAP * form.dp);
    let size = SIZES.map(|size| form.by_hand(size).max(FINGER * form.dp));
    let apart = |one: usize, other: usize| 0.5 * (size[one] + size[other]) + gap;
    let action = Vec2::splat(edge + 0.5 * size[ACTION]);
    let low = edge + 0.5 * size[POWERS];
    let high = action.x + (apart(ACTION, POWERS).powi(2) - (action.x - low).powi(2)).sqrt();
    let powers = [Vec2::new(high, low), Vec2::new(low, high)];
    let dodge = action + apart(ACTION, DODGE) * FRAC_1_SQRT_2;
    let behind = |power: Vec2, index: usize| beyond(power, apart(POWERS, index), dodge, apart(DODGE, index));
    let page = |index: usize| {
        let from_corner = (COUNT - 1 - index) as f32 * (size[index] + gap);
        Vec2::splat(edge + 0.5 * size[index]) + Vec2::X * from_corner
    };
    let at = [
        action,
        powers[0],
        powers[1],
        dodge,
        behind(powers[1], FLASK),
        behind(powers[0], WEAPON),
        page(PAGES),
        page(PAGES + 1),
        page(PAGES + 2),
    ];
    std::array::from_fn(|index| {
        let lift = if index < PAGES { form.lift } else { 0.0 };
        Place {
            at: at[index] + Vec2::Y * lift,
            size: size[index],
        }
    })
}

/// How far from the upper and from the lower right corner the buttons reach.
pub fn taken(form: Form) -> [Vec2; 2] {
    if !form.is_touch() {
        return [Vec2::ZERO; 2];
    }
    let places = places(form);
    let (lower, upper) = places.split_at(PAGES);
    [upper, lower].map(|places| {
        let ends = places.iter().map(|place| place.at + 0.5 * place.size);
        ends.fold(Vec2::ZERO, Vec2::max)
    })
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let glass = (full, Only(Means::Touch), Visibility::Hidden, Pickable::IGNORE);
    let glass = commands.spawn((glass, ChildOf(root))).id();
    let round = |ground: Color, edge: Color| {
        (
            Node::default(),
            BackgroundColor(ground),
            BorderColor::all(edge),
            UiTransform::IDENTITY,
            Pickable::IGNORE,
        )
    };

    let stick = commands
        .spawn((
            round(IVORY.with_alpha(0.07), IVORY.with_alpha(0.38)),
            Visibility::Hidden,
            ChildOf(glass),
        ))
        .id();
    let thumb = commands
        .spawn((
            round(IVORY.with_alpha(0.22), IVORY.with_alpha(0.55)),
            Visibility::Hidden,
            ChildOf(glass),
        ))
        .id();
    let place = commands.spawn((Node::default(), Pickable::IGNORE, ChildOf(glass))).id();
    let line = Node {
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    };
    let line = (line, UiTransform::IDENTITY, Visibility::Hidden, Pickable::IGNORE);
    let line = commands.spawn((line, ChildOf(place))).id();
    // Bright leaves lie behind the words as often as the dark ground.
    let around = Node {
        position_type: PositionType::Absolute,
        left: px(-40),
        right: px(-24),
        top: px(-5),
        bottom: px(-5),
        ..default()
    };
    commands.spawn((around, dark(Dark::Middle, 0.62), Pickable::IGNORE, ChildOf(line)));
    let sign = commands
        .spawn((symbol(Symbol::Emblem, 24.0, IVORY), ChildOf(line)))
        .id();

    let buttons = BUTTONS.map(|control| {
        let looks = round(NIGHT.with_alpha(0.5), IVORY.with_alpha(0.45));
        let pad = commands.spawn((Pad(control), looks, ChildOf(glass))).id();
        let symbol = commands.spawn((symbol(Symbol::Emblem, 40.0, IVORY), ChildOf(pad))).id();
        Button { pad, symbol }
    });
    let dots = [0, 1].map(|slot| Dots::hang(commands, buttons[POWERS + slot].pad));
    let badge = commands.spawn((round(NIGHT, GOLD), ChildOf(glass))).id();
    let rings = [0, 1].map(|_| {
        let ring = Gradient::Conic(ConicGradient::new(UiPosition::CENTER, ring_stops(0.6)));
        let looks = (Node::default(), BorderGradient(vec![ring]), UiTransform::IDENTITY);
        commands
            .spawn((looks, Visibility::Hidden, Pickable::IGNORE, ChildOf(glass)))
            .id()
    });
    let clocks = rings.map(|ring| {
        let holder = (Node::default(), UiTransform::IDENTITY, Visibility::Hidden);
        let holder = commands.spawn((holder, Pickable::IGNORE, ChildOf(glass))).id();
        let seconds = commands
            .spawn((strong("", SECONDS, IVORY), rim(), ChildOf(holder)))
            .id();
        Clock { ring, holder, seconds }
    });
    let flasks = commands.spawn((strong("", FLASKS, IVORY), ChildOf(badge))).id();
    let words = commands.spawn((strong("", WORDS, IVORY), rim(), ChildOf(line))).id();
    commands.insert_resource(Pads {
        buttons,
        clocks,
        dots,
        badge,
        flasks,
        place,
        line,
        sign,
        words,
        stick,
        thumb,
    });
}

/// Golden clockwise from the top as far as the power has recovered, and faint for what is left.
fn ring_stops(left: f32) -> Vec<AngularColorStop> {
    let ready = (1.0 - left.clamp(0.0, 1.0)) * TAU;
    let faint = IVORY.with_alpha(0.16);
    vec![
        AngularColorStop::new(GOLD, 0.0),
        AngularColorStop::new(GOLD, ready),
        AngularColorStop::new(faint, ready),
        AngularColorStop::new(faint, TAU),
    ]
}

pub fn arrange(form: Res<Form>, pads: Res<Pads>, mut shapes: Shapes) {
    let form = *form;
    let places = places(form);
    for (index, (button, place)) in pads.buttons.iter().zip(places).enumerate() {
        shapes.node(button.pad, place.node(index >= PAGES, 2.0));
        shapes.symbol(button.symbol, (place.size * PICTURE).round());
    }
    for (clock, place) in pads.clocks.iter().zip(&places[POWERS..]) {
        shapes.node(clock.ring, place.node(false, form.by_hand(RING)));
        shapes.node(clock.holder, place.node(false, 0.0));
        shapes.letters(clock.seconds, form.by_hand(SECONDS));
    }
    for (dots, place) in pads.dots.iter().zip(&places[POWERS..]) {
        dots.arrange(place.size, &mut shapes);
    }
    let flask = places[FLASK];
    let badge = Place {
        at: flask.at + Vec2::new(-0.40, 0.40) * flask.size,
        size: form.by_hand(BADGE),
    };
    shapes.node(pads.badge, badge.node(false, 1.5));
    shapes.letters(pads.flasks, form.by_hand(FLASKS));
    // Beside the first power. Nearer to the big button there is only room where the thumb lies on it.
    let power = places[POWERS];
    shapes.node(
        pads.place,
        Node {
            position_type: PositionType::Absolute,
            right: px(power.at.x + 0.5 * power.size + BESIDE),
            bottom: px(power.at.y - 0.5 * LINE),
            height: px(LINE),
            align_items: AlignItems::Center,
            ..default()
        },
    );
    for (node, radius) in [(pads.stick, REACH), (pads.thumb, THUMB)] {
        let radius = radius * form.dp;
        shapes.node(
            node,
            Node {
                position_type: PositionType::Absolute,
                left: px(-radius),
                top: px(-radius),
                width: px(2.0 * radius),
                height: px(2.0 * radius),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
        );
    }
}

/// Long words in two rows of about the same length. If the engine broke them, it would keep room for a whole row and leave a hole.
fn in_rows(words: &str) -> String {
    let count = words.chars().count();
    let spaces = words.match_indices(' ').map(|(at, _)| at);
    let middle = spaces.min_by_key(|at| at.abs_diff(words.len() / 2));
    match middle {
        Some(at) if count > ROW => {
            let rows = words.char_indices();
            rows.map(|(place, letter)| if place == at { '\n' } else { letter })
                .collect()
        }
        _ => words.into(),
    }
}

/// How a button looks while no finger is on it.
#[derive(Clone, Copy)]
struct Look {
    symbol: Symbol,
    ink: Color,
    edge: Color,
    ground: Color,
}

impl Look {
    fn calm(symbol: Symbol) -> Self {
        Self {
            symbol,
            ink: IVORY,
            edge: IVORY.with_alpha(0.45),
            ground: NIGHT.with_alpha(0.50),
        }
    }

    /// It does something that is only possible here and now.
    fn golden(symbol: Symbol) -> Self {
        Self {
            symbol,
            ink: GOLD,
            edge: GOLD,
            ground: Color::srgba(0.17, 0.13, 0.055, 0.74),
        }
    }

    fn power(symbol: Symbol, can_pay: bool, is_ready: bool) -> Self {
        let (ink, edge) = match (can_pay, is_ready) {
            (true, true) => (GOLD, GOLD.with_alpha(0.85)),
            (true, false) => (GOLD.with_alpha(0.28), IVORY.with_alpha(0.2)),
            (false, true) => (MIST.with_alpha(0.35), IVORY.with_alpha(0.25)),
            (false, false) => (MIST.with_alpha(0.16), IVORY.with_alpha(0.2)),
        };
        Self {
            symbol,
            ink,
            edge,
            ground: NIGHT.with_alpha(0.55),
        }
    }
}

/// What the buttons showed last.
#[derive(Default)]
pub struct Shown {
    says: Option<Says>,
    /// How far what the big button does has come out, from 0 to 1
    comes: f32,
    seconds: [u32; 2],
    ranks: [usize; 2],
    flasks: u8,
    /// From 1 to 0 after a finger has left it, and after something has happened to it
    lit: [f32; COUNT],
    news: [f32; COUNT],
}

pub fn show(
    time: Res<Time<Real>>,
    (pads, fingers): (Res<Pads>, Res<Fingers>),
    (action, vines, game): (Res<MainAction>, Res<Vines>, Option<Res<Game>>),
    heroes: Query<(&Hero, &Life, &Conditions, &Energy, &Recharge, Option<&Body>)>,
    mut brush: Brush,
    mut controls: Query<&mut Pad>,
    mut rings: Query<&mut BorderGradient>,
    mut shown: Local<Shown>,
) {
    let Some((hero, life, conditions, energy, recharge, body)) = heroes.iter().next() else {
        return;
    };
    let shown = &mut *shown;
    if pads.is_changed() {
        *shown = default();
    }
    let main = match *action {
        MainAction::Attack => Look::calm(Symbol::Weapon(hero.weapon())),
        MainAction::Grab(vine) if vines.0.get(vine).is_some_and(|vine| vine.is_ladder) => Look::golden(Symbol::Ladder),
        MainAction::Grab(_) => Look::golden(Symbol::Vine),
        MainAction::LetGo => Look::golden(Symbol::LetGo),
        MainAction::TakeSeed(_) => Look::golden(Symbol::Seed),
        MainAction::Rekindle => Look::golden(Symbol::Heart),
        MainAction::Talk(_) => Look::golden(Symbol::Talk),
    };
    // For a blow the weapon on the button says it all. A word that never goes would be read as the name of the power beside it.
    let is_told = *action != MainAction::Attack;
    let delta = time.delta_secs();
    let now = says(*action, &vines, body);
    if shown.says.replace(now) != Some(now) && is_told {
        brush.write(pads.words, in_rows(&in_words(now)));
        shown.comes = 0.0;
        shown.news[ACTION] = 1.0;
    }
    brush.show(pads.line, is_told);
    if is_told {
        shown.comes = approach(shown.comes, 1.0, delta, COMES);
        brush.shift(pads.line, (SLIDES * (1.0 - shown.comes).powi(2)).round(), 0.0);
        brush.letters(pads.words, main.ink);
        brush.image(pads.sign, Some(main.symbol.area()));
        brush.tint(pads.sign, main.ink);
    }

    let level = game.as_ref().map_or(1, |game| game.0.level);
    let powers = [0, 1].map(|slot| {
        let id = hero.power(slot as u8);
        let (left, whole) = (recharge.left[slot], recharge.whole[slot]);
        let seconds = left.ceil().max(0.0) as u32;
        let is_ready = seconds == 0;
        let Clock {
            ring,
            holder,
            seconds: digits,
        } = pads.clocks[slot];
        if std::mem::replace(&mut shown.seconds[slot], seconds) != seconds {
            if is_ready {
                shown.news[POWERS + slot] = 1.0;
            } else {
                brush.write(digits, seconds.to_string());
            }
        }
        brush.show(ring, !is_ready);
        brush.show(holder, !is_ready);
        if !is_ready
            && let Ok(mut gradient) = rings.get_mut(ring)
            && let Some(Gradient::Conic(gradient)) = gradient.0.first_mut()
        {
            let ready = (1.0 - (left / whole.max(0.01)).clamp(0.0, 1.0)) * TAU;
            for stop in gradient.stops.iter_mut().skip(1).take(2) {
                stop.angle = Some(ready);
            }
        }
        let can_pay = energy.now >= ts_arsenal::power(id).energy as f32;
        let look = Look::power(Symbol::Power(id), can_pay, is_ready);
        let rank = pads.dots[slot].show(id, level, look.ink, &mut brush);
        // It has grown.
        if std::mem::replace(&mut shown.ranks[slot], rank) < rank {
            shown.news[POWERS + slot] = 1.0;
        }
        look
    });

    let flasks = game.map_or(0, |game| game.0.sap);
    if std::mem::replace(&mut shown.flasks, flasks) != flasks {
        shown.news[FLASK] = 1.0;
        brush.write(pads.flasks, flasks.to_string());
    }
    brush.show(pads.buttons[FLASK].pad, flasks > 0);
    brush.show(pads.badge, flasks > 0);
    let flask = if is_welcome(life, conditions) {
        Look::golden(Symbol::Flask)
    } else {
        Look::calm(Symbol::Flask)
    };

    let other = 1 - usize::from(hero.held & 1);
    let weapon = Look::calm(Symbol::Weapon(hero.id.weapons()[other]));
    if let Ok(mut pad) = controls.get_mut(pads.buttons[WEAPON].pad) {
        pad.set_if_neq(Pad(WEAPONS[other]));
    }

    let looks = [
        main,
        powers[0],
        powers[1],
        Look::calm(Symbol::Dodge),
        flask,
        weapon,
        Look::calm(Symbol::Sheet),
        Look::calm(Symbol::Map),
        Look::calm(Symbol::Pause),
    ];
    let holds = |control: Control| fingers.pads.contains(&control);
    for (index, (button, look)) in pads.buttons.iter().zip(looks).enumerate() {
        // The finger is still there when the other weapon has already come into the hand.
        let is_held = match index {
            WEAPON => WEAPONS.into_iter().any(holds),
            _ => holds(BUTTONS[index]),
        };
        let (lit, news) = (&mut shown.lit[index], &mut shown.news[index]);
        *lit = if is_held {
            1.0
        } else {
            approach(*lit, 0.0, delta, FADES)
        };
        *news = approach(*news, 0.0, delta, QUIET);
        let scale = 1.0 + 0.08 * *lit + 0.12 * *news;
        brush.image(button.symbol, Some(look.symbol.area()));
        brush.tint(button.symbol, look.ink);
        brush.edge(button.pad, blend(look.edge, IVORY, *lit));
        brush.ground(button.pad, blend(look.ground, GLOW, *lit));
        brush.grow(button.pad, scale);
        if let Some(clock) = index.checked_sub(POWERS).and_then(|slot| pads.clocks.get(slot)) {
            brush.grow(clock.ring, scale);
            brush.grow(clock.holder, scale);
        }
    }
}

const WEAPONS: [Control; 2] = [Control::ArmaUno, Control::ArmaDue];

/// There only while a thumb is on it.
pub fn show_stick(form: Res<Form>, fingers: Res<Fingers>, pads: Res<Pads>, mut brush: Brush) {
    brush.show(pads.stick, fingers.stick.is_some());
    brush.show(pads.thumb, fingers.stick.is_some());
    let Some([middle, thumb]) = fingers.stick else {
        return;
    };
    let way = (thumb - middle).clamp_length_max(REACH);
    for (node, place) in [(pads.stick, middle), (pads.thumb, middle + way)] {
        let place = place * form.dp;
        brush.shift(node, place.x, place.y);
    }
}

#[cfg(test)]
impl Pads {
    /// What the big button does: the whole, and its words.
    pub fn line(&self) -> Entity {
        self.line
    }

    pub fn words(&self) -> Entity {
        self.words
    }

    /// The number of the flasks and the seconds of both powers, which belong on their buttons.
    pub fn numbers(&self) -> [Entity; 3] {
        [self.flasks, self.clocks[0].seconds, self.clocks[1].seconds]
    }

    pub fn stick(&self) -> [Entity; 2] {
        [self.stick, self.thumb]
    }

    pub fn ring(&self, slot: usize) -> Entity {
        self.clocks[slot].ring
    }

    pub fn dots(&self, power: usize) -> [Entity; 3] {
        self.dots[power].all()
    }

    /// The picture on the button of this control.
    pub fn picture(&self, control: Control) -> Entity {
        let index = BUTTONS.iter().position(|its| *its == control);
        self.buttons[index.expect("it has a button")].symbol
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_take_two_rows_and_short_ones_stay_whole() {
        for (words, rows) in [
            ("Riaccendi il Cuore della Foresta", "Riaccendi il Cuore\ndella Foresta"),
            ("Raccogli il Seme Antico", "Raccogli il\nSeme Antico"),
            ("Parla con Mirta", "Parla con Mirta"),
            ("Sali", "Sali"),
            ("", ""),
        ] {
            assert_eq!(in_rows(words), rows);
        }
    }
}
