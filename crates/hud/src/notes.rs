//! What comes and goes: lines of story and names of places in the upper middle, one after the other, a new level at the lower right, and how
//! saving went.
//!
//! In a fight the upper middle belongs to the head of the enemy. Whatever has time waits until it is over.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use ts_contracts::{Banner, Body, Enemy, Game, Hero, Journey, Phase, SaveTrouble, Saving, Target};
use ts_core::Errand;
use ts_i18n::{Key, fill, key, language, names, text};
use ts_quests::{LESSON, lords};

use crate::Hung;
use crate::brush::Brush;
use crate::eye::{Eye, place};
use crate::form::{Form, Shapes};
use crate::look::{DANGER, Dark, GOLD, IVORY, MIST, NIGHT, Symbol, approach, dark, rim, strong, symbol, words};
use crate::lord::Rival;
use crate::task;

/// Seconds to come and to go.
const COMES: f32 = 0.3;
const GOES: f32 = 0.5;
/// Seconds that every note stays, and more for every letter.
const STAYS: f32 = 1.9;
const PER_LETTER: f32 = 0.038;
/// So many times as fast its time runs out while another one is waiting. What it has left then is enough to read it.
const HASTE: f32 = 1.6;
/// Metres to the enemy from which on it is a fight. Whoever shoots aims at him long before, and is still on the way.
const FIGHT: f32 = 10.0;
/// Seconds that a note waits for the end of a fight. After them it comes all the same.
const PATIENCE: f32 = 15.0;
/// Seconds without a target after which a fight is over: when one enemy falls the next one may be there, and whoever runs away from one does
/// not aim at him meanwhile.
const CALM: f32 = 1.5;
/// What happens right now, and would be old after a fight or after the notes that have waited for its end.
const NOW: [Key; 10] = [
    key!("avviso-imboscata"),
    key!("capo-mapinguari-inizio"),
    key!("capo-mapinguari-fine"),
    key!("capo-colosso_disboscatore-inizio"),
    key!("capo-colosso_disboscatore-fine"),
    key!("capo-re_della_fangaia-inizio"),
    key!("capo-re_della_fangaia-fine"),
    key!("storia-cuore"),
    key!("viaggio-interrotto"),
    key!("viaggio-fermo"),
];
/// How dark it is behind the words.
const GROUND: f32 = 0.88;
/// Seconds that the result of saving stays.
const SAVED: f32 = 2.2;
const NOT_SAVED: f32 = 5.0;

struct Note {
    /// Small words above it
    above: Option<Key>,
    text: Cow<'static, str>,
    /// Seconds for which it still lets a fight go first
    patience: f32,
    /// It is about this very moment, and the others make way for it.
    is_now: bool,
    /// It says what whoever comes near a lord should know. As soon as the fight has begun it is old.
    is_warning: bool,
}

impl Note {
    /// Seconds for which it stays
    fn lasts(&self) -> f32 {
        STAYS + PER_LETTER * self.text.chars().count() as f32
    }

    fn may_come(&self, moment: Moment) -> bool {
        match moment {
            Moment::Calm => true,
            Moment::Fight => self.is_now || self.patience <= 0.0,
            Moment::Duel => self.is_now,
        }
    }
}

/// What goes on while the notes come.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moment {
    Calm,
    Fight,
    /// With the lord of a zone. That lasts for minutes, and whatever is not about it comes afterwards.
    Duel,
}

/// The notes that come one after the other at the same place: those that are waiting, and the one that is shown.
#[derive(Default)]
struct Row {
    waiting: VecDeque<Note>,
    /// `None` as soon as it goes
    shown: Option<Note>,
    /// How many seconds it is still there, and for how many it has been there
    left: f32,
    seen: f32,
    /// How clearly it is seen
    share: f32,
}

