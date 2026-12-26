//! What the player has not done yet, said at the moment when it is needed: how to run, to climb and to swing, how to fight, where to go. One
//! line at a time stands above the life at the lower left, away from the hero and from what Enter does. It goes as soon as the player has done
//! it and never comes back, not even on another day: [`Options`] keep the names of the hints that he does not need any more. Whatever has been
//! read counts as done, except for what nobody can do without ([`Hint::comes_back`]).
//!
//! During the first lesson of the village (`ts_quests::LESSON`) the hint for its present task is there for everybody, as long as it takes
//! ([`Scene::is_asked`]).
//!
//! The next hint: a value in [`Hint`] and in [`ALL`], how it looks and how long it stays ([`Hint::about`]), when it is needed
//! ([`Scene::needs`]), and how one sees that the player knows it ([`Scene::shows`]). Its text is in `assets/i18n/it/hud.ftl`. Whoever plays
//! with his fingers is told in other words ([`Hint::by_finger`]), and what he has learnt that way counts for the keys as well.

use bevy::prelude::*;
use ts_arsenal::Spell;
use ts_contracts::{
    Act, Body, Conditions, Deed, Enemy, Energy, FrameInput, Game, GoalAt, Hero, Journey, Life, MainAction, MainCamera,
    Options, Panel, Realm, Recharge, SaveTrouble, Target, Vine, Vines, Way,
};
use ts_core::{Control, Errand, Progress};
use ts_i18n::{Key, fill, key, names, text};
use ts_quests::{LESSON, What};

use crate::brush::Brush;
use crate::caps::{Cap, letters};
use crate::compass;
use crate::form::{Form, Shapes};
use crate::goal::Goal;
use crate::look::{GOLD, IVORY, KEY, KEY_EDGE, NIGHT, Symbol, approach, blank_cap, cap_node, keys, symbol, words};
use crate::lord::Rival;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hint {
    /// Linfa
    Drink,
    /// An enemy who has missed stands open for a moment, and every blow counts double.
    Opening,
    Strike,
    Dodge,
    /// The first or the second superpower
    Power(u8),
    LetGo,
    /// The next vine in flight, with the same key
    Catch,
    Talk,
    Run,
    Climb,
    Grab,
    Goal,
    Look,
    Altar,
    /// The page of the hero with his quests
    Sheet,
    Map,
}

const COUNT: usize = 17;
/// If several are needed, the first one is shown, and an urgent one before the others ([`Scene::is_urgent`]).
const ALL: [Hint; COUNT] = [
    Hint::Drink,
    Hint::Opening,
    Hint::Strike,
    Hint::Dodge,
    Hint::Power(0),
    Hint::Power(1),
    Hint::LetGo,
    Hint::Catch,
    Hint::Talk,
    Hint::Run,
    Hint::Climb,
    Hint::Grab,
    Hint::Goal,
    Hint::Look,
    Hint::Altar,
    Hint::Sheet,
    Hint::Map,
];

/// What stands before the words.
#[derive(Clone, Copy)]
enum Sign {
    /// The key for this
    Key(Control),
    /// What the pointer does, by its name
    Pointer(Key),
    Picture(Symbol, Color),
    /// The button that a finger presses, with this picture on it
    Button(Symbol, Color),
}

struct About {
    sign: Sign,
    /// Its name also stands for the hint in the options, so every hint has a text of its own.
    text: Key,
    /// Seconds for which it stays when its moment has passed, so that it can be read to the end.
    lingers: f32,
    /// Seconds for which it is there in all. Whoever has not done it by then has read it.
    lasts: f32,
}

/// The light of the altars.
const GREEN: Color = Color::srgb(0.42, 0.90, 0.72);

