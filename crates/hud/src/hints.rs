//! What the player has not done yet, said at the moment when it is needed: how to run, to climb and to swing, how to fight, where to go. One
//! line at a time stands above the life at the lower left, away from the hero and from what Enter does. It goes as soon as the player has done
//! it and never comes back, not even on another day: [`Options`] keep the names of the hints that he does not need any more. Whatever has been
//! read counts as done, except for what nobody can do without ([`Hint::comes_back`]).
//!
//! The next hint: a value in [`Hint`] and in [`ALL`], how it looks and how long it stays ([`Hint::about`]), when it is needed
//! ([`Scene::needs`]), and how one sees that the player knows it ([`Scene::shows`]). Its text is in `assets/i18n/it/hud.ftl`.

use bevy::prelude::*;
use ts_arsenal::Spell;
use ts_contracts::{
    Act, Body, Deed, Enemy, Energy, FrameInput, Game, Hero, Life, MainCamera, Options, Realm, Recharge, SaveTrouble,
    Vine, Vines, Way,
};
use ts_core::Progress;
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::compass;
use crate::look::{GOLD, IVORY, KEY, KEY_EDGE, NIGHT, Symbol, approach, blank_cap, keys, strong, symbol, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hint {
    Strike,
    Dodge,
    /// The first or the second superpower
    Power(u8),
    LetGo,
    /// The next vine in flight, with the same key
    Catch,
    Run,
    Climb,
    Grab,
    Goal,
    Look,
    Altar,
}

const COUNT: usize = 12;
/// If several are needed, the first one is shown, and an urgent one before the others ([`Scene::is_urgent`]).
const ALL: [Hint; COUNT] = [
    Hint::Strike,
    Hint::Dodge,
    Hint::Power(0),
    Hint::Power(1),
    Hint::LetGo,
    Hint::Catch,
    Hint::Run,
    Hint::Climb,
    Hint::Grab,
    Hint::Goal,
    Hint::Look,
    Hint::Altar,
];

/// What stands before the words.
#[derive(Clone, Copy)]
enum Sign {
    Key(Key),
    Picture(Symbol, Color),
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
        match self {
            Self::Strike => about(Sign::Key(keys::ENTER), key!("impara-attacca"), 1.5, 20.0),
            Self::Dodge => about(Sign::Key(keys::SPACE), key!("impara-schiva"), 3.5, 20.0),
            Self::Power(0) => about(Sign::Key(keys::POWERS[0]), key!("impara-potere-uno"), 1.5, 14.0),
            Self::Power(_) => about(Sign::Key(keys::POWERS[1]), key!("impara-potere-due"), 1.5, 14.0),
            Self::LetGo => about(Sign::Key(keys::ENTER), key!("impara-lascia"), 0.0, 20.0),
            // Told on the vine, where there is time to read, and still there in flight.
            Self::Catch => about(Sign::Key(keys::ENTER), key!("impara-ancora"), 2.5, 16.0),
            // Nothing else goes on without it.
            Self::Run => about(Sign::Key(keys::CLICK), key!("impara-corri"), 1.0, f32::INFINITY),
            Self::Climb => about(Sign::Key(keys::CLICK), key!("impara-scala"), 1.0, 14.0),
            Self::Grab => about(Sign::Key(keys::CLICK), key!("impara-liana"), 1.0, 16.0),
            Self::Goal => about(marker, key!("impara-meta"), 1.0, 9.0),
            Self::Look => about(Sign::Key(keys::DRAG), key!("impara-visuale"), 2.0, 14.0),
            Self::Altar => about(altar, key!("impara-altare"), 2.0, 10.0),
        }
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
/// Share of the life below which an altar is worth a way, and a healing power its energy.
const WEAK: f32 = 0.6;
const HURT: f32 = 0.75;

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
}

/// What the player knows, and the hint that is there.
#[derive(Resource, Debug, Default)]
pub struct Hints {
    known: [bool; COUNT],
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

pub fn build(app: &mut App) {
    app.init_resource::<Hints>();
}

/// Size of the letters on a key, and of a picture in its place.
const LETTERS: f32 = 15.0;
const PICTURE: f32 = 30.0;

pub fn hang(commands: &mut Commands, root: Entity) {
    let plate = Node {
        position_type: PositionType::Absolute,
        left: px(28),
        // Above the life.
        bottom: px(114),
        padding: UiRect::new(px(13), px(18), px(10), px(10)),
        border: UiRect::left(px(3)),
        border_radius: BorderRadius::right(px(9)),
        align_items: AlignItems::Center,
        column_gap: px(13),
        ..default()
    };
    let looks = (
        BackgroundColor(NIGHT.with_alpha(GROUND)),
        BorderColor::all(GOLD),
        UiTransform::IDENTITY,
        Pickable::IGNORE,
    );
    let plate = commands.spawn((plate, looks, ChildOf(root))).id();
    let sign = Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let sign = commands.spawn((sign, Pickable::IGNORE, ChildOf(plate))).id();
    let cap = commands.spawn((blank_cap(LETTERS), ChildOf(sign))).id();
    let letters = commands.spawn((strong("", LETTERS, IVORY), ChildOf(cap))).id();
    let picture = commands
        .spawn((symbol(Symbol::Marker, PICTURE, GOLD), ChildOf(sign)))
        .insert(Node {
            position_type: PositionType::Absolute,
            width: px(PICTURE),
            height: px(PICTURE),
            ..default()
        })
        .id();
    let narrow = Node {
        max_width: px(300),
        ..default()
    };
    let text = commands.spawn((words("", 18.0, IVORY), narrow, ChildOf(plate))).id();
    commands.insert_resource(Plate {
        plate,
        cap,
        letters,
        picture,
        text,
    });
}

const GROUND: f32 = 0.84;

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

/// Everything that a hint can depend on.
struct Scene<'a> {
    soles: Vec3,
    way: Way,
    deed: Option<Deed>,
    /// Share of the life that is left
    life: f32,
    /// Whether each power is ready, can be paid and would help
    can_cast: [bool; 2],
    vines: &'a [Vine],
    altars: &'a [Vec3],
    /// Metres to the nearest enemy, to the nearest one that gets ready to strike, and to the goal
    enemy: f32,
    striker: f32,
    goal: Option<f32>,
    /// Radians from the middle of the picture to the goal
    aside: f32,
    trail: Trail,
}

fn flat(way: Vec3) -> f32 {
    way.with_y(0.0).length()
}

impl Scene<'_> {
    /// Cannot wait until a calmer one has been read. A wounded hero needs an altar more than a ladder or a view.
    fn is_urgent(&self, hint: Hint) -> bool {
        match hint {
            Hint::Strike | Hint::Dodge | Hint::Power(_) | Hint::LetGo | Hint::Catch => true,
            Hint::Altar => self.life < WEAK,
            _ => false,
        }
    }

    fn needs(&self, hint: Hint) -> bool {
        let is_on_foot = matches!(self.way, Way::Free | Way::Dash);
        let is_calm = self.enemy > CALM;
        match hint {
            Hint::Strike => is_on_foot && self.enemy < SEEN,
            Hint::Dodge => is_on_foot && self.striker < AIMED,
            Hint::Power(slot) => is_on_foot && self.enemy < CLOSE && self.can_cast[usize::from(slot & 1)],
            Hint::LetGo | Hint::Catch => self.trail.swung > SWINGS,
            Hint::Run => is_calm,
            Hint::Climb => is_calm && is_on_foot && self.is_beside_a_vine(true),
            Hint::Grab => is_calm && is_on_foot && self.is_beside_a_vine(false),
            Hint::Goal => is_calm && self.goal.is_some() && self.trail.seconds > TASK,
            Hint::Look => is_calm && is_on_foot && self.aside > UNSEEN && self.trail.seconds > TASK,
            Hint::Altar => is_calm && (self.life < WEAK || self.altar() < GLOW),
        }
    }

    fn shows(&self, hint: Hint) -> bool {
        match hint {
            Hint::Strike => matches!(self.deed, Some(Deed::Attack(_))),
            Hint::Dodge => self.deed == Some(Deed::Dodge),
            Hint::Power(slot) => self.deed == Some(Deed::Cast(slot)),
            Hint::LetGo => self.trail.has_let_go,
            Hint::Catch => self.trail.has_caught,
            Hint::Run => self.trail.ran > STROLL,
            Hint::Climb => matches!(self.way, Way::Climb(..)),
            Hint::Grab => matches!(self.way, Way::Vine(_)),
            Hint::Goal => {
                let way = self.trail.goal.zip(self.goal);
                way.is_some_and(|(before, now)| before - now > PURSUIT)
            }
            Hint::Look => self.trail.turned > TURNS,
            Hint::Altar => self.altar() < HELPED,
        }
    }

    fn altar(&self) -> f32 {
        let ways = self.altars.iter().map(|altar| altar.distance(self.soles));
        ways.fold(f32::INFINITY, f32::min)
    }

    /// Whether a ladder, or a vine to swing on, ends so near that a click on it leads there.
    fn is_beside_a_vine(&self, is_ladder: bool) -> bool {
        self.vines.iter().any(|vine| {
            let way = vine.tip - self.soles;
            vine.is_ladder == is_ladder && way.y.abs() < STEP && flat(way) < REACH
        })
    }
}

