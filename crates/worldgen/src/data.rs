//! What `assets/data/world.ron` and `assets/data/flora.ron` contain.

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
    /// The large parts of the forest, in which the places lie. Between them it is wild.
    #[serde(default)]
    pub zones: Vec<Zone>,
    /// Water that stands, and water that runs. Nowhere is it deeper than [`WorldData::DEEPEST`]: everybody wades.
    #[serde(default)]
    pub floods: Vec<Flood>,
    #[serde(default)]
    pub streams: Vec<Course>,
    /// Things put down by hand, by the name of the place or zone from whose middle they are measured.
    #[serde(default)]
    pub pieces: BTreeMap<String, Vec<Piece>>,
    /// Names of the looks between the zones and places and on the ridge.
    pub wild: String,
    pub edge: String,
    /// From `flora.ron`, like the habits, so that whoever changes how the forest looks never meets whoever changes the map.
    #[serde(skip)]
    pub looks: BTreeMap<String, Look>,
    /// How the plants of the ground grow. A new one is an entry here and in the looks.
    #[serde(skip)]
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

/// What `assets/data/flora.ron` contains.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Flora {
    looks: BTreeMap<String, Look>,
    habits: BTreeMap<Leaf, Habit>,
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

/// A large part of the forest with a character of its own. Zones do not overlap.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    /// Key of its name.
    pub name: String,
    pub at: (f32, f32),
    pub radius: f32,
    /// It passes into the wild forest over [`Zone::BORDER`] metres. The look of a place in the zone lies on top of it.
    pub look: String,
}

impl Zone {
    /// How wide the border between two looks is.
    pub const BORDER: f32 = 30.0;

    pub fn center(&self) -> Vec2 {
        self.at.into()
    }
}

/// A part of the forest with a name.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Key of its name. Empty if it has none of its own, because it is the heart of its zone.
    pub name: String,
    pub at: (f32, f32),
    pub radius: f32,
    pub role: Role,
    pub look: String,
}

impl Place {
    /// Radius of the flat circle in the middle of an arena. It holds nothing but five pillars.
    pub const ARENA: f32 = 18.0;
    /// No platform and no vine is closer than this to the middle of an arena.
    pub const ABOVE_ARENA: f32 = 22.0;

    pub fn center(&self) -> Vec2 {
        self.at.into()
    }

    /// Radius within which somebody is there: the place says its name, and the lord of an arena stands up.
    pub fn reach(&self) -> f32 {
        if self.role == Role::Arena {
            Self::ARENA
        } else {
            self.radius
        }
    }
}

/// What a place is there for. Every place has a platform, and all but the last kind have an altar.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Role {
    /// Where a new game begins.
    Start,
    /// Holds an ancient seed. The first one in the list holds the first seed, and so on.
    Seed(SeedSpot),
    /// The great tree with this radius and height of its trunk, where the seeds are planted.
    Heart(f32, f32),
    /// Where the lord of a zone is fought: a flat circle ([`Place::ARENA`]) with five pillars. Platform and altar lie outside of it, towards
    /// the middle of the map.
    Arena,
    /// Nothing but its look and an altar.
    Altar,
    /// Nothing but its look.
    Sight,
}

/// Standing water with islands in it. Its level is the average height that the land had there.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flood {
    pub at: (f32, f32),
    /// To the rim of its basin. The water ends some metres before that.
    pub radius: f32,
    /// Depth of the deepest tenth of it, at most [`WorldData::DEEPEST`].
    pub deepest: f32,
    /// Share of its bottom that rises out of the water. 0: a pond.
    pub islands: f32,
}

impl Flood {
    /// Most metres that its rim strays from the circle.
    pub(crate) fn winding(&self) -> f32 {
        (0.2 * self.radius).min(5.0)
    }

    /// Whether a stream may end here.
    pub(crate) fn holds(&self, at: Vec2) -> bool {
        Vec2::from(self.at).distance(at) < self.radius - 1.2 * self.winding()
    }
}

/// Water that runs from the first of these points to the last one, which lies in a flood. It falls all the way.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    /// It runs through them, and between them it winds by up to three metres. Keep trunks, altars and seeds eight metres away.
    pub points: Vec<(f32, f32)>,
    pub width: f32,
    /// In the middle, at most [`WorldData::DEEPEST`].
    pub depth: f32,
}

