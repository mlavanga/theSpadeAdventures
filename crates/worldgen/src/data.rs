//! What `assets/data/world.ron` contains.

use std::collections::BTreeMap;

use glam::Vec2;
use serde::Deserialize;

/// Linear red, green and blue from 0 to 1, multiplied with the texture.
pub type Color = (f32, f32, f32);

/// The whole forest. Lengths are in metres, numbers of things count per cell of 14 x 14 m.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldData {
    pub seed: u64,
    /// Side of the area, from crest to crest of the ridge that closes it.
    pub side: f32,
    /// Height of the ridge, and how wide its slope is.
    pub ridge: (f32, f32),
    /// Height and width of the hills, and of the hummocks on them.
    pub hills: (f32, f32),
    pub hummocks: (f32, f32),
    pub places: Vec<Place>,
    /// Names of the looks between the places and on the ridge.
    pub wild: String,
    pub edge: String,
    pub looks: BTreeMap<String, Look>,
    /// How the plants of the ground grow. A new one is an entry here and in the looks.
    pub habits: BTreeMap<Leaf, Habit>,
    pub trees: Trees,
    pub sizes: BTreeMap<Kind, Size>,
    pub ways: Ways,
    /// From near to far.
    pub levels: [Level; 3],
    /// Blocks of cells that are farther away are not drawn.
    pub view: f32,
    pub stream: Stream,
}

/// How the meshes around the camera are kept ready.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    /// The farthest level of detail is kept of every block within this distance.
    pub keep: f32,
    /// The two nearer levels are built so many metres before they are needed, and dropped again as many metres later.
    pub ahead: f32,
    pub behind: f32,
    /// Milliseconds per frame for building: usually, when the ground right under the camera is missing, and while loading. No piece of the
    /// work begins that is expected to take longer than what is left of them.
    pub calm: f32,
    pub urgent: f32,
    pub loading: f32,
    /// Most kilobytes of meshes that go to the graphics card in one frame, except while loading. No mesh is larger than that, so what
    /// grows in a block may be several ones. The engine works longer on a mesh than it takes to build it.
    pub sent: f32,
    /// Most megabytes of meshes. Nearer levels are left out when there are more, and never the farthest one.
    pub most: f32,
    /// A block changes back to a coarser level only when it is so many metres farther away than where it became finer.
    pub hysteresis: f32,
}

/// A part of the forest with a name.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Key of its name.
    pub name: String,
    pub at: (f32, f32),
    pub radius: f32,
    pub role: Role,
    pub look: String,
}

impl Place {
    pub fn center(&self) -> Vec2 {
        self.at.into()
    }
}

/// What a place is there for.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Role {
    /// Where a new game begins.
    Start,
    /// Holds an ancient seed. The first one in the list holds the first seed, and so on.
    Seed(SeedSpot),
    /// The great tree with this radius and height of its trunk, where the seeds are planted.
    Heart(f32, f32),
    /// Nothing but its look and a platform.
    Sight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SeedSpot {
    Ground,
    Platform,
}

/// How a part of the forest looks.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// The ground changes between these two, and so do leaves and plants.
    pub ground: (Color, Color),
    pub leaves: (Color, Color),
    pub plants: (Color, Color),
    pub bark: Color,
    /// Colour that the wood takes on near the ground and on its upper side, and how much of it.
    pub moss: (Color, f32),
    /// Share of the light that reaches the ground.
    pub light: f32,
    /// Giant trees and smaller ones.
    pub giants: f32,
    pub trees: f32,
    /// Factor for the radius of the trunks and for the length of the leafy shoots.
    pub stout: f32,
    pub leafy: f32,
    /// What the leaves of the trees look like. Every tree has one kind.
    pub twigs: Vec<Leaf>,
    /// Vines that only decorate.
    pub lianas: f32,
    /// Groups of plants on the ground, and how tall they grow here compared with elsewhere.
    pub growth: BTreeMap<Leaf, f32>,
    pub lush: f32,
    /// Mud pools in the whole place.
    #[serde(default)]
    pub pools: u32,
    /// Share of the giants that carry a hut.
    #[serde(default)]
    pub huts: f32,
    #[serde(default)]
    pub things: BTreeMap<Kind, f32>,
}

/// The pictures of twigs and plants. The texture has all of them, four in a row, in this order; `tools/surfaces/bake.py` makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Leaf {
    /// Twigs are leafy shoots of trees. They grow from the middle of the lower edge.
    Ficus,
    Fern,
    /// Large round leaves with stripes.
    Calathea,
    Grass,
    RoundTwig,
    FeatherTwig,
    LongTwig,
    /// Its leaves are like hands.
    HandTwig,
    Bracken,
    Rosette,
    Dock,
    Nettle,
    Seedling,
    /// A low cushion.
    Clover,
    Reed,
    /// Stalks with one large leaf each.
    Tall,
}

