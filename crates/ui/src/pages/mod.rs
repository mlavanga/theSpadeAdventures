//! What every page shows. A page is drawn anew when it comes on top or when something on it has changed, never per frame.

mod character;
mod heroes;
mod lists;
pub mod map;
mod menus;
mod motion;
mod options;
mod questions;
mod talk;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::{EntityCommands, SystemParam};
use bevy::prelude::*;
use ts_contracts::{Energy, Game, Hero, Life, Options, Phase, SaveTrouble, SavedGame, Speech, Talk};
use ts_core::{Control, Difficulty, PersonId, Progress, SEEDS, Settings};
use ts_i18n::{Key, Value, fill, key, names, text};

use crate::flow::{Action, Candidate, Page, Pages};
use crate::items::{Item, Press, Shine, hand};
use crate::look::{self, DANGER, Dark, GOLD, IVORY, MIST, NIGHT, Symbol, cap, keys, rim, strong, symbol, words};
use crate::options::{Wish, difficulty};
use crate::screen::FullScreen;

pub use lists::effect;
pub use map::travel_where_the_map_is_clicked;
use motion::Slide;
pub use motion::{Glance, play};

type Parent<'w> = ChildSpawnerCommands<'w>;

/// Everything that pages show.
#[derive(SystemParam)]
pub struct Facts<'w, 's> {
    saved: Res<'w, SavedGame>,
    trouble: Res<'w, SaveTrouble>,
    wish: Res<'w, Wish>,
    game: Option<Res<'w, Game>>,
    phase: Option<Res<'w, State<Phase>>>,
    options: Res<'w, Options>,
    candidate: Res<'w, Candidate>,
    talk: Res<'w, Talk>,
    hero: Query<'w, 's, (&'static Life, &'static Energy), With<Hero>>,
    full_screen: FullScreen<'w, 's>,
    land: map::Land<'w, 's>,
}

/// What was on the page last, where nobody says when it changes.
#[derive(Default)]
pub struct Seen {
    is_full: bool,
    speech: Option<Speech>,
}

impl Facts<'_, '_> {
    /// The running game.
    fn running(&self) -> Option<&Progress> {
        self.phase.as_ref()?;
        self.game.as_ref().map(|game| &game.0)
    }

    /// The game that *Continua* brings.
    fn to_continue(&self) -> Option<Progress> {
        self.wish.granted(&self.saved)
    }

    /// Not if a newer version of the game has written what is there. Then no page may promise it.
    fn can_save(&self) -> bool {
        *self.trouble != SaveTrouble::TooNew
    }

    fn difficulty(&self) -> Difficulty {
        difficulty(self.running(), self.to_continue().as_ref(), &self.options.0)
    }

    /// Life and energy of the hero, now and at most.
    fn vigour(&self, game: &Progress) -> [[f32; 2]; 2] {
        if let Some((life, energy)) = self.hero.iter().next() {
            return [[life.now, life.full], [energy.now, energy.full]];
        }
        let full = [ts_rules::life_of(game), ts_rules::energy_of(game)];
        [[game.life * full[0], full[0]], [game.energy * full[1], full[1]]]
    }

    /// Whether something else than the player has changed what the page shows.
    fn differ(&self, page: Option<Page>, seen: &mut Seen) -> bool {
        match page {
            Some(Page::Menu | Page::Replace) => self.saved.is_changed() || self.trouble.is_changed(),
            Some(Page::Pause) => self.trouble.is_changed(),
            Some(Page::Conflict) => self.saved.is_changed(),
            Some(Page::Map) => self.land.is_new(),
            Some(Page::Sheet) => self.game.as_ref().is_some_and(|game| game.is_changed()),
            Some(Page::Talk) => {
                let is_new = seen.speech != self.talk.0;
                if is_new {
                    seen.speech.clone_from(&self.talk.0);
                }
                is_new
            }
            Some(Page::Options) => {
                let is_full = self.full_screen.is_on();
                std::mem::replace(&mut seen.is_full, is_full) != is_full || self.saved.is_changed()
            }
            _ => false,
        }
    }
}

#[derive(Component)]
pub struct Sheet;