impl Hint {
    fn about(self) -> About {
        let about = |sign, text, lingers, lasts| About {
            sign,
            text,
            lingers,
            lasts,
        };
        let marker = Sign::Picture(Symbol::Marker, GOLD);
        let altar = Sign::Picture(Symbol::Altar, GREEN);
        let main = Sign::Key(Control::Azione);
        let click = Sign::Pointer(keys::CLICK);
        match self {
            Self::Drink => about(Sign::Key(Control::Cura), key!("impara-linfa"), 2.0, 14.0),
            // The moment itself is too short for reading.
            Self::Opening => about(main, key!("impara-apertura"), 4.0, 9.0),
            Self::Strike => about(main, key!("impara-attacca"), 1.5, 20.0),
            Self::Dodge => about(Sign::Key(Control::Schiva), key!("impara-schiva"), 3.5, 20.0),
            Self::Power(0) => about(Sign::Key(Control::PotereUno), key!("impara-potere-uno"), 1.5, 14.0),
            Self::Power(_) => about(Sign::Key(Control::PotereDue), key!("impara-potere-due"), 1.5, 14.0),
            Self::LetGo => about(main, key!("impara-lascia"), 0.0, 20.0),
            // Told on the vine, where there is time to read, and still there in flight.
            Self::Catch => about(main, key!("impara-ancora"), 2.5, 16.0),
            Self::Talk => about(main, key!("impara-parla"), 1.0, 20.0),
            // Nothing else goes on without it.
            Self::Run => about(click, key!("impara-corri"), 1.0, f32::INFINITY),
            Self::Climb => about(click, key!("impara-scala"), 1.0, 14.0),
            Self::Grab => about(click, key!("impara-liana"), 1.0, 16.0),
            Self::Goal => about(marker, key!("impara-meta"), 1.0, 9.0),
            Self::Look => about(Sign::Pointer(keys::DRAG), key!("impara-visuale"), 2.0, 14.0),
            Self::Altar => about(altar, key!("impara-altare"), 2.0, 10.0),
            Self::Sheet => about(Sign::Key(Control::Scheda), key!("impara-scheda"), 2.0, 10.0),
            Self::Map => about(Sign::Key(Control::Mappa), key!("impara-mappa"), 2.0, 10.0),
        }
    }

    /// What stands there for somebody who plays with his fingers, if it is something else: the button to press or a hand, and the words.
    fn by_finger(self, hero: &Hero) -> Option<(Sign, Key)> {
        let hand = |symbol| Sign::Picture(symbol, IVORY);
        let button = |symbol| Sign::Button(symbol, GOLD);
        Some(match self {
            Self::Drink => (button(Symbol::Flask), key!("tocca-linfa")),
            Self::Opening => (button(Symbol::Weapon(hero.weapon())), key!("tocca-apertura")),
            Self::Strike => (button(Symbol::Weapon(hero.weapon())), key!("tocca-attacca")),
            Self::Dodge => (button(Symbol::Dodge), key!("tocca-schiva")),
            Self::Power(slot) => (button(Symbol::Power(hero.power(slot))), key!("tocca-potere")),
            Self::LetGo => (button(Symbol::LetGo), key!("tocca-lascia")),
            Self::Catch => (button(Symbol::Vine), key!("tocca-ancora")),
            Self::Talk => (button(Symbol::Talk), key!("tocca-parla")),
            Self::Run => (hand(Symbol::Stick), key!("tocca-corri")),
            Self::Climb => (hand(Symbol::Tap), key!("tocca-scala")),
            Self::Grab => (hand(Symbol::Tap), key!("tocca-liana")),
            Self::Look => (hand(Symbol::Swipe), key!("tocca-visuale")),
            Self::Sheet => (button(Symbol::Sheet), key!("tocca-scheda")),
            Self::Map => (button(Symbol::Map), key!("tocca-mappa")),
            Self::Goal => (self.about().sign, key!("tocca-meta")),
            Self::Altar => return None,
        })
    }

    /// Seconds after which it is said again to somebody who has read it and still has not done it. Without climbing nobody gets to the
    /// seed in the trees.
    fn comes_back(self) -> Option<f32> {
        (self == Self::Climb).then_some(120.0)
    }

    /// Whether whoever has played this game so far has done it.
    fn is_old(self, game: &Progress, start: Vec3) -> bool {
        match self {
            Self::Run => game
                .place
                .is_some_and(|place| Vec3::from(place).distance(start) > STROLL),
            Self::Goal => game.seeds_found != 0,
            Self::Strike => game.enemies_defeated > 0,
            Self::Altar => game.altar.is_some(),
            // Nobody gets a quest or goes on in the first lesson without it.
            Self::Talk => game
                .errands
                .iter()
                .any(|errand| errand.name != LESSON || (1..Errand::DONE).contains(&errand.step)),
            _ => false,
        }
    }
}