#[derive(Resource, Default)]
pub struct Notes {
    /// Upper middle: the story, places, and what has happened
    story: Row,
    /// Lower right, beside the hero and above his weapons and powers: a new level, which comes in the middle of a fight
    level: Row,
    /// Seconds for which the fight still goes on
    fight: f32,
    /// How far the story has made room for the name of an enemy, from 0 to 1
    aside: f32,
    /// By how much of `FAR` it stands to the right of the middle, because the line of the quest ends there
    beside: f32,
    /// How many of the places that the hero has found have got their note.
    named: usize,
    /// The quests as the player knows them
    errands: Vec<Errand>,
}

impl Notes {
    /// How far the story has come down, from 0 to 1. It has two lines and the whole width of a phone, so what lies below it has to make room.
    pub fn is_lower(&self) -> f32 {
        (self.aside * BELOW_A_NAME / BELOW_A_LINE).min(1.0)
    }
}

/// Where a row is shown.
#[derive(Clone, Copy)]
struct Plate {
    ground: Entity,
    above: Entity,
    text: Entity,
}

#[derive(Resource)]
pub struct Board {
    place: Entity,
    story: Plate,
    level: Plate,
    saving: Entity,
    saving_symbol: Entity,
    saving_text: Entity,
}

impl Board {
    /// The ground of the note about a new level, as long as it is there.
    pub fn level(&self, notes: &Notes) -> Option<Entity> {
        (notes.level.share > 0.0).then_some(self.level.ground)
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<Notes>();
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let place = (Node::default(), UiTransform::IDENTITY, Pickable::IGNORE);
    let place = commands.spawn((place, ChildOf(root))).id();
    let story = plate(commands, place, Dark::Middle);
    let level = plate(commands, root, Dark::Right);
    let saving = commands
        .spawn((
            Node::default(),
            BackgroundColor(NIGHT.with_alpha(0.86)),
            // It belongs to the pause and to the menu as well, and lies above them.
            GlobalZIndex(60),
            Hung(language()),
            Pickable::IGNORE,
        ))
        .id();
    let saving_symbol = commands
        .spawn((symbol(Symbol::Busy, 22.0, GOLD), UiTransform::IDENTITY, ChildOf(saving)))
        .id();
    let saving_text = commands.spawn((words("", 16.0, IVORY), ChildOf(saving))).id();
    commands.insert_resource(Board {
        place,
        story,
        level,
        saving,
        saving_symbol,
        saving_text,
    });
}

fn plate(commands: &mut Commands, parent: Entity, ground: Dark) -> Plate {
    let looks = (dark(ground, GROUND), UiTransform::IDENTITY, Pickable::IGNORE);
    let ground = commands.spawn((Node::default(), looks, ChildOf(parent))).id();
    let above = commands.spawn((words("", 16.0, MIST), ChildOf(ground))).id();
    let centred = TextLayout::justify(Justify::Center);
    let text = strong("", 27.0, IVORY);
    let text = commands
        .spawn((text, centred, rim(), Node::default(), ChildOf(ground)))
        .id();
    Plate { ground, above, text }
}

/// Pixels by which the story goes down with fingers while the name of an enemy or the line of a journey is at its place. With keys there is
/// room for both.
const BELOW_A_NAME: f32 = 46.0;
const BELOW_A_LINE: f32 = 30.0;
/// Pixels between the line of the quest and the words of the story, which with fingers stand side by side. Whoever reads them sees them glide
/// there, over `FAR` in the time in which they come. New ones start there: as long as they are as faint as this.
const BESIDE: f32 = 12.0;
const FAR: f32 = 200.0;
const FAINT: f32 = 0.2;

pub fn arrange(form: Res<Form>, board: Res<Board>, mut shapes: Shapes) {
    shapes.node(
        board.place,
        Node {
            position_type: PositionType::Absolute,
            top: px(form.pick(162.0, 86.0)),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    );
    shapes.node(
        board.story.ground,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            min_width: px(form.pick(560.0, 300.0)),
            padding: form.pick(UiRect::axes(px(90), px(10)), UiRect::axes(px(60), px(5))),
            ..default()
        },
    );
    // Above the weapons and powers. With fingers it is between the buttons for the pages and those for the hero, below two lines of the story.
    let (top, bottom) = form.pick((Val::Auto, px(138)), (px(142), Val::Auto));
    shapes.node(
        board.level.ground,
        Node {
            flex_direction: FlexDirection::Column,
            position_type: PositionType::Absolute,
            right: px(0),
            top,
            bottom,
            align_items: AlignItems::FlexEnd,
            padding: form.pick(
                UiRect::new(px(110), px(28), px(10), px(10)),
                UiRect::new(px(70), px(20), px(5), px(5)),
            ),
            ..default()
        },
    );
    for (plate, width) in [
        (board.story, form.pick(800.0, 460.0)),
        (board.level, form.pick(800.0, 320.0)),
    ] {
        shapes.letters(plate.above, form.pick(16.0, 14.0));
        shapes.letters(plate.text, form.pick(27.0, 20.0));
        shapes.node(
            plate.text,
            Node {
                max_width: px(width),
                ..default()
            },
        );
    }
}

/// How saving went is said on the pages as well, and there the upper right corner is free.
pub fn place_saving(
    form: Res<Form>,
    phase: Option<Res<State<Phase>>>,
    board: Res<Board>,
    mut shapes: Shapes,
    mut before: Local<Option<bool>>,
) {
    let is_below = form.is_touch() && phase.is_some_and(|phase| *phase.get() == Phase::Running);
    if before.replace(is_below) == Some(is_below) && !board.is_changed() {
        return;
    }
    let (top, right) = if is_below { (82.0, 17.0) } else { (24.0, 28.0) };
    shapes.node(
        board.saving,
        Node {
            position_type: PositionType::Absolute,
            top: px(top),
            right: px(right),
            padding: UiRect::axes(px(14), px(7)),
            border_radius: BorderRadius::all(px(10)),
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        },
    );
}

/// Another game begins or goes on. Whoever goes on knows the places that this game has found so far, and its quests.
pub fn forget(game: Option<Res<Game>>, mut notes: ResMut<Notes>, mut banners: ResMut<Messages<Banner>>) {
    *notes = default();
    if let Some(game) = game {
        notes.named = game.0.places_found.len();
        notes.errands.clone_from(&game.0.errands);
    }
    banners.clear();
}

/// Names every place that the hero sees for the first time.
pub fn name_places(game: Option<Res<Game>>, mut notes: ResMut<Notes>) {
    let Some(game) = game else { return };
    while let Some(place) = game.0.places_found.get(notes.named) {
        notes.named += 1;
        let Some(name) = Key::find(place) else {
            warn!("no text {place}");
            continue;
        };
        notes.story.waiting.push_back(Note {
            above: Some(key!("scoperta")),
            text: text(name),
            patience: PATIENCE,
            is_now: false,
            is_warning: false,
        });
    }
}

/// Says which quests are new, which are finished, and what the hero has got for them.
pub fn name_quests(game: Option<Res<Game>>, mut notes: ResMut<Notes>) {
    let Some(game) = game.filter(DetectChanges::is_changed) else {
        return;
    };
    let notes = &mut *notes;
    let errands = &game.0.errands;
    if notes.errands == *errands {
        return;
    }
    for quest in ts_quests::quests() {
        let find = |errands: &[Errand]| {
            let errand = errands.iter().find(|errand| errand.name == quest.name);
            errand.map(|errand| errand.step == Errand::DONE)
        };
        let mut say = |above: Key, name: &'static str| {
            if let Some(name) = Key::find(name) {
                notes.story.waiting.push_back(Note {
                    above: Some(above),
                    text: text(name),
                    patience: PATIENCE,
                    is_now: false,
                    is_warning: false,
                });
            }
        };
        match (find(&notes.errands), find(errands)) {
            (None | Some(false), Some(true)) => {
                say(key!("nota-concluso"), quest.title);
                if let Some(gift) = quest.gift {
                    say(key!("nota-dono"), gift);
                }
            }
            // The first lesson begins by itself, and nobody has asked for anything yet.
            (None, Some(false)) if quest.name != LESSON => say(key!("nota-incarico"), quest.title),
            _ => {}
        }
    }
    notes.errands.clone_from(errands);
}

