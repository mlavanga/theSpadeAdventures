//! How the vines swing. [`Vines`] says only where they are.

use bevy::prelude::*;
use ts_contracts::{Vine, Vines};
use ts_traversal::{Rope, tuning};

/// One rope for every vine, with the same index.
#[derive(Resource, Default)]
pub struct Ropes(pub Vec<Rope>);

fn rope(vine: &Vine) -> Rope {
    Rope {
        tip: vine.tip,
        ..Rope::at_rest(vine.anchor, vine.length)
    }
}

/// The forest may replace its vines at any time.
pub fn follow(vines: Res<Vines>, mut ropes: ResMut<Ropes>) {
    ropes.0.truncate(vines.0.len());
    for (index, vine) in vines.0.iter().enumerate() {
        match ropes.0.get_mut(index) {
            Some(known) if known.anchor == vine.anchor && known.length == vine.length => {}
            Some(other) => *other = rope(vine),
            None => ropes.0.push(rope(vine)),
        }
    }
}

impl Ropes {
    /// One step of every vine that nobody holds.
    pub fn sway(&mut self, vines: &mut Vines, held: Option<usize>) {
        let tuning = tuning();
        for (index, (rope, vine)) in self.0.iter_mut().zip(&mut vines.0).enumerate() {
            if Some(index) != held && !rope.is_at_rest() {
                rope.sway(tuning.gravity, &tuning.swing);
                vine.tip = rope.tip;
            }
        }
    }
}