/// Metres that somebody has run who knows how to.
const STROLL: f32 = 3.0;
/// Metres by which somebody has come nearer to the goal who follows the compass.
const PURSUIT: f32 = 12.0;
/// Seconds from the start until the goal is explained: when the story has named it.
const TASK: f32 = 9.0;
/// Radians from the middle of the picture at which the goal cannot be seen any more, and by which somebody has turned the view who knows how.
const UNSEEN: f32 = 0.9;
const TURNS: f32 = 0.3;
/// Seconds on a vine before it is time to let go.
const SWINGS: f32 = 0.6;

/// Metres to an enemy: far enough to read something else, near enough to be hit by him when he gets ready (the saw of a drone comes from 13
/// metres away), near enough to strike at him, and to think of the powers.
const CALM: f32 = 16.0;
const AIMED: f32 = 14.0;
const SEEN: f32 = 12.0;
const CLOSE: f32 = 8.0;
/// Metres to the lower end of a vine that a click can mean, and how much higher or lower it may be.
const REACH: f32 = 12.0;
const STEP: f32 = 3.5;
/// Metres to an altar whose light catches the eye, and to one that helps.
const GLOW: f32 = 14.0;
const HELPED: f32 = 3.0;
/// Share of the life below which an altar is worth a way and Linfa is not wasted, and a healing power is worth its energy.
const WEAK: f32 = 0.6;
const HURT: f32 = 0.75;
/// Metres that somebody has run who is on his way, and that lie before him if a look at the map is worth it.
const UNDER_WAY: f32 = 40.0;
const FAR: f32 = 60.0;

/// Seconds until a hint is there, until it is gone, and before the next one comes.
const COMES: f32 = 0.35;
const GOES: f32 = 0.25;
const RESTS: f32 = 0.9;

/// What the hero has done since he has appeared.
#[derive(Clone, Copy, Debug, Default)]
struct Trail {
    seconds: f32,
    /// Metres on foot
    ran: f32,
    last: Option<Vec3>,
    /// Seconds on the vine that he holds, and whether he has just left one
    swung: f32,
    has_let_go: bool,
    /// Whether he has been in the air since then, and whether he has just caught the next one
    flies: bool,
    has_caught: bool,
    /// Metres to the goal when its hint appeared
    goal: Option<f32>,
    /// Radians by which the player has turned the view
    turned: f32,
    /// Flasks of Linfa that he had, and whether one of them is gone now
    sap: u8,
    has_drunk: bool,
}

/// What the player knows, and the hint that is there.
#[derive(Resource, Debug, Default)]
pub struct Hints {
    known: [bool; COUNT],
    /// Whether the options have kept any of them. If they are empty after that, the player wants to hear everything again.
    has_kept: bool,
    /// Seconds for which each of them has been there, and until it may come again
    spent: [f32; COUNT],
    pauses: [f32; COUNT],
    /// Its place in [`ALL`]
    shown: Option<usize>,
    /// How clearly it is seen
    share: f32,
    /// Seconds for which it still stays, or until the next one may come
    lingers: f32,
    rests: f32,
    /// Whether the player has done what is there
    is_done: bool,
    /// Colour of the picture before its words
    ink: Color,
    trail: Trail,
}

#[derive(Resource)]
pub struct Plate {
    plate: Entity,
    cap: Entity,
    letters: Entity,
    picture: Entity,
    text: Entity,
}

#[cfg(test)]
impl Plate {
    /// The whole, what is written on its key, and its words.
    pub fn parts(&self) -> (Entity, Entity, Entity) {
        (self.plate, self.letters, self.text)
    }
}

/// The words of every hint for somebody who plays with his fingers.
#[cfg(test)]
pub fn for_fingers(hero: &Hero) -> Vec<String> {
    let words = ALL.map(|hint| hint.by_finger(hero).map_or(hint.about().text, |(_, words)| words));
    words.map(|words| text(words).into_owned()).into()
}