/// A thing that somebody has put down with purpose. What grows at random keeps away from it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub kind: Kind,
    /// From the middle of its place, or on the map in [`Land::pieces`](crate::Land::pieces).
    pub at: (f32, f32),
    /// Direction in which it points, in degrees from the east over the south, as the map is drawn.
    pub turn: f32,
    /// 0 is the smallest one of its kind in `sizes` and 1 the largest, and it may be more.
    pub size: f32,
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
    /// Of what is long, thickness of a wheel, height of a stump, reach of the fronds of a tree fern, width of the largest leaf of water lilies.
    #[serde(default)]
    pub length: (f32, f32),
}

impl Size {
    /// Size and length of a [`Piece`].
    pub fn of(&self, piece: &Piece) -> (f32, f32) {
        let between = |(least, most): (f32, f32)| least + (most - least) * piece.size;
        (between(self.size), between(self.length))
    }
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
    /// The stump of a giant that broke off high above a man, thick enough to stop a machine that runs into it: only in arenas.
    Pillar,
    /// The chest of a giant animal: ribs that rise out of the ground on both sides of its spine.
    Ribs,
    /// A skull with two tusks.
    Skull,
    /// A single long bone.
    Bone,
    /// Leaves that float on water in a loose group, some groups with a flower.
    WaterLily,
    /// Mushrooms that glow in the shade.
    Glowcap,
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

impl Level {
    /// Most quads of the ground per side of a cell.
    pub const MOST_GROUND: usize = 28;
}

/// How the forest looks, on every map.
const FLORA: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/flora.ron"));
/// The map of the game.
const MAP: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/world.ron"));

impl WorldData {
    /// No water is deeper. A hero of 1.8 m can still fight in it, and nobody has to swim.
    pub const DEEPEST: f32 = 0.9;

    /// The forest of the game.
    ///
    /// # Panics
    ///
    /// If a file is damaged. A test reads them, so this cannot happen in a finished game.
    pub fn of_the_game() -> Self {
        Self::read(MAP, FLORA).unwrap_or_else(|error| panic!("assets/data/world.ron or flora.ron: {error}"))
    }

    /// A forest of 280 m with five places, those of the base game, and without zones, water and arenas. It grows six times as fast as the one of
    /// the game: for tests and examples that need some forest, and not a certain one.
    ///
    /// # Panics
    ///
    /// Like [`of_the_game`](Self::of_the_game).
    pub fn small() -> Self {
        // Each place looks as its name says.
        let place = |name: &str, at: (f32, f32), radius: f32, role: Role| Place {
            name: name.into(),
            at,
            radius,
            role,
            look: name.trim_start_matches("luogo-").into(),
        };
        Self {
            seed: 20_061_223,
            side: 280.0,
            places: vec![
                place("luogo-villaggio", (0.0, 90.0), 20.0, Role::Start),
                place("luogo-fangaia", (-66.0, 14.0), 25.0, Role::Seed(SeedSpot::Ground)),
                place("luogo-cantiere", (68.0, 12.0), 25.0, Role::Seed(SeedSpot::Platform)),
                place("luogo-tana", (4.0, -82.0), 25.0, Role::Seed(SeedSpot::Ground)),
                place("luogo-ceiba", (0.0, 0.0), 24.0, Role::Heart(4.5, 70.0)),
            ],
            ..Self::of_the_game().bare()
        }
    }

    /// The same data without places and whatever lies in them, for a forest of one's own.
    pub fn bare(self) -> Self {
        Self {
            places: Vec::new(),
            zones: Vec::new(),
            floods: Vec::new(),
            streams: Vec::new(),
            pieces: BTreeMap::new(),
            ..self
        }
    }

