//! Tells the player that the powers of his hero have grown.

use bevy::prelude::*;
use ts_arsenal::{rank_at, rank_text};
use ts_contracts::{Banner, Game};

/// The rank that the player knows of.
#[derive(Resource, Debug, Default)]
pub(crate) struct Known(usize);

fn rank_of(game: &Game) -> usize {
    let [first, second] = game.0.hero.powers().map(|id| rank_at(id, game.0.level));
    first.max(second)
}

/// Whoever goes on with a game knows what its hero can do.
pub(crate) fn remember(game: Option<Res<Game>>, mut known: ResMut<Known>) {
    known.0 = game.map_or(1, |game| rank_of(&game));
}

/// One text for every new rank. Whoever skips one hears of the higher one alone.
pub(crate) fn greet(game: Option<Res<Game>>, mut known: ResMut<Known>, mut banners: MessageWriter<Banner>) {
    let Some(game) = game else { return };
    let rank = rank_of(&game);
    if rank > known.0 {
        known.0 = rank;
        banners.write_batch(rank_text(rank).map(|text| Banner { text }));
    }
}