pub fn build(app: &mut App) {
    app.init_resource::<Hints>().add_systems(PreUpdate, notice);
}

/// Size of the letters on a key, and of a picture in its place. For fingers the size of a button, of the picture on it, and of a hand.
const LETTERS: f32 = 15.0;
const PICTURE: f32 = 30.0;
const BUTTON: f32 = 38.0;
const ON_BUTTON: f32 = 24.0;
const HAND: f32 = 36.0;

pub fn hang(commands: &mut Commands, root: Entity) {
    let looks = (
        BackgroundColor(NIGHT.with_alpha(GROUND)),
        BorderColor::all(GOLD),
        UiTransform::IDENTITY,
        Pickable::IGNORE,
    );
    let plate = commands.spawn((Node::default(), looks, ChildOf(root))).id();
    let sign = Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let sign = commands.spawn((sign, Pickable::IGNORE, ChildOf(plate))).id();
    let cap = commands.spawn((blank_cap(LETTERS), ChildOf(sign))).id();
    let letters = commands.spawn((letters(Cap::Other(None), LETTERS), ChildOf(cap))).id();
    let picture = commands
        .spawn((symbol(Symbol::Marker, PICTURE, GOLD), ChildOf(sign)))
        .insert(picture(PICTURE))
        .id();
    let text = commands
        .spawn((words("", 18.0, IVORY), Node::default(), ChildOf(plate)))
        .id();
    commands.insert_resource(Plate {
        plate,
        cap,
        letters,
        picture,
        text,
    });
}

/// It lies on the key or on the button, in the middle.
fn picture(size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: px(size),
        height: px(size),
        ..default()
    }
}

/// Above the life, and with fingers below the task, above the thumb that leads the hero.
pub fn arrange(form: Res<Form>, plate: Res<Plate>, mut shapes: Shapes) {
    let place = Node {
        position_type: PositionType::Absolute,
        border: UiRect::left(px(3)),
        border_radius: BorderRadius::right(px(9)),
        align_items: AlignItems::Center,
        column_gap: px(form.pick(13.0, 11.0)),
        ..default()
    };
    shapes.node(
        plate.plate,
        form.pick(
            Node {
                left: px(28),
                bottom: px(114),
                padding: UiRect::new(px(13), px(18), px(10), px(10)),
                ..place.clone()
            },
            Node {
                left: px(16),
                top: px(138),
                padding: UiRect::new(px(10), px(14), px(6), px(6)),
                ..place
            },
        ),
    );
    shapes.node(
        plate.cap,
        form.pick(
            cap_node(LETTERS),
            Node {
                width: px(BUTTON),
                height: px(BUTTON),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                flex_shrink: 0.0,
                ..default()
            },
        ),
    );
    shapes.letters(plate.text, form.pick(18.0, 16.0));
    shapes.node(
        plate.text,
        Node {
            max_width: px(form.pick(390.0, 280.0)),
            ..default()
        },
    );
}

const GROUND: f32 = 0.84;

/// In every state, because whoever wants to hear everything again may ask for it in the menu before he has been in the forest.
pub fn notice(options: Res<Options>, mut hints: ResMut<Hints>) {
    if options.is_changed() && !options.0.learnt.is_empty() {
        hints.has_kept = true;
    }
}

/// Another game begins or goes on. What the player knows he still knows, and a game that goes on tells more.
pub fn begin(game: Option<Res<Game>>, realm: Option<Res<Realm>>, mut hints: ResMut<Hints>) {
    let hints = &mut *hints;
    (hints.shown, hints.share, hints.rests) = (None, 0.0, RESTS);
    hints.trail = Trail::default();
    if let (Some(game), Some(realm)) = (game, realm) {
        for (hint, known) in ALL.iter().zip(&mut hints.known) {
            *known |= hint.is_old(&game.0, realm.places.start);
        }
    }
}

/// He is talking to somebody of the village.
pub fn talked(mut hints: ResMut<Hints>) {
    for (hint, known) in ALL.iter().zip(&mut hints.known) {
        *known |= *hint == Hint::Talk;
    }
}