pub fn show(
    mut commands: Commands,
    mut pages: ResMut<Pages>,
    facts: Facts,
    mut shown: Local<Option<Page>>,
    mut seen: Local<Seen>,
    sheets: Query<Entity, With<Sheet>>,
) {
    let page = pages.top();
    let is_new = *shown != page;
    let has_changed = facts.differ(page, &mut seen);
    if !(is_new || has_changed || pages.is_stale) {
        return;
    }
    pages.is_stale = false;
    *shown = page;
    for sheet in &sheets {
        commands.entity(sheet).despawn();
    }
    let Some(page) = page else { return };
    match page {
        // Somebody goes on. The answer to what he said before says nothing about this.
        Page::Talk if has_changed => pages.light(0),
        // Whoever presses Enter to get on with the game changes nothing, unless the compass shows nothing at all.
        Page::Sheet if is_new => pages.light(character::followed(&facts)),
        _ => {}
    }
    // For the way back from pages that open over the game as well as over the menu of the pause
    let back = if pages.is_over_another() {
        key!("aiuto-indietro")
    } else {
        key!("aiuto-riprendi")
    };
    let mut sheet = commands.spawn((Sheet, full(), GlobalZIndex(50), Pickable::IGNORE));
    sheet.with_children(|sheet| {
        let slide = || Slide::new(is_new);
        match page {
            Page::Title => menus::title(sheet),
            Page::Menu => menus::menu(sheet, slide(), &facts),
            Page::Pause => menus::pause(sheet, slide(), &facts),
            Page::Sheet => character::character(sheet, slide(), &facts, back),
            Page::Map => map::map(sheet, slide(), &facts, back),
            Page::Talk => talk::talk(sheet, slide(), &facts),
            Page::Heroes => heroes::heroes(sheet, slide(), &facts),
            Page::Trial => heroes::trial(sheet, slide(), &facts),
            Page::Options => options::options(sheet, slide(), &facts),
            Page::Powers => lists::powers(sheet, slide(), &facts),
            Page::Controls => lists::controls(sheet, slide()),
            Page::Credits => lists::credits(sheet, slide()),
            Page::Replace => questions::replace(sheet, &facts),
            Page::Conflict => questions::conflict(sheet, &facts),
            Page::Fallen => questions::fallen(sheet, &facts),
            Page::Won => questions::won(sheet, &facts),
        }
    });
}

fn full() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}

fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

/// The place of a page that covers the whole forest.
fn page() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(60),
        right: px(60),
        top: px(0),
        // The hints stay free.
        bottom: px(64),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..column(4.0)
    }
}

/// Darkens the whole forest evenly.
fn shade(sheet: &mut Parent, alpha: f32) {
    sheet.spawn((full(), BackgroundColor(NIGHT.with_alpha(alpha)), Pickable::IGNORE));
}

/// Darkens one side of the screen up to this share of its width and leaves the forest free on the other one.
fn side_shade(sheet: &mut Parent, side: Dark, alpha: f32, width: f32) {
    let place = Node {
        width: percent(width),
        right: if side == Dark::Right { px(0) } else { auto() },
        ..full()
    };
    sheet.spawn((place, look::dark(side, alpha), Pickable::IGNORE));
}

/// A dark plate that text can be read on.
fn plate(node: Node) -> impl Bundle {
    (
        Node {
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(12)),
            ..node
        },
        BackgroundColor(NIGHT.with_alpha(0.94)),
        BorderColor::all(GOLD.with_alpha(0.22)),
        Pickable::IGNORE,
    )
}

/// The name of a page above a golden line.
fn heading(parent: &mut Parent, title: Key) {
    parent.spawn((strong(text(title), 40.0, IVORY), rim()));
    parent.spawn(line(72.0));
}

