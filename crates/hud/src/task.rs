//! What is to be done now, in one line below the seeds: the task of the quest that the compass shows, and for whom.

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use ts_contracts::{Game, Options};
use ts_core::{PersonId, Progress, SEEDS};
use ts_i18n::key;

use crate::brush::Brush;
use crate::caps::say;
use crate::eye::place;
use crate::form::{Form, Shapes};
use crate::look::{GOLD, IVORY, NIGHT, Symbol, approach, blend, symbol, words};
use crate::lord::Rival;
use crate::vitals;

/// Seconds for which the line shines after something of it has been done.
const SHINES: f32 = 1.6;

#[derive(Resource)]
pub struct Line {
    plate: Entity,
    sign: Entity,
    words: Entity,
}

pub fn hang(commands: &mut Commands, root: Entity) {
    let looks = (
        BackgroundColor(NIGHT.with_alpha(0.80)),
        Visibility::Hidden,
        Pickable::IGNORE,
    );
    let plate = commands.spawn((Node::default(), looks, ChildOf(root))).id();
    let sign = commands.spawn((symbol(Symbol::Seed, 24.0, GOLD), ChildOf(plate))).id();
    let words = commands
        .spawn((words("", 16.0, IVORY), Node::default(), ChildOf(plate)))
        .id();
    commands.insert_resource(Line { plate, sign, words });
}

/// Below the seeds, or with fingers below life and seeds, and beside the compass. The first one is its corner, the second one that of what is
/// above it.
fn corners(form: Form) -> [Vec2; 2] {
    form.pick(
        [Vec2::new(28.0, 80.0), Vec2::new(182.0, 72.0)],
        [Vec2::new(vitals::CORNER, 86.0), vitals::END],
    )
}

pub fn arrange(form: Res<Form>, line: Res<Line>, mut shapes: Shapes) {
    let [corner, _] = corners(*form);
    shapes.node(
        line.plate,
        Node {
            position_type: PositionType::Absolute,
            left: px(corner.x),
            top: px(corner.y),
            padding: UiRect::new(px(9), px(14), px(form.pick(4.0, 3.0)), px(form.pick(4.0, 3.0))),
            border_radius: BorderRadius::all(px(10)),
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
    );
    shapes.symbol(line.sign, form.pick(24.0, 20.0));
    shapes.letters(line.words, form.pick(16.0, 15.0));
    shapes.node(
        line.words,
        Node {
            max_width: px(form.pick(330.0, 290.0)),
            ..default()
        },
    );
}

impl Line {
    /// Where it is, if it is there.
    pub fn place(&self, shown: &Shown, nodes: &Query<(&ComputedNode, &UiGlobalTransform)>) -> Option<Rect> {
        nodes.get(self.plate).ok().filter(|_| shown.is_there).map(place)
    }

    /// What is above it and this line, if it is there, from the upper left corner to here: nothing else may lie on them.
    pub fn room(&self, form: Form, shown: &Shown, nodes: &Query<(&ComputedNode, &UiGlobalTransform)>) -> Vec2 {
        let [_, above] = corners(form);
        self.place(shown, nodes).map_or(above, |line| above.max(line.max))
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
    is_there: bool,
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
    form: Res<Form>,
    rival: Res<Rival>,
    mut brush: Brush,
    mut shown: ResMut<Shown>,
) {
    let found = game.and_then(|game| Some((task(&game.0)?, game.0.hero)));
    let before = std::mem::replace(&mut shown.task, found.map(|(task, _)| task));
    // Whoever fights a lord knows what to do, and the bar of that one needs the room.
    shown.is_there = found.is_some() && rival.0.is_none();
    brush.show(line.plate, shown.is_there);
    let Some((task, hero)) = found else { return };
    if before != Some(task) || options.is_changed() || form.is_changed() || line.is_changed() {
        let values = [("fatti", task.count.into()), ("tutti", task.of.into())];
        brush.write(line.words, say(task.says, *form, &options.0, hero, &values));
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