/// Everything that a hint can depend on.
struct Scene {
    way: Way,
    deed: Option<Deed>,
    /// Share of the life that is left, and whether more of it is coming already
    life: f32,
    is_healing: bool,
    /// Whether each power is ready and can be paid, and whether it would help
    can_cast: [bool; 2],
    would_help: [bool; 2],
    /// Whether Enter means somebody to talk to, and whether the hero aims at an enemy
    can_talk: bool,
    has_target: bool,
    /// The page that the player opens
    panel: Option<Panel>,
    /// What the first lesson waits for, and whether somebody has asked him to do something else
    lesson: Option<What>,
    has_quest: bool,
    /// Whether a ladder, or a vine to swing on, ends so near that a click on it leads there
    by_a_ladder: bool,
    by_a_vine: bool,
    /// Metres to the nearest altar, enemy, enemy that gets ready to strike, enemy that stands open, and to the goal
    altar: f32,
    enemy: f32,
    striker: f32,
    opening: f32,
    goal: Option<f32>,
    /// Radians from the middle of the picture to the goal
    aside: f32,
    trail: Trail,
}

fn flat(way: Vec3) -> f32 {
    way.with_y(0.0).length()
}

fn is_beside(soles: Vec3, vines: &[Vine], is_ladder: bool) -> bool {
    vines.iter().any(|vine| {
        let way = vine.tip - soles;
        vine.is_ladder == is_ladder && way.y.abs() < STEP && flat(way) < REACH
    })
}

impl Scene {
    /// Whether the first lesson waits for this. Then it is said to everybody, also to whoever knows it, for as long as it takes.
    fn is_asked(&self, hint: Hint) -> bool {
        match (self.lesson, hint) {
            (Some(What::Climb), Hint::Climb) | (Some(What::Swing), Hint::LetGo) => true,
            // Whoever has come down again has to climb up first.
            (Some(What::Swing), Hint::Grab) => self.by_a_vine,
            (Some(What::Swing), Hint::Climb) => !self.by_a_vine,
            (Some(What::Cast(wanted)), Hint::Power(slot)) => wanted == slot,
            _ => false,
        }
    }

    /// Cannot wait until a calmer one has been read. A wounded hero needs an altar more than a ladder or a view.
    fn is_urgent(&self, hint: Hint) -> bool {
        match hint {
            Hint::Drink | Hint::Opening | Hint::Strike | Hint::Dodge | Hint::Power(_) => true,
            Hint::LetGo | Hint::Catch | Hint::Talk => true,
            Hint::Altar => self.life < WEAK,
            _ => self.is_asked(hint),
        }
    }

    fn needs(&self, hint: Hint) -> bool {
        let is_on_foot = matches!(self.way, Way::Free | Way::Dash);
        let is_calm = self.enemy > CALM;
        let is_asked = self.is_asked(hint);
        match hint {
            Hint::Drink => self.trail.sap > 0 && (f32::EPSILON..WEAK).contains(&self.life) && !self.is_healing,
            Hint::Opening => is_on_foot && self.opening < SEEN,
            Hint::Strike => is_on_foot && self.enemy < SEEN && self.has_target,
            Hint::Dodge => is_on_foot && self.striker < AIMED,
            Hint::Power(slot) => {
                let slot = usize::from(slot & 1);
                let is_useful = self.enemy < CLOSE && self.would_help[slot];
                is_on_foot && self.can_cast[slot] && (is_asked || is_useful)
            }
            Hint::LetGo | Hint::Catch => self.trail.swung > SWINGS,
            Hint::Talk => self.can_talk,
            Hint::Run => is_calm,
            Hint::Climb => is_calm && is_on_foot && (is_asked || self.by_a_ladder),
            Hint::Grab => is_calm && is_on_foot && self.by_a_vine,
            Hint::Goal => is_calm && self.goal.is_some() && self.trail.seconds > TASK,
            Hint::Look => is_calm && is_on_foot && self.aside > UNSEEN && self.trail.seconds > TASK,
            Hint::Altar => is_calm && (self.life < WEAK || self.altar < GLOW),
            Hint::Sheet => is_calm && is_on_foot && self.has_quest,
            Hint::Map => {
                let is_under_way = self.trail.ran > UNDER_WAY && self.goal.is_some_and(|metres| metres > FAR);
                is_calm && is_on_foot && self.lesson.is_none() && is_under_way
            }
        }
    }