fn line(width: f32) -> impl Bundle {
    (
        Node {
            width: px(width),
            height: px(3),
            margin: UiRect::vertical(px(8)),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        BackgroundColor(GOLD),
        Pickable::IGNORE,
    )
}

/// One of the choices of a menu, large and below each other.
fn entry(parent: &mut Parent, index: usize, label: Key, action: Action) {
    let node = Node {
        width: px(390),
        height: px(50),
        padding: UiRect::horizontal(px(20)),
        ..default()
    };
    parent
        .spawn(choice(index, action, node))
        .with_child((label_of(index, text(label), 26.0), rim()));
}

/// Something in a list that can be chosen: a golden edge on its left when it is lit.
fn choice(index: usize, action: Action, node: Node) -> impl Bundle {
    (
        Item { index, action },
        hand(),
        Shine {
            item: index,
            text: None,
            ground: Some([GOLD.with_alpha(0.0), GOLD.with_alpha(0.10)]),
            edge: Some([GOLD.with_alpha(0.0), GOLD]),
        },
        Node {
            border: UiRect::left(px(4)),
            align_items: AlignItems::Center,
            ..node
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    )
}

/// The words of a choice.
fn label_of(index: usize, label: impl Into<String>, size: f32) -> impl Bundle {
    (
        strong(label, size, IVORY),
        Shine::text(index, IVORY.with_alpha(0.74), GOLD),
    )
}

/// A button with a frame, for questions.
fn button(parent: &mut Parent, index: usize, label: Key, action: Action) {
    parent.spawn((
        Item { index, action },
        hand(),
        Shine {
            item: index,
            text: None,
            ground: Some([NIGHT.with_alpha(0.72), Color::srgb(0.25, 0.20, 0.09)]),
            edge: Some([IVORY.with_alpha(0.28), GOLD]),
        },
        Node {
            min_width: px(230),
            height: px(54),
            padding: UiRect::horizontal(px(26)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(9)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(NIGHT),
        BorderColor::all(IVORY),
        children![(
            strong(text(label), 21.0, IVORY),
            Shine::text(index, IVORY.with_alpha(0.85), GOLD),
        )],
    ));
}

/// What the keys do on this page, at its lower edge.
fn hints(sheet: &mut Parent, choose: Option<Key>, back: Option<Key>) {
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(64),
        bottom: px(24),
        ..row(30.0)
    };
    sheet.spawn((place, Pickable::IGNORE)).with_children(|hints| {
        if let Some(label) = choose {
            hints.spawn(way_on(label));
        }
        if let Some(label) = back {
            hints.spawn(way_back(label));
        }
    });
}

/// The key that chooses and what that means here.
fn way_on(label: Key) -> impl Bundle {
    (
        row(10.0),
        Pickable::IGNORE,
        children![cap(keys::ENTER, 14.0), (words(text(label), 16.0, MIST), rim()),],
    )
}

/// The key that leads back and what that means here. For the pointer this is the way back itself.
fn way_back(label: Key) -> impl Bundle {
    (
        Press(Action::Back),
        row(10.0),
        children![cap(keys::ESCAPE, 14.0), (words(text(label), 16.0, MIST), rim()),],
    )
}

/// Somebody's name and, smaller, what he is. Both stand on the same line.
fn named(parent: &mut Parent, [name, role]: [Key; 2], [large, small]: [f32; 2], color: Color) {
    let line = Node {
        align_items: AlignItems::FlexEnd,
        ..row(6.0 + 0.18 * large)
    };
    // Below the line there is less room under small letters than under large ones.
    let lifted = Node {
        margin: UiRect::bottom(px(DESCENT * (large - small))),
        ..default()
    };
    parent.spawn((
        line,
        Pickable::IGNORE,
        children![
            strong(text(name), large, GOLD),
            (words(text(role), small, color), lifted)
        ],
    ));
}

/// Room below the line that letters stand on, as a share of their size.
const DESCENT: f32 = 0.33;

/// A bar with its name before it and its value behind it. `room` are the widths of both; the bar takes what is left.
fn bar(plate: &mut Parent, title: Key, color: Color, share: f32, value: impl Into<String>, room: [f32; 2]) {
    let wide = |width: f32| Node {
        width: px(width),
        flex_shrink: 0.0,
        ..default()
    };
    let round = |width: Val| Node {
        width,
        height: px(8),
        border_radius: BorderRadius::all(px(4)),
        ..default()
    };
    let whole = Node {
        flex_grow: 1.0,
        ..round(auto())
    };
    let full = round(percent(100.0 * share.clamp(0.0, 1.0)));
    plate.spawn((
        row(12.0),
        Pickable::IGNORE,
        children![
            (words(text(title), 16.0, IVORY), wide(room[0])),
            (
                whole,
                BackgroundColor(IVORY.with_alpha(0.12)),
                Pickable::IGNORE,
                children![(full, BackgroundColor(color), Pickable::IGNORE)]
            ),
            (strong(value, 16.0, IVORY), wide(room[1])),
        ],
    ));
}

/// The title of a part of a plate.
fn caption(title: Key) -> impl Bundle {
    (
        strong(text(title), 17.0, GOLD),
        Node {
            margin: UiRect::top(px(7)),
            ..default()
        },
    )
}

/// A weapon or a superpower: its picture, its name, what is written on its key, and what it does.
fn skill<'a>(
    plate: &'a mut Parent,
    sign: Symbol,
    name: Key,
    on_key: Option<String>,
    about: impl Into<String>,
) -> EntityCommands<'a> {
    let node = Node {
        padding: UiRect::vertical(px(3)),
        ..row(12.0)
    };
    let mut skill = plate.spawn((node, Pickable::IGNORE));
    skill.with_children(|skill| {
        skill.spawn(symbol(sign, 36.0, GOLD));
        let texts = Node {
            flex_shrink: 1.0,
            ..column(0.0)
        };
        skill.spawn((texts, Pickable::IGNORE)).with_children(|texts| {
            texts.spawn((row(10.0), Pickable::IGNORE)).with_children(|head| {
                head.spawn(strong(text(name), 19.0, IVORY));
                if let Some(label) = on_key {
                    head.spawn((look::blank_cap(11.0), children![strong(label, 11.0, IVORY)]));
                }
            });
            texts.spawn(words(about, 15.5, MIST));
        });
    });
    skill
}

/// The picture of somebody of the village.
fn sign(person: PersonId) -> Symbol {
    person.hero().map_or(Symbol::Seed, Symbol::Hero)
}

/// A text of the village: it may call the hero by name and name the keys that the player uses. `name` comes from data.
fn say(name: &str, game: Option<&Progress>, settings: &Settings, more: &[(&'static str, Value)]) -> String {
    let Some(key) = Key::find(name) else {
        warn!("no text {name}");
        return name.into();
    };
    let hero = game.map(|game| ("nome", text(names::hero(game.hero)).into()));
    let caps = Control::ALL
        .iter()
        .map(|control| (control.key(), look::keyboard::label(settings, *control).into()));
    let values: Vec<_> = hero.into_iter().chain(caps).chain(more.iter().cloned()).collect();
    fill(key, &values)
}

/// Who plays, how far the game has come and how long it has taken, and what has to be known about it.
fn summary(parent: &mut Parent, title: Key, progress: &Progress, note: Option<Key>) {
    let minutes = (progress.seconds_played / 60.0) as u32;
    let lines = [
        fill(key!("partita-livello"), &[("livello", progress.level.into())]),
        fill(
            key!("partita-semi"),
            &[("semi", progress.seed_count().into()), ("tutti", SEEDS.into())],
        ),
        fill(key!("partita-nemici"), &[("nemici", progress.enemies_defeated.into())]),
        fill(
            key!("partita-difficolta"),
            &[("difficolta", text(names::difficulty(progress.difficulty)).into())],
        ),
        fill(
            key!("partita-tempo"),
            &[("ore", (minutes / 60).into()), ("minuti", (minutes % 60).into())],
        ),
    ];
    let who = [names::hero(progress.hero), names::hero_role(progress.hero)].map(text);
    let [name, role] = who;
    let who = fill(key!("partita-eroe"), &[("nome", name.into()), ("ruolo", role.into())]);
    parent
        .spawn(plate(Node {
            padding: UiRect::axes(px(26), px(20)),
            ..column(5.0)
        }))
        .with_children(|plate| {
            plate.spawn(strong(text(title), 16.0, GOLD));
            plate.spawn((
                Node {
                    margin: UiRect::vertical(px(6)),
                    ..row(14.0)
                },
                Pickable::IGNORE,
                children![
                    symbol(Symbol::Hero(progress.hero), 42.0, IVORY),
                    strong(who, 21.0, IVORY)
                ],
            ));
            for line in lines {
                plate.spawn(words(line, 17.0, MIST));
            }
            if let Some(note) = note {
                plate.spawn((words(text(note), 16.0, IVORY), note_width(6.0)));
            }
        });
}

fn note_width(above: f32) -> Node {
    Node {
        max_width: px(430),
        margin: UiRect::top(px(above)),
        ..default()
    }
}

/// What is wrong, and what the player can do.
fn warning(parent: &mut Parent, title: Key, about: Key) {
    parent
        .spawn(plate(Node {
            padding: UiRect::axes(px(26), px(20)),
            ..column(5.0)
        }))
        .with_children(|plate| {
            plate.spawn((
                row(12.0),
                Pickable::IGNORE,
                children![symbol(Symbol::Failed, 30.0, DANGER), strong(text(title), 21.0, IVORY)],
            ));
            plate.spawn((words(text(about), 17.0, MIST), note_width(4.0)));
        });
}