impl Trail {
    fn follow(&mut self, soles: Vec3, way: Way, is_on_ground: bool, delta: f32) {
        self.seconds += delta;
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
        for (hint, known) in ALL.iter().zip(&mut self.known) {
            let name = hint.about().text.name();
            if options.0.learnt.iter().any(|learnt| learnt == name) {
                *known = true;
            } else if *known {
                options.0.learnt.push(name.into());
            }
        }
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
        let is_wanted = |index: usize| !known[index] && pauses[index] <= 0.0 && scene.needs(ALL[index]);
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
            let is_over = self.known[shown] || self.pauses[shown] > 0.0;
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
        if ALL[next] == Hint::Goal {
            self.trail.goal = scene.goal;
        }
        Some(ALL[next])
    }
}

pub fn show(
    time: Res<Time>,
    plate: Res<Plate>,
    goal: Res<compass::Goal>,
    trouble: Res<SaveTrouble>,
    realm: Option<Res<Realm>>,
    vines: Res<Vines>,
    input: Res<FrameInput>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<(&Hero, &Body, &Transform, &Life, &Energy, &Recharge, &Way, &Act)>,
    enemies: Query<(&Transform, &Life, Option<&Act>), With<Enemy>>,
    mut options: ResMut<Options>,
    mut hints: ResMut<Hints>,
    mut brush: Brush,
) {
    let (Some(realm), Some(hero)) = (realm, heroes.iter().next()) else {
        brush.show(plate.plate, false);
        return;
    };
    hints.remember(&mut options);
    let (hero, body, place, life, energy, recharge, way, act) = hero;
    let soles = place.translation;
    let delta = time.delta_secs();
    hints.trail.follow(soles, *way, body.mover.ground.is_some(), delta);
    hints.trail.turned += input.orbit.length();
    let can_cast = [0, 1].map(|slot| {
        let power = ts_arsenal::power(hero.power(slot));
        let would_help = !matches!(power.form, Spell::Tide { .. }) || life.share() < HURT;
        would_help && recharge.left[usize::from(slot)] <= 0.0 && energy.now >= power.energy
    });
    let (mut enemy, mut striker) = (f32::INFINITY, f32::INFINITY);
    for (at, _, act) in enemies.iter().filter(|(_, life, _)| life.now > 0.0) {
        let away = at.translation.distance(soles);
        enemy = enemy.min(away);
        if act.is_some_and(|act| act.deed == Some(Deed::Windup)) {
            striker = striker.min(away);
        }
    }
    let way_to_goal = goal.place(&realm.places).map(|goal| goal - soles);
    let aside = way_to_goal
        .zip(cameras.iter().next())
        .map_or(0.0, |(way, camera)| compass::aside(way, camera.forward().into()).abs());
    let scene = Scene {
        soles,
        way: *way,
        deed: act.deed,
        life: life.share(),
        can_cast,
        vines: &vines.0,
        altars: &realm.places.altars,
        enemy,
        striker,
        goal: way_to_goal.map(Vec3::length),
        aside,
        trail: hints.trail,
    };
    if let Some(hint) = hints.choose(&scene, delta) {
        let About { sign, text: line, .. } = hint.about();
        let line = match hint {
            Hint::Power(slot) => {
                let power = text(names::power(hero.power(slot)));
                fill(line, &[("potere", power.into())]).into()
            }
            Hint::Altar => fill(line, &[crate::saves(&trouble)]).into(),
            _ => text(line),
        };
        brush.write(plate.text, line);
        let (letters, picture) = match sign {
            Sign::Key(key) => (text(key), None),
            Sign::Picture(picture, _) => (default(), Some(picture)),
        };
        brush.write(plate.letters, letters);
        brush.show(plate.cap, picture.is_none());
        brush.show(plate.picture, picture.is_some());
        if let Some(picture) = picture {
            brush.image(plate.picture, Some(picture.area()));
        }
    }
    draw(&hints, &plate, &mut brush);
}

fn draw(hints: &Hints, plate: &Plate, brush: &mut Brush) {
    brush.show(plate.plate, hints.share > 0.0);
    let Some(shown) = hints.shown.filter(|_| hints.share > 0.0) else {
        return;
    };
    let share = hints.share;
    let fade = |color: Color| color.with_alpha(color.alpha() * share);
    // Well done.
    let words = if hints.known[shown] { GOLD } else { IVORY };
    brush.ground(plate.plate, NIGHT.with_alpha(GROUND * share));
    brush.edge(plate.plate, fade(GOLD));
    brush.ground(plate.cap, fade(KEY));
    brush.edge(plate.cap, fade(KEY_EDGE));
    brush.letters(plate.letters, fade(IVORY));
    brush.letters(plate.text, fade(words));
    if let Sign::Picture(_, color) = ALL[shown].about().sign {
        brush.tint(plate.picture, fade(color));
    }
    brush.shift(plate.plate, -20.0 * (1.0 - share).powi(2), 0.0);
}