    fn shows(&self, hint: Hint) -> bool {
        match hint {
            Hint::Drink => self.trail.has_drunk,
            // Whoever strikes in that moment may do so by chance. It is over when it has been read.
            Hint::Opening => false,
            Hint::Strike => matches!(self.deed, Some(Deed::Attack(_))),
            Hint::Dodge => self.deed == Some(Deed::Dodge),
            Hint::Power(slot) => self.deed == Some(Deed::Cast(slot)),
            Hint::LetGo => self.trail.has_let_go,
            Hint::Catch => self.trail.has_caught,
            // Seen by `talked`: meanwhile the display is away.
            Hint::Talk => false,
            Hint::Run => self.trail.ran > STROLL,
            Hint::Climb => matches!(self.way, Way::Climb(..)),
            Hint::Grab => matches!(self.way, Way::Vine(_)),
            Hint::Goal => {
                let way = self.trail.goal.zip(self.goal);
                way.is_some_and(|(before, now)| before - now > PURSUIT)
            }
            Hint::Look => self.trail.turned > TURNS,
            Hint::Altar => self.altar < HELPED,
            Hint::Sheet => self.panel == Some(Panel::Sheet),
            Hint::Map => self.panel == Some(Panel::Map),
        }
    }
}

impl Trail {
    fn follow(&mut self, soles: Vec3, way: Way, is_on_ground: bool, sap: u8, delta: f32) {
        self.seconds += delta;
        self.has_drunk = sap < std::mem::replace(&mut self.sap, sap);
        let step = self.last.replace(soles).map_or(0.0, |last| flat(soles - last));
        // Whoever is put somewhere else has not run there.
        if way == Way::Free && step < 1.0 {
            self.ran += step;
        }
        let holds = matches!(way, Way::Vine(_));
        self.has_let_go = !holds && self.swung > 0.0;
        self.has_caught = holds && self.flies;
        self.flies = (self.flies || self.has_let_go) && way == Way::Free && !is_on_ground;
        self.swung = if holds { self.swung + delta } else { 0.0 };
    }
}

impl Hints {
    /// What the player knows now is kept with the options, and what they have kept he still knows.
    fn remember(&mut self, options: &mut ResMut<Options>) {
        if self.has_kept && options.0.learnt.is_empty() {
            (self.known, self.spent, self.pauses) = Default::default();
            // Or else it would count that he has run already.
            self.trail = Trail::default();
        }
        for (hint, known) in ALL.iter().zip(&mut self.known) {
            let name = hint.about().text.name();
            if options.0.learnt.iter().any(|learnt| learnt == name) {
                *known = true;
            } else if *known {
                options.0.learnt.push(name.into());
            }
        }
        self.has_kept = !options.0.learnt.is_empty();
    }

