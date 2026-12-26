//! What can be chosen on a page: which item is lit, and how keys and pointer reach it. There is one row of items per page. The arrows go
//! through it, the pointer lights what it touches, Enter or a click chooses. Nothing can be chosen before it can be seen ([`Sight`]).
//!
//! Fingers have their own rules: `fingers.rs`.

use bevy::ecs::system::SystemParam;
use bevy::picking::cursor::{CursorIconPlugin, EntityCursor};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::window::SystemCursorIcon;
use ts_contracts::{Listening, Options, PlaySound, Sound};
use ts_core::Control;

use crate::curtain::{Cloth, Curtain};
use crate::fingers::Hand;
use crate::flow::{Action, Chosen, Page, Pages};
use crate::loading::Cover;
use crate::look::keyboard::is_pressed;
use crate::look::{approach, blend};
use crate::options::Change;
use crate::pages::{Glance, travel_where_the_map_is_clicked};
use crate::screen::Form;

/// Counted from 0 on every page, from the first one to the last. Whatever is only there sometimes keeps its number for itself, so that the
/// others keep theirs.
#[derive(Component, Clone, Copy, Debug)]
pub struct Item {
    pub index: usize,
    pub action: Action,
}

/// A smaller thing to click. The keys have another way to the same action.
#[derive(Component, Clone, Copy, Debug)]
#[require(EntityCursor = hand())]
pub struct Press(pub Action);

/// Colours of whatever changes with an item: at rest and lit.
#[derive(Component, Clone, Copy, Debug)]
pub struct Shine {
    pub item: usize,
    pub text: Option<[Color; 2]>,
    pub ground: Option<[Color; 2]>,
    pub edge: Option<[Color; 2]>,
}

impl Shine {
    pub fn text(item: usize, rest: Color, lit: Color) -> Self {
        Self {
            item,
            text: Some([rest, lit]),
            ground: None,
            edge: None,
        }
    }
}

/// How brightly each item of the page is lit.
#[derive(Resource, Debug, Default)]
pub struct Glow(Vec<f32>);

/// Whether the player sees the page on top and all of its items. Until then keys and clicks are not meant for this page but for what was
/// there before: the fight, or the last menu.
#[derive(SystemParam)]
pub struct Sight<'w, 's> {
    curtain: Res<'w, Curtain>,
    /// What lies above the pages when the picture gets dark, and while the game loads
    plates: Query<'w, 's, &'static BackgroundColor, Or<(With<Cloth>, With<Cover>)>>,
    items: Query<'w, 's, &'static InheritedVisibility, With<Item>>,
    glances: Query<'w, 's, &'static Glance>,
}

impl Sight<'_, '_> {
    pub fn is_clear(&self) -> bool {
        !self.curtain.is_closing()
            && self.plates.iter().all(|plate| plate.0.alpha() < DIM)
            && self.items.iter().all(|item| item.get())
            && self.glances.iter().all(Glance::is_over)
    }
}

/// Share of the light that may be missing on a page that can be read.
const DIM: f32 = 0.3;
/// Seconds until an item is lit.
const LIGHTS_UP: f32 = 0.11;
/// Seconds until a held key repeats, and from then on between two repetitions.
const HOLD: f32 = 0.38;
const REPEAT: f32 = 0.09;

pub fn hand() -> EntityCursor {
    EntityCursor::System(SystemCursorIcon::Pointer)
}

pub fn build(app: &mut App) {
    if !app.is_plugin_added::<CursorIconPlugin>() {
        app.add_plugins(CursorIconPlugin);
    }
    app.init_resource::<Glow>()
        .add_observer(light_what_the_pointer_touches)
        .add_observer(choose_what_is_clicked)
        .add_observer(travel_where_the_map_is_clicked);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Up,
    Down,
    Left,
    Right,
}

const WAYS: [(Way, [KeyCode; 2]); 4] = [
    (Way::Up, [KeyCode::ArrowUp, KeyCode::KeyW]),
    (Way::Down, [KeyCode::ArrowDown, KeyCode::KeyS]),
    (Way::Left, [KeyCode::ArrowLeft, KeyCode::KeyA]),
    (Way::Right, [KeyCode::ArrowRight, KeyCode::KeyD]),
];

/// The controls that can get another key stand in two columns of this height, one after the other.
pub const COLUMN: usize = 8;

/// On every page these do what they always do, whatever the player has them for during the game: so nobody can lock himself out, and what a page
/// says about its keys stays true.
const FIXED: [KeyCode; 7] = [
    KeyCode::Escape,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
];

