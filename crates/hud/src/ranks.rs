//! The dots on a power that say how far it has grown: one, two or three, in both displays.

use bevy::prelude::*;
use ts_core::PowerId;

use crate::brush::Brush;
use crate::form::Shapes;

/// As many as a power has ranks.
const RANKS: usize = 3;
/// Shares of the size of the symbol's frame: a dot, the way from one to the next, and what is free below them.
const DOT: f32 = 0.092;
const STEP: f32 = 0.15;
const BELOW: f32 = 0.045;

#[derive(Clone, Copy)]
pub struct Dots {
    row: Entity,
    dots: [Entity; RANKS],
}

impl Dots {
    /// At the lower edge of this frame, right after its symbol: then the engine draws both at once.
    pub fn hang(commands: &mut Commands, frame: Entity) -> Self {
        let row = (Node::default(), UiTransform::IDENTITY, Pickable::IGNORE);
        let row = commands.spawn((row, ChildOf(frame))).id();
        let dots = std::array::from_fn(|_| {
            let looks = (Node::default(), BackgroundColor::default(), Pickable::IGNORE);
            commands.spawn((looks, ChildOf(row))).id()
        });
        Self { row, dots }
    }

    pub fn arrange(self, size: f32, shapes: &mut Shapes) {
        let dot = DOT * size;
        let width = STEP * size * (RANKS - 1) as f32 + dot;
        shapes.node(
            self.row,
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                bottom: px(BELOW * size),
                margin: UiRect::left(px(-0.5 * width)),
                column_gap: px(STEP * size - dot),
                ..default()
            },
        );
        for node in self.dots {
            shapes.node(
                node,
                Node {
                    width: px(dot),
                    height: px(dot),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
            );
        }
    }

    /// As many as the rank of this power for a hero of this level, in the middle, and in the colour of its symbol.
    pub fn show(self, id: PowerId, level: u32, ink: Color, brush: &mut Brush) -> usize {
        let rank = ts_arsenal::rank_at(id, level);
        for (index, dot) in self.dots.into_iter().enumerate() {
            brush.show(dot, index < rank);
            brush.ground(dot, ink);
        }
        let (missing, width) = (RANKS.saturating_sub(rank) as f32, STEP * (RANKS - 1) as f32 + DOT);
        brush.slide(self.row, 0.5 * missing * STEP / width);
        rank
    }
}

#[cfg(test)]
impl Dots {
    pub fn all(self) -> [Entity; RANKS] {
        self.dots
    }
}