/// How a plant of the ground grows.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Habit {
    /// Length of its leaves when it is young and when it is old.
    pub height: (f32, f32),
    /// Width compared with that of the picture.
    pub width: f32,
    /// Cards around its foot, and how far they lean outwards, in degrees: at the foot and at the tips.
    pub cards: usize,
    pub lean: (f32, f32),
    /// The smallest and the largest group, and how far its plants stand from the middle of the largest one.
    pub group: (usize, usize),
    pub spread: f32,
    pub likes: Spot,
}

/// Where a plant likes to grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Spot {
    Anywhere,
    /// At the edge of the mud, and nowhere else.
    Mud,
    /// At the foot of trunks.
    Trunks,
    /// Away from them, where the sun comes through.
    Sun,
}

/// Heights of the trees, from the smallest to the largest.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trees {
    /// Those with platforms, the other giants, those of the second storey, and dead ones.
    pub carrier: (f32, f32),
    pub giant: (f32, f32),
    pub small: (f32, f32),
    pub snag: (f32, f32),
}

/// Sizes of a thing, from the smallest to the largest.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    /// Radius of what is round, half of the height of a web, height of the trunk of a tree fern.
    pub size: (f32, f32),
    /// Of what is long, thickness of a wheel, height of a stump, reach of the fronds of a tree fern.
    #[serde(default)]
    pub length: (f32, f32),
}

/// Things that stand or lie around.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Kind {
    /// The wreck of a machine that felled trees.
    Engine,
    /// Logs piled up for transport.
    Pile,
    /// A fallen trunk with moss.
    Log,
    Pipe,
    /// The blade of a giant circular saw.
    Blade,
    /// A half buried cog wheel.
    Gear,
    /// What is left of a felled giant.
    Stump,
    Rock,
    /// A dead tree.
    Snag,
    /// What spiders keep for later.
    Cocoon,
    TreeFern,
    Shrub,
    Mushroom,
    /// A web between two trunks.
    Web,
}

/// How platforms and vines are laid out.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ways {
    /// Usual height of the platforms, and the least and greatest one above the ground.
    pub level: f32,
    pub above_ground: (f32, f32),
    /// Most that two neighbours differ in height.
    pub unevenness: f32,
    /// Wanted distance between the centres of two neighbours.
    pub apart: f32,
    pub radius: (f32, f32),
    /// Radius of the trunks that carry them.
    pub trunk: (f32, f32),
    /// Height of the end of a vine above the platforms, and its length.
    pub grip: f32,
    pub length: (f32, f32),
    /// Every which platform has a ladder.
    pub ladder_every: usize,
    /// How far a way strays from the straight line.
    pub wander: f32,
}

/// How finely everything is drawn at one distance.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// Blocks closer than this are drawn like this.
    pub reach: f32,
    /// Quads of the ground per side of a cell. With 14 the picture fits the solid ground exactly.
    pub ground: usize,
    /// Sides and rings of the tubes.
    pub trunk: (usize, usize),
    pub branch: (usize, usize),
    pub liana: (usize, usize),
    /// Share of the vines that are drawn.
    pub lianas: f32,
    /// Cards of every leafy shoot, which may be less than one, and factor for their size, so that they cover the same area: on the
    /// branches and in the crowns high above.
    pub leaf: (f32, f32),
    pub crown: (f32, f32),
    /// Share of the plants on the ground and factor for their size, so that they cover the same area.
    pub plants: f32,
    pub plant_size: f32,
    /// Most cards of a plant, and leaves of a tree fern.
    pub cards: usize,
    pub fronds: usize,
    /// Small plants on each branch, and climbing ones on each trunk.
    pub perched: usize,
    pub climbing: usize,
    /// Which shadows fall: of trunks and platforms, and of stones and machines. A block that is drawn at a level without them
    /// borrows them from the nearest level that has them.
    pub wood_casts: bool,
    pub small_casts: bool,
    /// The cards that throw the shade of leaves, like `leaf` and `crown`. Nobody sees them. Only one level should have them: then this
    /// shade is the same at every distance.
    pub shade: Option<(f32, f32)>,
}

impl WorldData {
    /// The forest of the game.
    ///
    /// # Panics
    ///
    /// If the file is damaged. A test reads it, so this cannot happen in a finished game.
    pub fn of_the_game() -> Self {
        let text = include_str!("../../../assets/data/world.ron");
        Self::read(text).unwrap_or_else(|error| panic!("assets/data/world.ron: {error}"))
    }