    /// Shows what is needed most, and lets it go when it is known. Says which one has to be written on the plate.
    fn choose(&mut self, scene: &Scene, delta: f32) -> Option<Hint> {
        for (hint, known) in ALL.iter().zip(&mut self.known) {
            *known |= scene.shows(*hint);
        }
        for pause in &mut self.pauses {
            *pause -= delta;
        }
        let (known, pauses) = (self.known, self.pauses);
        let is_new = |index: usize| scene.is_asked(ALL[index]) || (!known[index] && pauses[index] <= 0.0);
        let is_wanted = |index: usize| is_new(index) && scene.needs(ALL[index]);
        // The smallest one comes first.
        let rank = |index: usize| (!scene.is_urgent(ALL[index]), index);
        if let Some(shown) = self.shown {
            let about = ALL[shown].about();
            self.lingers = if scene.needs(ALL[shown]) {
                about.lingers
            } else {
                self.lingers - delta
            };
            self.spent[shown] += delta;
            if self.spent[shown] >= about.lasts {
                match ALL[shown].comes_back() {
                    Some(seconds) => (self.spent[shown], self.pauses[shown]) = (0.0, seconds),
                    None => self.known[shown] = true,
                }
            }
            let is_urgent = |index: &usize| scene.is_urgent(ALL[*index]) && is_wanted(*index);
            let is_pushed = (0..COUNT).filter(is_urgent).any(|index| rank(index) < rank(shown));
            // Whoever does what the lesson asks for has understood it, even if the lesson itself still waits for the end.
            let is_asked = scene.is_asked(ALL[shown]) && !scene.shows(ALL[shown]);
            self.is_done = self.known[shown] && !is_asked;
            let is_over = self.is_done || (self.pauses[shown] > 0.0 && !is_asked);
            let stays = !is_over && self.lingers >= 0.0 && !is_pushed;
            let (goal, seconds) = if stays { (1.0, COMES) } else { (0.0, GOES) };
            self.share = approach(self.share, goal, delta, seconds);
            if self.share <= 0.0 && !stays {
                self.shown = None;
                self.rests = RESTS;
            }
            return None;
        }
        self.rests -= delta;
        let next = (0..COUNT)
            .filter(|index| is_wanted(*index))
            .min_by_key(|index| rank(*index))?;
        if self.rests > 0.0 && !scene.is_urgent(ALL[next]) {
            return None;
        }
        self.shown = Some(next);
        self.lingers = 0.0;
        self.is_done = false;
        if ALL[next] == Hint::Goal {
            self.trail.goal = scene.goal;
        }
        Some(ALL[next])
    }
}