/// The pages that have a key of their own. It opens them from the menu of the pause, too, and leads back from them.
const PANELS: [(Control, Page); 2] = [(Control::Scheda, Page::Sheet), (Control::Mappa, Page::Map)];

pub fn use_keys(
    keys: Res<ButtonInput<KeyCode>>,
    (options, listening): (Res<Options>, Res<Listening>),
    time: Res<Time<Real>>,
    sight: Sight,
    items: Query<&Item>,
    mut pages: ResMut<Pages>,
    mut held: Local<Option<f32>>,
    mut chosen: MessageWriter<Chosen>,
    mut sounds: MessageWriter<PlaySound>,
) {
    // A key that the player is asked for means nothing else.
    let Some(page) = pages.top().filter(|_| sight.is_clear() && listening.0.is_none()) else {
        // An arrow that is down now belongs to the hero, however long it is held.
        *held = None;
        return;
    };
    let lit = lit(&pages, items);
    let action = items
        .iter()
        .find(|item| Some(item.index) == lit)
        .map(|item| item.action);
    // The keys that the player has for the pause, for talking and for the panels count on a page, too, unless they are fixed there.
    let is_fixed = keys.any_just_pressed(FIXED);
    let is_own = |control| !is_fixed && is_pressed(&keys, &options.0, control);
    if keys.just_pressed(KeyCode::Escape) || page == Page::Pause && is_own(Control::Pausa) {
        chosen.write(Chosen(Action::Back));
        return;
    }
    // Whoever has begun to talk with a key of his own goes on with it.
    let talks = page == Page::Talk && is_own(Control::Azione);
    if talks || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
        // A page without items is only read.
        chosen.write(Chosen(action.unwrap_or(Action::Back)));
        return;
    }
    match PANELS.iter().find(|(control, _)| is_own(*control)) {
        Some((_, panel)) if *panel == page => {
            chosen.write(Chosen(Action::Back));
            return;
        }
        Some((_, panel)) if page == Page::Pause => {
            chosen.write(Chosen(Action::Open(*panel)));
            return;
        }
        _ => {}
    }
    let Some(way) = pushed(&keys, time.delta_secs(), &mut held) else {
        return;
    };
    match (action, way) {
        (Some(Action::Change(choice, _)), Way::Left) => {
            chosen.write(Chosen(Action::Change(choice, Change::Less)));
        }
        (Some(Action::Change(choice, _)), Way::Right) => {
            chosen.write(Chosen(Action::Change(choice, Change::More)));
        }
        _ => {
            let next = lit.and_then(|lit| match (action, way) {
                (Some(Action::Bind(_)), Way::Left | Way::Right) => across(lit, items, way == Way::Left),
                _ => beside(lit, items, matches!(way, Way::Up | Way::Left)),
            });
            if let Some(next) = next {
                pages.light(next);
                sounds.write(PlaySound {
                    sound: Sound::MenuMove,
                    at: None,
                });
            }
        }
    }
}

/// The item that is lit: the one with the number that the page remembers, or the next one if that is not there.
fn lit(pages: &Pages, items: Query<&Item>) -> Option<usize> {
    let numbers = || items.iter().map(|item| item.index);
    let next = numbers().filter(|index| *index >= pages.lit()).min();
    next.or_else(|| numbers().max())
}

/// The item before or after this one. After the last one comes the first. Nothing if there is no other.
fn beside(lit: usize, items: Query<&Item>, is_before: bool) -> Option<usize> {
    let numbers = || items.iter().map(|item| item.index).filter(|index| *index != lit);
    if is_before {
        numbers().filter(|index| *index < lit).max().or_else(|| numbers().max())
    } else {
        numbers().filter(|index| *index > lit).min().or_else(|| numbers().min())
    }
}

/// The control in the same line of the other column.
fn across(lit: usize, items: Query<&Item>, is_left: bool) -> Option<usize> {
    let wanted = if is_left {
        lit.checked_sub(COLUMN)?
    } else {
        lit + COLUMN
    };
    let mut controls = items.iter().filter(|item| matches!(item.action, Action::Bind(_)));
    controls.any(|item| item.index == wanted).then_some(wanted)
}