    /// Reads and checks the text of a map and the one of `flora.ron`.
    pub fn read(map: &str, flora: &str) -> Result<Self, String> {
        let Flora { looks, habits } = ron::from_str(flora).map_err(|error| error.to_string())?;
        let data: Self = ron::from_str(map).map_err(|error| error.to_string())?;
        let data = Self { looks, habits, ..data };
        data.check_waters()?;
        data.check_zones()?;
        if data
            .levels
            .iter()
            .any(|level| !(1..=Level::MOST_GROUND).contains(&level.ground))
        {
            return Err(format!("a cell has 1 to {} quads per side", Level::MOST_GROUND));
        }
        let looks = data
            .places
            .iter()
            .map(|place| &place.look)
            .chain(data.zones.iter().map(|zone| &zone.look))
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

    fn check_waters(&self) -> Result<(), String> {
        let depths = self.floods.iter().map(|flood| flood.deepest);
        let depths = depths.chain(self.streams.iter().map(|stream| stream.depth));
        if let Some(depth) = depths.into_iter().find(|depth| !(0.1..=Self::DEEPEST).contains(depth)) {
            return Err(format!("nobody wades through {depth} m of water"));
        }
        if let Some(stream) = self.streams.iter().find(|stream| !(1.0..=12.0).contains(&stream.width)) {
            return Err(format!("a stream is 1 to 12 m wide, and not {} m", stream.width));
        }
        if self.floods.iter().any(|flood| !(0.0..=0.8).contains(&flood.islands)) {
            return Err("the islands of a flood are a share of it, at most 0.8".into());
        }
        let ends_well = |stream: &Course| {
            let end = stream.points.last().filter(|_| stream.points.len() > 1);
            end.is_some_and(|end| self.floods.iter().any(|flood| flood.holds((*end).into())))
        };
        if !self.streams.iter().all(ends_well) {
            return Err("a stream runs from its spring through one point at least into a flood".into());
        }
        Ok(())
    }

    fn check_zones(&self) -> Result<(), String> {
        for (index, zone) in self.zones.iter().enumerate() {
            for other in &self.zones[..index] {
                if zone.center().distance(other.center()) < zone.radius + other.radius {
                    return Err(format!("the zones {} and {} overlap", other.name, zone.name));
                }
            }
        }
        for (name, pieces) in &self.pieces {
            if self.middle(name).is_none() {
                return Err(format!("there is no place {name} for its pieces"));
            }
            if let Some(missing) = pieces.iter().find(|piece| !self.sizes.contains_key(&piece.kind)) {
                return Err(format!("nobody knows how large a {:?} is", missing.kind));
            }
            if pieces.iter().any(|piece| piece.kind == Kind::Web) {
                return Err(format!(
                    "nobody can put down a web at {name}: it hangs between two trees"
                ));
            }
        }
        let has_arenas = self.places.iter().any(|place| place.role == Role::Arena);
        if has_arenas && !self.sizes.contains_key(&Kind::Pillar) {
            return Err("nobody knows how large the pillars of the arenas are".into());
        }
        Ok(())
    }

    /// Middle of the place or zone with this name.
    pub(crate) fn middle(&self, name: &str) -> Option<Vec2> {
        let mut places = self.places.iter().filter(|place| !place.name.is_empty());
        let place = places.find(|place| place.name == name).map(Place::center);
        place.or_else(|| Some(self.zones.iter().find(|zone| zone.name == name)?.center()))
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
    fn the_files_of_the_game_are_valid() {
        for data in [WorldData::of_the_game(), WorldData::small()] {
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
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let problem = |old: &str, new: &str| {
            assert!(MAP.contains(old) || FLORA.contains(old), "{old} is in neither file");
            let read = WorldData::read(&MAP.replace(old, new), &FLORA.replace(old, new));
            read.map(|_| ()).expect_err(new)
        };
        assert!(problem("role: Start", "role: Sight").contains("one start"));
        assert!(problem("wild: \"selva\"", "wild: \"nulla\"").contains("no look nulla"));
        assert!(
            problem("Nettle: (", "Ficus: (").contains("Nettle"),
            "a plant without a habit"
        );
        assert!(problem("Gear: (", "Web: (").contains("Gear"), "a thing without a size");
        assert!(problem("Pillar: (", "Web: (").contains("pillars"));
        assert!(problem("deepest: 0.85", "deepest: 0.95").contains("0.95 m of water"));
        assert!(problem("width: 2.8", "width: 0.0").contains("0 m"));
        assert!(problem("(-160.0, 34.0)]", "(-130.0, 34.0)]").contains("into a flood"));
        assert!(problem("radius: 120.0", "radius: 130.0").contains("overlap"));
        assert!(problem("\"luogo-pietre\": [", "\"luogo-nulla\": [").contains("no place luogo-nulla"));
        assert!(problem("(kind: Log, at", "(kind: Web, at").contains("web at luogo-deposito"));
        assert!(problem("ground: 14", "ground: 40").contains("quads"));
        assert!(
            problem("side: 700.0", "side: 700.0, looks: {}").contains("looks"),
            "only one file has them"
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