pub fn show_banners(
    time: Res<Time>,
    board: Res<Board>,
    game: Option<Res<Game>>,
    trouble: Res<SaveTrouble>,
    form: Res<Form>,
    (target, rival, journey): (Res<Target>, Res<Rival>, Res<Journey>),
    (line, task): (Res<task::Line>, Res<task::Shown>),
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    eye: Eye,
    enemies: Query<&Transform, With<Enemy>>,
    heroes: Query<&Body, With<Hero>>,
    mut banners: MessageReader<Banner>,
    mut notes: ResMut<Notes>,
    mut brush: Brush,
) {
    if board.is_changed() {
        // They speak another language.
        (notes.story, notes.level) = default();
    }
    for banner in banners.read() {
        let (Some(key), Some(game)) = (Key::find(banner.text), &game) else {
            warn!("no text {}", banner.text);
            continue;
        };
        let game = &game.0;
        let values = [
            ("livello", game.level.into()),
            ("semi", game.seed_count().into()),
            ("nome", text(names::hero(game.hero)).into()),
            crate::saves(&trouble),
        ];
        let text = fill(key, &values);
        let row = if key == key!("avviso-livello") {
            &mut notes.level
        } else {
            &mut notes.story
        };
        if row.waiting.back().is_none_or(|last| last.text != text) {
            let is_now = NOW.contains(&key);
            if key == key!("storia-cuore") {
                // This is the end of the story. Whatever has waited until now would only come after it.
                row.forget();
            }
            row.waiting.push_back(Note {
                above: None,
                text: text.into(),
                patience: if is_now { 0.0 } else { PATIENCE },
                is_now,
                is_warning: lords().each.iter().any(|lord| lord.before.contains(&key.name())),
            });
        }
    }
    let delta = time.delta_secs();
    let enemy = target.0.and_then(|enemy| enemies.get(enemy).ok());
    let is_close = |enemy: &Transform| {
        heroes
            .iter()
            .any(|hero| hero.mover.feet.distance(enemy.translation) < FIGHT)
    };
    // Wherever he is, the fight with a lord goes on until one of the two has fallen.
    let is_duel = rival.0.is_some();
    notes.fight = if is_duel || enemy.is_some_and(is_close) {
        CALM
    } else {
        notes.fight - delta
    };
    let moment = match notes.fight > 0.0 {
        _ if is_duel => Moment::Duel,
        true => Moment::Fight,
        false => Moment::Calm,
    };
    if is_duel {
        notes.story.waiting.retain(|note| !note.is_warning);
    }
    let wanted = match form.is_touch() {
        true if is_duel || enemy.is_some() => BELOW_A_NAME,
        true if journey.to.is_some() => BELOW_A_LINE,
        _ => 0.0,
    };
    notes.aside = approach(notes.aside, wanted / BELOW_A_NAME, delta, COMES);
    // In the middle, unless the line of the quest ends there. Then only as far to the right as it has to.
    let beside = || {
        let line = line.place(&task, &nodes).filter(|_| form.is_touch())?;
        let words = place(nodes.get(board.story.text).ok()?);
        let free = 0.5 * (eye.screen()?.x - words.width());
        let last = (free - form.edge()).max(0.0);
        (words.min.y < line.max.y).then(|| (line.max.x + BESIDE - free).clamp(0.0, last))
    };
    let beside = beside().unwrap_or_default() / FAR;
    notes.beside = if notes.story.share < FAINT {
        beside
    } else {
        approach(notes.beside, beside, delta, COMES)
    };
    let shift = Vec2::new(FAR * notes.beside, BELOW_A_NAME * notes.aside).round();
    brush.shift(board.place, shift.x, shift.y);
    notes.story.show(board.story, moment, delta, &mut brush);
    // Only the signs of enemies come there, and they make way.
    notes.level.show(board.level, Moment::Calm, delta, &mut brush);
}