    /// Reads and checks the text of such a file.
    pub fn read(text: &str) -> Result<Self, String> {
        let data: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        let looks = data
            .places
            .iter()
            .map(|place| &place.look)
            .chain([&data.wild, &data.edge]);
        if let Some(missing) = looks.into_iter().find(|look| !data.looks.contains_key(*look)) {
            return Err(format!("there is no look {missing}"));
        }
        for (name, look) in &data.looks {
            if look.twigs.is_empty() {
                return Err(format!("the trees of {name} have no leaves"));
            }
            if let Some(missing) = look.growth.keys().find(|leaf| !data.habits.contains_key(leaf)) {
                return Err(format!("nobody knows how {missing:?} grows"));
            }
            if let Some(missing) = look.things.keys().find(|kind| !data.sizes.contains_key(kind)) {
                return Err(format!("nobody knows how large a {missing:?} is"));
            }
        }
        let count = |wanted: fn(&Role) -> bool| data.places.iter().filter(|place| wanted(&place.role)).count();
        if count(|role| *role == Role::Start) != 1 || count(|role| matches!(role, Role::Heart(..))) != 1 {
            return Err("a forest has one start and one heart".into());
        }
        Ok(data)
    }

    pub fn look(&self, name: &str) -> &Look {
        &self.looks[name]
    }

    /// Index of the place where the game begins.
    pub fn start(&self) -> usize {
        self.places
            .iter()
            .position(|place| place.role == Role::Start)
            .unwrap_or(0)
    }

    /// Index of the place with the great tree.
    pub fn heart(&self) -> usize {
        let is_heart = |place: &Place| matches!(place.role, Role::Heart(..));
        self.places.iter().position(is_heart).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_the_game_is_valid() {
        let data = WorldData::of_the_game();
        assert!(data.levels.windows(2).all(|pair| pair[0].reach < pair[1].reach));
        assert!(data.levels[2].reach >= data.view, "the farthest level covers the view");
        let shades = data.levels.iter().filter(|level| level.shade.is_some());
        assert_eq!(shades.count(), 1, "leaves throw the same shade at every distance");
        for place in &data.places {
            assert!(
                place.center().abs().max_element() + place.radius < 0.5 * data.side,
                "{place:?}"
            );
        }
        let seeds = data.places.iter().filter(|place| matches!(place.role, Role::Seed(_)));
        assert_eq!(seeds.count(), usize::from(ts_core::SEEDS));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let text = include_str!("../../../assets/data/world.ron");
        assert!(WorldData::read(&text.replace("Start", "Sight")).is_err());
        assert!(WorldData::read(&text.replace("wild: \"selva\"", "wild: \"nulla\"")).is_err());
        assert!(
            WorldData::read(&text.replace("Nettle: (", "Ficus: (")).is_err(),
            "a plant without a habit"
        );
        assert!(
            WorldData::read(&text.replace("Gear: (", "Web: (")).is_err(),
            "a thing without a size"
        );
    }

    /// What a player sees at a place is its own mixture, and no plant is an equal copy of its neighbours.
    #[test]
    fn every_place_has_its_own_mixture_of_plants() {
        let data = WorldData::of_the_game();
        let mixture = |look: &Look| -> Vec<Leaf> {
            let mut plants: Vec<(&Leaf, &f32)> = look.growth.iter().collect();
            plants.sort_by(|a, b| b.1.total_cmp(a.1));
            plants.into_iter().take(3).map(|(leaf, _)| *leaf).collect()
        };
        let looks: Vec<(&String, Vec<Leaf>)> = data.looks.iter().map(|(name, look)| (name, mixture(look))).collect();
        for (index, (name, plants)) in looks.iter().enumerate() {
            assert_eq!(plants.len(), 3, "{name} has too few kinds of plants");
            for (other, others) in &looks[..index] {
                assert_ne!(plants, others, "{name} and {other} grow the same plants");
            }
        }
        for (leaf, habit) in &data.habits {
            assert!(habit.height.1 > 1.3 * habit.height.0, "{leaf:?} has only one size");
            assert!(
                habit.group.0 >= 1 && habit.group.0 <= habit.group.1 && habit.cards >= 2,
                "{leaf:?}"
            );
        }
        let lean = |leaf: Leaf| data.habits[&leaf].lean;
        assert!(lean(Leaf::Fern).1 - lean(Leaf::Fern).0 > 20.0, "ferns arch outwards");
        for low in [Leaf::Rosette, Leaf::Calathea, Leaf::Clover] {
            let habit = &data.habits[&low];
            assert!(habit.lean.0 > 40.0, "{low:?} is low and wide");
        }
        for upright in [Leaf::Reed, Leaf::Nettle, Leaf::Tall] {
            assert!(lean(upright).1 < 30.0, "{upright:?} stands upright");
            assert!(data.habits[&upright].group.0 >= 4, "{upright:?} stands in groups");
        }
        assert_eq!(data.habits[&Leaf::Reed].likes, Spot::Mud);
        assert!(data.habits[&Leaf::Seedling].group.1 <= 2, "seedlings stand alone");
    }
}