pub fn show(
    (time, plate, trouble): (Res<Time>, Res<Plate>, Res<SaveTrouble>),
    (game, realm, vines): (Option<Res<Game>>, Option<Res<Realm>>, Res<Vines>),
    (input, target, action): (Res<FrameInput>, Res<Target>, Res<MainAction>),
    (goal, goal_at, form, rival, journey): (Res<Goal>, Res<GoalAt>, Res<Form>, Res<Rival>, Res<Journey>),
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<(
        &Hero,
        &Body,
        &Transform,
        &Life,
        &Conditions,
        &Energy,
        &Recharge,
        &Way,
        &Act,
    )>,
    enemies: Query<(&Transform, &Life, Option<&Act>, Option<&Conditions>), With<Enemy>>,
    mut options: ResMut<Options>,
    mut hints: ResMut<Hints>,
    mut brush: Brush,
    mut shapes: Shapes,
    mut caps: Query<&mut Cap>,
) {
    let (Some(game), Some(realm), Some(hero)) = (game, realm, heroes.iter().next()) else {
        brush.show(plate.plate, false);
        return;
    };
    let game = &game.0;
    hints.remember(&mut options);
    let (hero, body, place, life, conditions, energy, recharge, way, act) = hero;
    let soles = place.translation;
    let delta = time.delta_secs();
    let is_on_ground = body.mover.ground.is_some();
    hints.trail.follow(soles, *way, is_on_ground, game.sap, delta);
    hints.trail.turned += input.orbit.length();
    let powers = [0, 1].map(|slot| ts_arsenal::power(hero.power(slot)));
    let lesson = ts_quests::open(game).find(|open| open.quest.name == LESSON);
    let [mut enemy, mut striker, mut opening] = [f32::INFINITY; 3];
    for (at, _, act, conditions) in enemies.iter().filter(|(_, life, ..)| life.now > 0.0) {
        let away = at.translation.distance(soles);
        enemy = enemy.min(away);
        if act.is_some_and(|act| act.deed == Some(Deed::Windup)) {
            striker = striker.min(away);
        }
        if conditions.is_some_and(|conditions| conditions.exposed > 0.0) {
            opening = opening.min(away);
        }
    }
    let way_to_goal = goal_at.0.map(|goal| goal - soles);
    if goal.is_changed() && hints.trail.goal.is_some() {
        // Another one that lies nearer is not one that he has run to.
        hints.trail.goal = way_to_goal.map(Vec3::length);
    }
    let aside = way_to_goal
        .zip(cameras.iter().next())
        .map_or(0.0, |(way, camera)| compass::aside(way, camera.forward().into()).abs());
    let altars = realm.places.altars.iter().map(|altar| altar.distance(soles));
    let scene = Scene {
        way: *way,
        deed: act.deed,
        life: life.share(),
        is_healing: conditions.healing > 0.0,
        can_cast: [0, 1].map(|slot| recharge.left[slot] <= 0.0 && energy.now >= powers[slot].energy),
        would_help: powers.map(|power| !matches!(power.form, Spell::Tide { .. }) || life.share() < HURT),
        can_talk: matches!(*action, MainAction::Talk(_)),
        has_target: target.0.is_some(),
        panel: input.panel,
        lesson: lesson.map(|open| open.what()),
        has_quest: ts_quests::open(game).any(|open| open.quest.name != LESSON),
        by_a_ladder: is_beside(soles, &vines.0, true),
        by_a_vine: is_beside(soles, &vines.0, false),
        altar: altars.fold(f32::INFINITY, f32::min),
        enemy,
        striker,
        opening,
        goal: way_to_goal.map(Vec3::length),
        aside,
        trail: hints.trail,
    };
    let mut hint = hints.choose(&scene, delta);
    if form.is_changed() {
        // The one that is there goes on in other words.
        hint = hints.shown.map(|shown| ALL[shown]);
    }
    if let Some(hint) = hint {
        let About { sign, text: line, .. } = hint.about();
        let by_finger = form.is_touch().then(|| hint.by_finger(hero)).flatten();
        let (sign, line) = by_finger.unwrap_or((sign, line));
        let line = match hint {
            Hint::Power(slot) => {
                let power = text(names::power(hero.power(slot)));
                fill(line, &[("potere", power.into())]).into()
            }
            Hint::Altar => fill(line, &[crate::saves(&trouble)]).into(),
            _ => text(line),
        };
        brush.write(plate.text, line);
        let hand = form.pick(PICTURE, HAND);
        let (letters, shown) = match sign {
            Sign::Key(control) => (Cap::Of(control), None),
            Sign::Pointer(name) => (Cap::Other(Some(name)), None),
            Sign::Picture(picture, ink) => (Cap::Other(None), Some((picture, ink, hand))),
            Sign::Button(picture, ink) => (Cap::Other(None), Some((picture, ink, ON_BUTTON))),
        };
        if let Ok(mut cap) = caps.get_mut(plate.letters) {
            *cap = letters;
        }
        brush.show(plate.cap, !matches!(sign, Sign::Picture(..)));
        brush.show(plate.picture, shown.is_some());
        if let Some((symbol, ink, size)) = shown {
            brush.image(plate.picture, Some(symbol.area()));
            shapes.node(plate.picture, picture(size));
            hints.ink = ink;
        }
    }
    let lower = if form.is_touch() && (rival.0.is_some() || journey.to.is_some()) {
        LOWER
    } else {
        0.0
    };
    draw(&hints, &plate, lower, &mut brush);
}

/// Pixels by which the hints stand lower with fingers in the fight with a lord and on a journey: the story is lower too, and needs the whole
/// width of a phone.
const LOWER: f32 = 32.0;

fn draw(hints: &Hints, plate: &Plate, lower: f32, brush: &mut Brush) {
    brush.show(plate.plate, hints.share > 0.0);
    if hints.shown.is_none() || hints.share <= 0.0 {
        return;
    }
    let share = hints.share;
    let fade = |color: Color| color.with_alpha(color.alpha() * share);
    // Well done.
    let words = if hints.is_done { GOLD } else { IVORY };
    brush.ground(plate.plate, NIGHT.with_alpha(GROUND * share));
    brush.edge(plate.plate, fade(GOLD));
    brush.ground(plate.cap, fade(KEY));
    brush.edge(plate.cap, fade(KEY_EDGE));
    brush.letters(plate.letters, fade(IVORY));
    brush.letters(plate.text, fade(words));
    brush.tint(plate.picture, fade(hints.ink));
    brush.shift(plate.plate, -20.0 * (1.0 - share).powi(2), lower);
}