impl Row {
    fn show(&mut self, plate: Plate, moment: Moment, delta: f32, brush: &mut Brush) {
        if moment != Moment::Duel {
            for note in &mut self.waiting {
                note.patience -= delta;
            }
        }
        if self.waiting.iter().any(|note| note.is_now) {
            self.make_way();
        }
        if self.left <= 0.0 && self.share <= 0.0 {
            let find = |is_next: &dyn Fn(&Note) -> bool| self.waiting.iter().position(is_next);
            let next = find(&|note| note.is_now).or_else(|| find(&|note| note.may_come(moment)));
            let Some(note) = next.and_then(|next| self.waiting.remove(next)) else {
                // The specimen of the loading screen may still be there, or the note that the player saw when leaving the last game.
                brush.show(plate.ground, false);
                return;
            };
            (self.left, self.seen) = (note.lasts(), 0.0);
            brush.write(plate.above, note.above.map(text).unwrap_or_default());
            brush.write(plate.text, note.text.clone());
            self.shown = Some(note);
        }
        let goal = if self.left > 0.0 { 1.0 } else { 0.0 };
        // It stays shorter if others are waiting that may come.
        let is_awaited = self.waiting.iter().any(|note| note.may_come(moment));
        if self.share >= 1.0 || goal == 0.0 {
            self.left -= delta * if is_awaited { HASTE } else { 1.0 };
            self.seen += delta;
        }
        if self.left <= 0.0 {
            self.shown = None;
        }
        let share = approach(self.share, goal, delta, if goal > 0.0 { COMES } else { GOES });
        if share == self.share {
            return;
        }
        self.share = share;
        brush.show(plate.ground, share > 0.0);
        brush.letters(plate.text, IVORY.with_alpha(share));
        brush.letters(plate.above, GOLD.with_alpha(share));
        brush.shift(plate.ground, 0.0, -14.0 * (1.0 - share).powi(2));
        brush.tint(plate.ground, NIGHT.with_alpha(GROUND * share));
    }

