//! What is to be done now, in one line below the seeds: the task of the quest that the compass shows, and for whom.

use bevy::prelude::*;
use ts_contracts::{Game, Options};
use ts_core::{PersonId, Progress, SEEDS};
use ts_i18n::key;

use crate::brush::Brush;
use crate::caps::say;
use crate::eye::size;
use crate::look::{GOLD, IVORY, NIGHT, Symbol, approach, blend, symbol, words};

/// Seconds for which the line shines after something of it has been done.
const SHINES: f32 = 1.6;

#[derive(Resource)]
pub struct Line {
    plate: Entity,
    sign: Entity,
    words: Entity,
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let plate = Node {
        position_type: PositionType::Absolute,
        left: px(LEFT),
        top: px(TOP),
        padding: UiRect::new(px(9), px(14), px(4), px(4)),
        border_radius: BorderRadius::all(px(10)),
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    };
    let looks = (
        BackgroundColor(NIGHT.with_alpha(0.80)),
        Visibility::Hidden,
        Pickable::IGNORE,
    );
    let plate = commands.spawn((plate, looks, ChildOf(root))).id();
    let sign = commands.spawn((symbol(Symbol::Seed, 24.0, GOLD), ChildOf(plate))).id();
    let narrow = Node {
        max_width: px(WIDTH),
        ..default()
    };
    let words = commands.spawn((words("", 16.0, IVORY), narrow, ChildOf(plate))).id();
    commands.insert_resource(Line { plate, sign, words });
}

/// Below the seeds, which end here, and beside the compass.
const LEFT: f32 = 28.0;
const TOP: f32 = 80.0;
const SEEDS_END: Vec2 = Vec2::new(182.0, 72.0);
const WIDTH: f32 = 330.0;

impl Line {
    /// The seeds and this line, if it is there, from the upper left corner to here: nothing else may lie on them.
    pub fn room(&self, shown: &Shown, nodes: &Query<&ComputedNode>) -> Vec2 {
        let node = nodes.get(self.plate).ok().filter(|_| shown.task.is_some());
        node.map_or(SEEDS_END, |node| SEEDS_END.max(Vec2::new(LEFT, TOP) + size(node)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Task {
    quest: &'static str,
    step: usize,
    /// How much of it is done
    count: u32,
    of: u32,
    /// Name of its text
    says: &'static str,
    /// Whom the hero does it for
    giver: PersonId,
}

/// What the compass leads to, as the sheet of the hero says it. Nothing when everything has been done.
fn task(game: &Progress) -> Option<Task> {
    if let Some(open) = ts_quests::followed(game) {
        return Some(Task {
            quest: open.quest.name,
            step: open.task,
            count: open.count,
            of: open.of,
            says: open.says(),
            giver: open.quest.giver,
        });
    }
    let seeds = game.seed_count();
    let (step, says) = if seeds < SEEDS {
        (0, key!("incarico-semi-trova"))
    } else {
        (1, key!("incarico-semi-pianta"))
    };
    (!game.is_won).then(|| Task {
        quest: ts_quests::SEEDS,
        step,
        count: seeds.into(),
        of: SEEDS.into(),
        says: says.name(),
        giver: PersonId::Mirta,
    })
}

/// The picture of somebody of the village.
fn sign(person: PersonId) -> Symbol {
    person.hero().map_or(Symbol::Seed, Symbol::Hero)
}

/// What the line showed last.
#[derive(Resource, Default)]
pub struct Shown {
    task: Option<Task>,
    /// From 1 to 0 after it has gone on
    shine: f32,
}

pub fn build(app: &mut App) {
    app.init_resource::<Shown>();
}

/// Another game begins or goes on. What was done in it before is nothing new.
pub fn forget(mut shown: ResMut<Shown>) {
    *shown = Shown::default();
}

pub fn show(
    time: Res<Time>,
    line: Res<Line>,
    game: Option<Res<Game>>,
    options: Res<Options>,
    mut brush: Brush,
    mut shown: ResMut<Shown>,
) {
    let task = game.and_then(|game| task(&game.0));
    let before = std::mem::replace(&mut shown.task, task);
    brush.show(line.plate, task.is_some());
    let Some(task) = task else { return };
    if before != Some(task) || options.is_changed() {
        let values = [("fatti", task.count.into()), ("tutti", task.of.into())];
        brush.write(line.words, say(task.says, &options.0, &values));
        brush.image(line.sign, Some(sign(task.giver).area()));
    }
    let has_gone_on = before
        .is_some_and(|before| before.quest == task.quest && (before.step, before.count) < (task.step, task.count));
    shown.shine = if has_gone_on {
        1.0
    } else {
        approach(shown.shine, 0.0, time.delta_secs(), SHINES)
    };
    brush.letters(line.words, blend(IVORY, GOLD, shown.shine));
}

#[cfg(test)]
impl Line {
    /// The whole, and its words.
    pub fn parts(&self) -> (Entity, Entity) {
        (self.plate, self.words)
    }
}
