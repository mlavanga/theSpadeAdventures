//! How the vines swing. [`Vines`] says only where they are.

use bevy::prelude::*;
use ts_contracts::{Vine, Vines};
use ts_traversal::{Rope, tuning};

/// One rope for every vine, with the same index.
#[derive(Resource, Default)]
pub struct Ropes {
    pub all: Vec<Rope>,
    /// How often the forest has replaced a vine. Whoever has remembered the index of one has to look again.
    pub renewed: u32,
}

fn rope(vine: &Vine) -> Rope {
    Rope {
        tip: vine.tip,
        ..Rope::at_rest(vine.anchor, vine.length)
    }
}

/// The forest may replace its vines at any time.
pub fn follow(vines: Res<Vines>, mut ropes: ResMut<Ropes>) {
    let Ropes { all, renewed } = &mut *ropes;
    let mut is_new = all.len() > vines.0.len();
    all.truncate(vines.0.len());
    for (index, vine) in vines.0.iter().enumerate() {
        match all.get_mut(index) {
            Some(known) if known.anchor == vine.anchor && known.length == vine.length => continue,
            Some(other) => *other = rope(vine),
            None => all.push(rope(vine)),
        }
        is_new = true;
    }
    *renewed = renewed.wrapping_add(u32::from(is_new));
}

impl Ropes {
    /// One step of every vine that nobody holds.
    pub fn sway(&mut self, vines: &mut Vines, held: Option<usize>) {
        let tuning = tuning();
        for (index, (rope, vine)) in self.all.iter_mut().zip(&mut vines.0).enumerate() {
            if Some(index) != held && !rope.is_at_rest() {
                rope.sway(tuning.gravity, &tuning.swing);
                vine.tip = rope.tip;
            }
        }
    }
}