    /// Nothing that waits comes any more, nor what has to go now, even if nobody has read it.
    fn forget(&mut self) {
        self.waiting.clear();
        self.seen = f32::INFINITY;
    }

    /// What is shown goes for something that happens right now. If nobody can have read it yet, it is the first one to come afterwards.
    fn make_way(&mut self) {
        let Some(note) = self.shown.take_if(|note| !note.is_now) else {
            return;
        };
        self.left = 0.0;
        if self.seen * HASTE < note.lasts() {
            self.waiting.push_front(Note {
                patience: PATIENCE,
                ..note
            });
        }
    }
}

pub fn show_saving(
    time: Res<Time<Real>>,
    saving: Res<Saving>,
    board: Res<Board>,
    mut brush: Brush,
    mut before: Local<Option<Saving>>,
    mut left: Local<f32>,
) {
    if board.is_changed() {
        *before = None;
    }
    let last = before.replace(*saving);
    if last != Some(*saving) {
        let note = match (*saving, last) {
            (Saving::Busy, _) => Some((Symbol::Busy, key!("salvataggio-corso"), GOLD, f32::INFINITY)),
            (Saving::Idle, Some(Saving::Busy)) => Some((Symbol::Done, key!("salvataggio-fatto"), GOLD, SAVED)),
            (Saving::Failed(_), _) => Some((Symbol::Failed, key!("salvataggio-errore"), DANGER, NOT_SAVED)),
            // `ts_ui` asks about the conflict.
            (Saving::Idle | Saving::Conflict, _) => None,
        };
        *left = 0.0;
        if let Some((symbol, label, color, seconds)) = note {
            brush.image(board.saving_symbol, Some(symbol.area()));
            brush.tint(board.saving_symbol, color);
            brush.write(board.saving_text, text(label));
            brush.turn(board.saving_symbol, 0.0);
            *left = seconds;
        }
        brush.show(board.saving, *left > 0.0);
    }
    if *left > 0.0 {
        *left -= time.delta_secs();
        if *saving == Saving::Busy {
            brush.turn(board.saving_symbol, (time.elapsed_secs() * 4.0) % TAU);
        }
        if *left <= 0.0 {
            brush.show(board.saving, false);
        }
    }
}

#[cfg(test)]
impl Board {
    /// The words of the story
    pub fn story(&self) -> Entity {
        self.story.text
    }
}