/// The direction of an arrow that has just gone down or is held long enough. `held` are the seconds since it moved the light last, if it
/// went down on a page.
fn pushed(keys: &ButtonInput<KeyCode>, delta: f32, held: &mut Option<f32>) -> Option<Way> {
    let find =
        |is_down: &dyn Fn([KeyCode; 2]) -> bool| WAYS.iter().find(|(_, keys)| is_down(*keys)).map(|(way, _)| *way);
    if let Some(way) = find(&|pair| keys.any_just_pressed(pair)) {
        *held = Some(REPEAT - HOLD);
        return Some(way);
    }
    let way = find(&|pair| keys.any_pressed(pair))?;
    let seconds = held.as_mut()?;
    *seconds += delta;
    if *seconds < REPEAT {
        return None;
    }
    *seconds = 0.0;
    Some(way)
}

/// Only when it moves: a pointer that rests somewhere does not disturb whoever uses the keys.
fn light_what_the_pointer_touches(
    moved: On<PointerMove>,
    (form, listening): (Res<Form>, Res<Listening>),
    items: Query<&Item>,
    mut pages: ResMut<Pages>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if !is_of_a_finger(&form, moved.pointer.id)
        // The control that waits for its key stays lit.
        && listening.0.is_none()
        && let Ok(item) = items.get(moved.entity)
        && item.index != pages.lit()
    {
        // The words may be lit already, in the place of others that are not there. From now on they are meant themselves.
        if lit(&pages, items) != Some(item.index) {
            sounds.write(PlaySound {
                sound: Sound::MenuMove,
                at: None,
            });
        }
        pages.light(item.index);
    }
}

/// Whether `fingers.rs` answers for this pointer. As long as the player uses fingers that is every one: a browser calls a pen a mouse.
pub fn is_of_a_finger(form: &Form, pointer: PointerId) -> bool {
    form.is_touch || pointer.is_touch()
}

fn choose_what_is_clicked(
    mut click: On<PointerClick>,
    form: Res<Form>,
    items: Query<&Item>,
    presses: Query<&Press>,
    sight: Sight,
    mut pages: ResMut<Pages>,
    mut chosen: MessageWriter<Chosen>,
) {
    if click.button != PointerButton::Primary || is_of_a_finger(&form, click.pointer.id) || !sight.is_clear() {
        return;
    }
    if let Ok(item) = items.get(click.entity) {
        pages.light(item.index);
        chosen.write(Chosen(item.action));
        click.propagate(false);
    } else if let Ok(press) = presses.get(click.entity) {
        chosen.write(Chosen(press.0));
        click.propagate(false);
    }
}

/// Lets the lit item light up and the others fade. Under fingers nothing is lit but what one of them touches right now, and the hero who can
/// be seen.
pub fn shine(
    time: Res<Time<Real>>,
    pages: Res<Pages>,
    (form, hand): (Res<Form>, Res<Hand>),
    items: Query<&Item>,
    mut glow: ResMut<Glow>,
    mut page: Local<Option<Page>>,
    fresh: Query<(), Added<Shine>>,
    mut shines: Query<(
        &Shine,
        Option<&mut TextColor>,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
    )>,
) {
    let is_new = *page != pages.top();
    if is_new {
        *page = pages.top();
        glow.0.clear();
    }
    let count = items.iter().map(|item| item.index + 1).max().unwrap_or(0);
    glow.0.resize(count, 0.0);
    let mut has_changed = !fresh.is_empty();
    let lit = if form.is_touch && *page != Some(Page::Heroes) {
        hand.pressed().and_then(|(_, item)| item)
    } else {
        lit(&pages, items)
    };
    for (index, share) in glow.0.iter_mut().enumerate() {
        let goal = if Some(index) == lit { 1.0 } else { 0.0 };
        if *share != goal {
            *share = approach(*share, goal, time.delta_secs(), LIGHTS_UP);
            has_changed = true;
        }
    }
    if !has_changed {
        return;
    }
    for (shine, text, image, ground, edge) in &mut shines {
        let share = glow.0.get(shine.item).copied().unwrap_or(0.0);
        let now = |[rest, lit]: [Color; 2]| blend(rest, lit, share);
        if let Some(color) = shine.text.map(now) {
            if let Some(mut text) = text {
                text.0 = color;
            }
            if let Some(mut image) = image {
                image.color = color;
            }
        }
        if let (Some(color), Some(mut ground)) = (shine.ground.map(now), ground) {
            ground.0 = color;
        }
        if let (Some(color), Some(mut edge)) = (shine.edge.map(now), edge) {
            *edge = BorderColor::all(color);
        }
    }
}
