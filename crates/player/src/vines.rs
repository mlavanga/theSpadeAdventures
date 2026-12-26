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
    /// The one in his hands, and those that sway by themselves until they hang still. Nobody needs to look at the hundreds of others.
    held: Option<usize>,
    free: Vec<usize>,
}

fn rope(vine: &Vine) -> Rope {
    Rope {
        tip: vine.tip,
        ..Rope::at_rest(vine.anchor, vine.length)
    }
}

/// The forest may replace its vines at any time.
pub fn follow(vines: Res<Vines>, mut ropes: ResMut<Ropes>) {
    let Ropes { all, renewed, free, .. } = &mut *ropes;
    let mut is_new = all.len() > vines.0.len();
    all.truncate(vines.0.len());
    for (index, vine) in vines.0.iter().enumerate() {
        match all.get_mut(index) {
            Some(known) if known.anchor == vine.anchor && known.length == vine.length => continue,
            Some(other) => *other = rope(vine),
            None => all.push(rope(vine)),
        }
        is_new = true;
        if !all[index].is_at_rest() && !free.contains(&index) {
            free.push(index);
        }
    }
    *renewed = renewed.wrapping_add(u32::from(is_new));
}

impl Ropes {
    /// One step of every vine that nobody holds.
    pub fn sway(&mut self, vines: &mut Vines, held: Option<usize>) {
        if let Some(left) = std::mem::replace(&mut self.held, held).filter(|left| Some(*left) != held) {
            self.release(left);
        }
        let tuning = tuning();
        let Self { all, free, .. } = self;
        free.retain(|index| {
            let (Some(rope), Some(vine)) = (all.get_mut(*index), vines.0.get_mut(*index)) else {
                return false;
            };
            if Some(*index) == held || rope.is_at_rest() {
                return false;
            }
            rope.sway(tuning.gravity, &tuning.swing);
            vine.tip = rope.tip;
            true
        });
    }

    /// Nobody holds this vine any longer.
    pub fn release(&mut self, vine: usize) {
        if !self.free.contains(&vine) {
            self.free.push(vine);
        }
    }
}
