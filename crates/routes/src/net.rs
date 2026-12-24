//! Which places are neighbours.

use glam::Vec2;

/// Pairs of places with nobody else in the circle around their middle (Gabriel's graph). It always holds together, never crosses
/// itself, and mostly offers a second way.
pub(crate) fn neighbours(places: &[Vec2]) -> Vec<[usize; 2]> {
    let pairs = (0..places.len()).flat_map(|a| (a + 1..places.len()).map(move |b| [a, b]));
    let are_neighbours = |[a, b]: &[usize; 2]| {
        let (middle, reach) = (places[*a].midpoint(places[*b]), 0.5 * places[*a].distance(places[*b]));
        let mut others = (0..places.len()).filter(|other| other != a && other != b);
        others.all(|other| places[other].distance(middle) >= reach)
    };
    pairs.filter(are_neighbours).collect()
}

#[cfg(test)]
mod tests {
    use ts_core::Rng;

    use super::*;

    #[test]
    fn any_number_of_places_holds_together() {
        for seed in 0..50 {
            let mut rng = Rng::new(seed, "net");
            let places: Vec<Vec2> = (0..12)
                .map(|_| Vec2::new(rng.range(-400.0, 400.0), rng.range(-400.0, 400.0)))
                .collect();
            let pairs = neighbours(&places);
            let mut group: Vec<usize> = (0..places.len()).collect();
            for [a, b] in &pairs {
                let (old, new) = (group[*a], group[*b]);
                group
                    .iter_mut()
                    .filter(|group| **group == old)
                    .for_each(|group| *group = new);
            }
            assert!(group.iter().all(|one| *one == group[0]), "{pairs:?}");
            assert!(pairs.len() < 3 * places.len());
        }
    }
}
