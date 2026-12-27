//! The lord of a zone, as long as the hero fights him: his name and his life at the top in the middle, as wide as nobody else's, with a mark
//! where he changes the way he fights.
//!
//! What stands there otherwise gives way to him: the compass, the bar of whoever the hero aims at, the journey and the task.

use bevy::prelude::*;
use ts_contracts::{BossFight, Enemy, Life};
use ts_i18n::{names, text};

use crate::brush::Brush;
use crate::form::{Form, Shapes};
use crate::look::{Dark, IVORY, LIFE, NIGHT, approach, dark, rim, strong};
use crate::vitals::{BEHIND, GHOST, bar};

/// So many times a lord changes at most.
const MARKS: usize = 2;
const MARK: f32 = 3.0;
/// Seconds in which his bar fills when he stands up, and until the light bar behind it follows after a blow. One takes only a few hundredths of
/// his life, so what a whole series of them took is seen at once.
const COMES: f32 = 0.7;
const WAITS: f32 = 0.6;

/// Whom the hero fights, if that is a lord with life left. The rest of the display asks for him here.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rival(pub Option<Entity>);

#[derive(Resource)]
pub struct Plate {
    ground: Entity,
    name: Entity,
    track: Entity,
    ghost: Entity,
    life: Entity,
    marks: [Entity; MARKS],
}

impl Plate {
    pub fn ground(&self) -> Entity {
        self.ground
    }
}

/// `place` is that of the compass, which is gone as long as he is there.
pub fn hang(commands: &mut Commands, place: Entity) {
    let ground = (Node::default(), dark(Dark::Middle, 0.88), Pickable::IGNORE);
    let ground = commands.spawn((ground, ChildOf(place))).id();
    // From below, so that the name comes last and the engine draws the rest at once.
    let (track, [ghost, life]) = bar(commands, ground, [BEHIND, LIFE]);
    let marks = std::array::from_fn(|_| {
        let looks = (mark(1.0), BackgroundColor(NIGHT.with_alpha(0.9)), Pickable::IGNORE);
        commands.spawn((looks, ChildOf(track))).id()
    });
    let name = commands.spawn((strong("", 21.0, IVORY), rim(), ChildOf(ground))).id();
    commands.init_resource::<Rival>();
    commands.insert_resource(Plate {
        ground,
        name,
        track,
        ghost,
        life,
        marks,
    });
}

/// A gap in the bar at this share of it.
fn mark(share: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: percent(100.0 * share),
        margin: UiRect::left(px(-0.5 * MARK)),
        width: px(MARK),
        height: percent(100),
        ..default()
    }
}

/// Above the notes, which stand at 162 with keys and go down to 132 with fingers.
pub fn arrange(form: Res<Form>, plate: Res<Plate>, mut shapes: Shapes) {
    // On a small phone the bars of the hero end 174 to the left of the middle.
    let width = form.pick(600.0, 312.0);
    let beside = form.pick(60.0, 14.0);
    shapes.node(
        plate.ground,
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: percent(50),
            margin: UiRect::left(px(-0.5 * width - beside)),
            padding: UiRect::axes(px(beside), px(form.pick(5.0, 3.0))),
            flex_direction: FlexDirection::ColumnReverse,
            align_items: AlignItems::Center,
            row_gap: px(form.pick(4.0, 2.0)),
            ..default()
        },
    );
    shapes.letters(plate.name, form.pick(21.0, 20.0));
    shapes.node(
        plate.track,
        Node {
            width: px(width),
            height: px(form.pick(14.0, 12.0)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(3)),
            overflow: Overflow::clip(),
            ..default()
        },
    );
}

/// How far the bar has come out, where the light one behind it is, the life of the last picture, and the seconds since it became less.
#[derive(Default)]
pub struct Shown {
    comes: f32,
    ghost: f32,
    life: f32,
    since: f32,
}

pub fn show(
    time: Res<Time>,
    fight: Res<BossFight>,
    enemies: Query<(&Enemy, &Life)>,
    plate: Res<Plate>,
    mut rival: ResMut<Rival>,
    mut brush: Brush,
    mut shapes: Shapes,
    mut shown: Local<Shown>,
) {
    let lord = fight.0.and_then(|lord| Some((lord, enemies.get(lord).ok()?)));
    let lord = lord.filter(|(_, (_, life))| life.now > 0.0);
    let is_new = rival.set_if_neq(Rival(lord.map(|(lord, _)| lord))) || plate.is_changed();
    brush.show(plate.ground, lord.is_some());
    let Some((_, (enemy, life))) = lord else { return };
    if is_new {
        brush.write(plate.name, text(names::enemy(enemy.kind)));
        let phases = &ts_ai::species(enemy.kind).phases;
        for (index, its) in plate.marks.into_iter().enumerate() {
            let phase = phases.get(index);
            brush.show(its, phase.is_some());
            if let Some(phase) = phase {
                shapes.node(its, mark(phase.below));
            }
        }
        *shown = Shown::default();
    }
    let (delta, share) = (time.delta_secs(), life.share());
    shown.comes = approach(shown.comes, 1.0, delta, COMES);
    let is_struck = share < std::mem::replace(&mut shown.life, share);
    shown.since = if is_struck { 0.0 } else { shown.since + delta };
    if shown.since > WAITS {
        shown.ghost = approach(shown.ghost, share, delta, GHOST);
    }
    shown.ghost = shown.ghost.max(share);
    let comes = 1.0 - (1.0 - shown.comes).powi(2);
    brush.fill(plate.life, share * comes);
    brush.fill(plate.ghost, shown.ghost * comes);
}

#[cfg(test)]
impl Plate {
    pub fn name(&self) -> Entity {
        self.name
    }

    pub fn track(&self) -> Entity {
        self.track
    }

    pub fn life(&self) -> Entity {
        self.life
    }

    pub fn ghost(&self) -> Entity {
        self.ghost
    }

    pub fn marks(&self) -> [Entity; MARKS] {
        self.marks
    }
}
