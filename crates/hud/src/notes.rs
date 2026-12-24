//! What comes and goes: lines of story and names of places in the upper middle, one after the other, and how saving went.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_contracts::{Banner, Game, Hero, Realm, Saving};
use ts_i18n::{Key, fill, key, names, text};

use crate::brush::Brush;
use crate::look::{DANGER, GOLD, IVORY, MIST, NIGHT, Symbol, approach, rim, strong, symbol, words};

/// Seconds to come and to go.
const COMES: f32 = 0.3;
const GOES: f32 = 0.5;
/// Seconds that every note stays, and more for every letter.
const STAYS: f32 = 1.9;
const PER_LETTER: f32 = 0.038;
/// Seconds that the result of saving stays.
const SAVED: f32 = 2.2;
const NOT_SAVED: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
struct Note {
    /// Small words above it
    above: Option<Key>,
    text: Cow<'static, str>,
}

/// Notes that are waiting, and the one that is shown.
#[derive(Resource, Default)]
pub struct Notes {
    waiting: VecDeque<Note>,
    /// How many seconds it is still there
    left: f32,
    /// How clearly it is seen
    share: f32,
    /// Bit `n` is set once the hero has been at the landmark `n` in this game.
    visited: u64,
}

#[derive(Resource)]
pub struct Board {
    plate: Entity,
    above: Entity,
    text: Entity,
    saving: Entity,
    saving_symbol: Entity,
    saving_text: Entity,
}

pub fn build(app: &mut App) {
    app.init_resource::<Notes>();
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let place = Node {
        position_type: PositionType::Absolute,
        top: px(162),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let place = commands.spawn((place, Pickable::IGNORE, ChildOf(root))).id();
    let plate = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        min_width: px(560),
        padding: UiRect::axes(px(90), px(10)),
        ..default()
    };
    let faded = LinearGradient::to_right(vec![
        ColorStop::new(NIGHT.with_alpha(0.0), percent(0)),
        ColorStop::new(NIGHT.with_alpha(0.88), percent(25)),
        ColorStop::new(NIGHT.with_alpha(0.88), percent(75)),
        ColorStop::new(NIGHT.with_alpha(0.0), percent(100)),
    ]);
    let plate = commands
        .spawn((
            plate,
            BackgroundGradient::from(faded),
            UiTransform::IDENTITY,
            Pickable::IGNORE,
            ChildOf(place),
        ))
        .id();
    let above = commands.spawn((words("", 16.0, MIST), ChildOf(plate))).id();
    let narrow = Node {
        max_width: px(800),
        ..default()
    };
    let text = commands
        .spawn((
            strong("", 27.0, IVORY),
            TextLayout::justify(Justify::Center),
            rim(),
            narrow,
            ChildOf(plate),
        ))
        .id();

    let saving = Node {
        position_type: PositionType::Absolute,
        top: px(24),
        right: px(28),
        padding: UiRect::axes(px(14), px(7)),
        border_radius: BorderRadius::all(px(10)),
        align_items: AlignItems::Center,
        column_gap: px(10),
        ..default()
    };
    let saving = commands
        .spawn((
            saving,
            BackgroundColor(NIGHT.with_alpha(0.86)),
            // It belongs to the pause and to the menu as well, and lies above them.
            GlobalZIndex(60),
            Pickable::IGNORE,
        ))
        .id();
    let saving_symbol = commands
        .spawn((symbol(Symbol::Busy, 22.0, GOLD), UiTransform::IDENTITY, ChildOf(saving)))
        .id();
    let saving_text = commands.spawn((words("", 16.0, IVORY), ChildOf(saving))).id();
    commands.insert_resource(Board {
        plate,
        above,
        text,
        saving,
        saving_symbol,
        saving_text,
    });
}

/// Another game begins or goes on.
pub fn forget(mut notes: ResMut<Notes>, mut banners: ResMut<Messages<Banner>>) {
    *notes = Notes::default();
    banners.clear();
}

/// The hero sees a part of the forest for the first time.
pub fn discover(realm: Option<Res<Realm>>, heroes: Query<&Transform, With<Hero>>, mut notes: ResMut<Notes>) {
    let (Some(realm), Some(hero)) = (realm, heroes.iter().next()) else {
        return;
    };
    for (index, landmark) in realm.places.landmarks.iter().enumerate().take(64) {
        let bit = 1 << index;
        let is_here = (hero.translation - landmark.center).with_y(0.0).length_squared() < landmark.radius.powi(2);
        if is_here && notes.visited & bit == 0 {
            notes.visited |= bit;
            let Some(name) = Key::find(landmark.name) else {
                warn!("no text {}", landmark.name);
                continue;
            };
            notes.waiting.push_back(Note {
                above: Some(key!("scoperta")),
                text: text(name),
            });
        }
    }
}

pub fn show_banners(
    time: Res<Time>,
    board: Res<Board>,
    game: Option<Res<Game>>,
    mut banners: MessageReader<Banner>,
    mut notes: ResMut<Notes>,
    mut brush: Brush,
    mut gradients: Query<&mut BackgroundGradient>,
    mut is_fresh: Local<bool>,
) {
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
        ];
        let note = Note {
            above: None,
            text: fill(key, &values).into(),
        };
        if notes.waiting.back() != Some(&note) {
            notes.waiting.push_back(note);
        }
    }
    let delta = time.delta_secs();
    if notes.left <= 0.0 && notes.share <= 0.0 {
        let Some(note) = notes.waiting.pop_front() else {
            // After loading the specimen is still there.
            if !std::mem::replace(&mut *is_fresh, true) {
                brush.show(board.plate, false);
            }
            return;
        };
        notes.left = STAYS + PER_LETTER * note.text.chars().count() as f32;
        brush.write(board.above, note.above.map(text).unwrap_or_default());
        brush.write(board.text, note.text);
        *is_fresh = true;
    }
    let goal = if notes.left > 0.0 { 1.0 } else { 0.0 };
    // It stays shorter if others are waiting.
    let haste = if notes.waiting.is_empty() { 1.0 } else { 1.6 };
    if notes.share >= 1.0 || goal == 0.0 {
        notes.left -= delta * haste;
    }
    let share = approach(notes.share, goal, delta, if goal > 0.0 { COMES } else { GOES });
    if share == notes.share {
        return;
    }
    notes.share = share;
    brush.show(board.plate, share > 0.0);
    brush.letters(board.text, IVORY.with_alpha(share));
    brush.letters(board.above, GOLD.with_alpha(share));
    brush.shift(board.plate, 0.0, -14.0 * (1.0 - share).powi(2));
    if let Ok(mut gradient) = gradients.get_mut(board.plate)
        && let Some(Gradient::Linear(gradient)) = gradient.0.first_mut()
    {
        for stop in gradient.stops.iter_mut().skip(1).take(2) {
            stop.color.set_alpha(0.88 * share);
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
    let last = before.replace(*saving);
    if last != Some(*saving) {
        let note = match (*saving, last) {
            (Saving::Busy, _) => Some((Symbol::Busy, key!("salvataggio-corso"), GOLD, f32::INFINITY)),
            (Saving::Idle, Some(Saving::Busy)) => Some((Symbol::Done, key!("salvataggio-fatto"), GOLD, SAVED)),
            (Saving::Failed, _) => Some((Symbol::Failed, key!("salvataggio-errore"), DANGER, NOT_SAVED)),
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
