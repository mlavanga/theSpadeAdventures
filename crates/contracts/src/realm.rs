//! What the rules know about the forest. `ts_world` fills it in while loading.

use bevy::prelude::*;
use ts_collision::Solids;
use ts_core::SEEDS;

/// The solid world and its important places. It exists before `ts_world` reports to [`Loading`](crate::Loading) that it is done.
#[derive(Resource)]
pub struct Realm {
    pub solids: Solids,
    pub places: Places,
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    /// Where a new game begins, and the yaw of the hero there.
    pub start: Vec3,
    pub start_yaw: f32,
    pub seeds: [Vec3; SEEDS as usize],
    /// Foot of the great Ceiba, where the three seeds are planted.
    pub heart: Vec3,
    /// They restore the hero and save the game.
    pub altars: Vec<Vec3>,
    pub landmarks: Vec<Landmark>,
}

/// What a mesh of the forest is made of. Whoever creates the mesh adds this, and `ts_materials` adds the material.
///
/// Such a mesh has positions, normals, texture coordinates and vertex colours: tint times baked shade. On solid surfaces their alpha says how
/// wet it is there: 255 is dry, 0 is wet. The mesh is only moved, never turned or scaled: the shaders count on that.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Ground,
    Bark,
    /// Vines that only decorate. The forest merges them with the bark of their cell at the moment, to save draw calls.
    Vine,
    /// Vines that can be grabbed. They have to stand out. Their vertex colours carry the full colour (green stems, orange
    /// flowers), so the texture stays light and neutral.
    GrabVine,
    /// Everything green of a cell in one mesh of cards with holes, moved by the wind. `ts_flora::Leaf` lists the kinds, and the
    /// alpha of the vertex colours is their number / 255. The texture holds the pictures in this order, four in a row. `v` goes
    /// from 0 at the top to 1 at the foot. In the wind twigs move as a whole, while plants of the ground stand still at the foot.
    Leaves,
    /// Plants of the ground in a mesh of their own. The forest puts them into `Leaves` at the moment, to save draw calls.
    Plants,
    /// Planks and ropes of the platforms.
    Planks,
    /// Altars and rocks, also webs, mushrooms, lit windows and lanterns. The vertex colours carry the full colour, so the
    /// texture stays light and neutral.
    Stone,
    /// Wet mud and its pools.
    Mud,
    /// Rusty metal of old machines.
    Metal,
    /// Ponds, floods and streams. The colour of a corner is that of the ground below it, its alpha the depth: 0 stands for -0.85 m (the bank),
    /// 1 for 1.785 m more. Its normal leans by 0.1 for every metre per second of the current. `ts_flora` writes this, `ts_materials` reads it.
    Water,
}

/// This mesh is a simplified one of a distant part of the forest: nobody sees the finest marks of its material. Added by `ts_world` beside
/// [`Surface`], read by `ts_materials`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Coarse;

/// What this machine can do that most cannot. Written by `ts_render` at the start, read by `ts_ui`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    /// The quality *Ultra*.
    pub ultra: bool,
}

/// How far the forest is drawn in detail at the moment. Written by `ts_render` from the settings and the measured speed,
/// followed by `ts_world`, and by everybody who draws many small things.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// Factor for the distances at which things become simpler: 1 on the laptop this game was made on, down to 0.5 on weaker
    /// machines and up to 3 on stronger ones.
    pub reach: f32,
}

impl Default for Detail {
    fn default() -> Self {
        Self { reach: 1.0 }
    }
}

/// Pixels of the 3D image, which can be fewer than those of the window. Written by `ts_render`, for whoever watches the speed.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageSize(pub UVec2);

/// How much of the forest around the camera is built, from 0 to 1. Written by `ts_world` in every frame, after the camera has
/// moved. When the camera has jumped, `ts_ui` keeps the picture dark until everything is there, though not for ever.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Surroundings(pub f32);

impl Default for Surroundings {
    /// Without a forest nothing is missing.
    fn default() -> Self {
        Self(1.0)
    }
}

/// A part of the forest with a name. The game shows the name when the hero enters it for the first time.
#[derive(Clone, Debug)]
pub struct Landmark {
    /// Key of its name, for example `luogo-fangaia`.
    pub name: &'static str,
    pub center: Vec3,
    pub radius: f32,
}

impl Landmark {
    /// A whole part of the forest, with places of its own inside.
    pub fn is_zone(&self) -> bool {
        self.radius > 60.0
    }
}

/// Every vine that can be grabbed. `ts_world` creates and draws them, `ts_player` lets them swing.
#[derive(Resource, Clone, Debug, Default)]
pub struct Vines(pub Vec<Vine>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vine {
    pub anchor: Vec3,
    pub length: f32,
    /// Where the lower end is in this step. The hands of a swinging hero hold it there. At rest it hangs straight below the
    /// anchor.
    pub tip: Vec3,
    /// Leads up along a trunk and is climbed instead of swung.
    pub is_ladder: bool,
    /// Of a ladder.
    pub rungs: Option<Rungs>,
    /// The beam from which a ladder hangs, from end to end.
    pub beam: Option<[Vec3; 2]>,
    before: Vec3,
    shown: Vec3,
}

/// Where hands and feet find hold on a ladder: rung 1 is one step below its upper end, rung 2 two steps, and so on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rungs {
    /// Horizontal, along the rungs, of length 1.
    pub aside: Vec3,
    /// From one rung to the next.
    pub step: f32,
    /// Half the length of a rung.
    pub half: f32,
}

impl Vine {
    pub fn new(anchor: Vec3, length: f32) -> Self {
        let tip = anchor - Vec3::Y * length;
        Self {
            anchor,
            length,
            tip,
            is_ladder: false,
            rungs: None,
            beam: None,
            before: tip,
            shown: tip,
        }
    }

    pub fn ladder(anchor: Vec3, length: f32) -> Self {
        Self {
            is_ladder: true,
            ..Self::new(anchor, length)
        }
    }

    pub fn with_rungs(self, rungs: Rungs) -> Self {
        Self {
            rungs: Some(rungs),
            ..self
        }
    }

    pub fn with_beam(self, beam: [Vec3; 2]) -> Self {
        Self {
            beam: Some(beam),
            ..self
        }
    }

    /// Where the lower end has to be drawn in this frame. It fits the `Transform` of the hero that holds it, [`Self::tip`]
    /// does not.
    pub fn shown(&self) -> Vec3 {
        self.shown
    }
}

pub(crate) fn build(app: &mut App) {
    app.init_resource::<Vines>()
        .init_resource::<Detail>()
        .init_resource::<Surroundings>()
        .init_resource::<Offers>()
        // Also in a pause, as with the bodies.
        .add_systems(FixedFirst, remember)
        .add_systems(
            RunFixedMainLoop,
            show.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
        );
}

fn remember(mut vines: ResMut<Vines>) {
    for vine in &mut vines.0 {
        vine.before = vine.tip;
    }
}

/// Shows every vine between its last two places, as it is done with the bodies.
fn show(fixed: Res<Time<Fixed>>, mut vines: ResMut<Vines>) {
    let share = fixed.overstep_fraction();
    for vine in &mut vines.0 {
        vine.shown = vine.before.lerp(vine.tip, share);
    }
}
