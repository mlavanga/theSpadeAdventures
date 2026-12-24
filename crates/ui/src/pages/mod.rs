//! What every page shows. A page is drawn anew when it comes on top or when something on it has changed, never per frame.

mod heroes;
mod lists;
mod menus;
mod motion;
mod options;
mod questions;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{Game, Options, Phase, SaveTrouble, SavedGame};
use ts_core::{Difficulty, Progress, SEEDS};
use ts_i18n::{Key, fill, key, names, text};

use crate::flow::{Action, Candidate, Page, Pages};
use crate::items::{Item, Press, Shine, hand};
use crate::look::{self, DANGER, Dark, GOLD, IVORY, MIST, NIGHT, Symbol, cap, keys, rim, strong, symbol, words};
use crate::options::{Wish, difficulty};
use crate::screen::FullScreen;

pub use lists::effect;
use motion::Slide;
pub use motion::play;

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
    full_screen: FullScreen<'w, 's>,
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

    /// Whether something else than the player has changed what the page shows.
    fn differ(&self, page: Option<Page>, is_full: &mut bool) -> bool {
        match page {
            Some(Page::Menu | Page::Replace) => self.saved.is_changed() || self.trouble.is_changed(),
            Some(Page::Pause) => self.trouble.is_changed(),
            Some(Page::Conflict) => self.saved.is_changed(),
            Some(Page::Options) => {
                std::mem::replace(is_full, self.full_screen.is_on()) != *is_full || self.saved.is_changed()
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
    mut is_full: Local<bool>,
    sheets: Query<Entity, With<Sheet>>,
) {
    let page = pages.top();
    let is_new = *shown != page;
    let has_changed = facts.differ(page, &mut is_full);
    if !(is_new || has_changed || pages.is_stale) {
        return;
    }
    pages.is_stale = false;
    *shown = page;
    for sheet in &sheets {
        commands.entity(sheet).despawn();
    }
    let Some(page) = page else { return };
    let mut sheet = commands.spawn((Sheet, full(), GlobalZIndex(50), Pickable::IGNORE));
    sheet.with_children(|sheet| {
        let slide = || Slide(if is_new { 1.0 } else { 0.0 });
        match page {
            Page::Title => menus::title(sheet),
            Page::Menu => menus::menu(sheet, slide(), &facts),
            Page::Pause => menus::pause(sheet, slide(), &facts),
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
    parent.spawn((
        Item { index, action },
        hand(),
        Shine {
            item: index,
            text: None,
            ground: Some([GOLD.with_alpha(0.0), GOLD.with_alpha(0.10)]),
            edge: Some([GOLD.with_alpha(0.0), GOLD]),
        },
        Node {
            width: px(390),
            height: px(50),
            padding: UiRect::horizontal(px(20)),
            border: UiRect::left(px(4)),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        children![(
            strong(text(label), 26.0, IVORY),
            Shine::text(index, IVORY.with_alpha(0.74), GOLD),
            rim(),
        )],
    ));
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
            hints.spawn((
                row(10.0),
                Pickable::IGNORE,
                children![cap(keys::ENTER, 14.0), (words(text(label), 16.0, MIST), rim()),],
            ));
        }
        // For the pointer this is the way back.
        if let Some(label) = back {
            hints.spawn((
                Press(Action::Back),
                row(10.0),
                children![cap(keys::ESCAPE, 14.0), (words(text(label), 16.0, MIST), rim()),],
            ));
        }
    });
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
