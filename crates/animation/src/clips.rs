//! Recorded movements. `spikes/s7-character/tools` writes them as `assets/characters/<body>.clips`: a head as JSON, then 30
//! poses a second as whole numbers.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::prelude::*;
use serde::Deserialize;
use thiserror::Error;

use crate::pose::{COUNT, JOINTS, Pose, between};

macro_rules! clips {
    ($($value:ident = $name:literal),+ $(,)?) => {
        /// Every clip that the code and `looks.ron` can name. The files hold all of them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
        pub enum Clip { $(#[serde(rename = $name)] $value),+ }

        impl Clip {
            pub const ALL: &'static [Self] = &[$(Self::$value),+];

            pub const fn name(self) -> &'static str {
                match self { $(Self::$value => $name),+ }
            }
        }
    };
}

clips! {
    Idle = "Idle_Loop",
    Walk = "Walk_Loop",
    Jog = "Jog_Fwd_Loop",
    Sprint = "Sprint_Loop",
    JumpStart = "Jump_Start",
    Jump = "Jump_Loop",
    Land = "Jump_Land",
    Roll = "Roll",
    SwordIdle = "Sword_Idle",
    SwordAttack = "Sword_Attack",
    PunchJab = "Punch_Jab",
    PunchCross = "Punch_Cross",
    PistolAim = "Pistol_Aim_Neutral",
    PistolShoot = "Pistol_Shoot",
    SpellEnter = "Spell_Simple_Enter",
    SpellIdle = "Spell_Simple_Idle_Loop",
    SpellShoot = "Spell_Simple_Shoot",
    SpellExit = "Spell_Simple_Exit",
    HitChest = "Hit_Chest",
    HitHead = "Hit_Head",
    Death = "Death01",
    SwimIdle = "Swim_Idle_Loop",
    Talking = "Idle_Talking_Loop",
    Crouch = "Crouch_Idle_Loop",
    Interact = "Interact",
    Dance = "Dance_Loop",
}

/// All clips for one body.
#[derive(Asset, TypePath, Debug)]
pub struct Clips {
    rate: f32,
    /// First pose and number of poses of every clip, in the order of [`Clip::ALL`].
    ranges: Vec<(usize, usize)>,
    poses: Vec<Pose>,
}

#[derive(Deserialize)]
struct Head {
    rate: f32,
    step: f32,
    joints: Vec<String>,
    clips: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    poses: usize,
}

#[derive(Debug, Error)]
pub enum ClipsError {
    #[error("cannot read the clips: {0}")]
    Io(#[from] std::io::Error),
    #[error("the head of the clips is wrong: {0}")]
    Head(#[from] serde_json::Error),
    #[error("these are no clips, or the file is not complete")]
    Broken,
    #[error("the clips move other joints than the program")]
    Joints,
    #[error("the clip {0} is missing")]
    Missing(&'static str),
}

const MAGIC: &[u8] = b"TSCLIPS1";

impl Clips {
    pub fn read(bytes: &[u8]) -> Result<Self, ClipsError> {
        let rest = bytes.strip_prefix(MAGIC).ok_or(ClipsError::Broken)?;
        let (size, rest) = rest.split_first_chunk::<4>().ok_or(ClipsError::Broken)?;
        let (head, rest) = rest
            .split_at_checked(u32::from_le_bytes(*size) as usize)
            .ok_or(ClipsError::Broken)?;
        let head: Head = serde_json::from_slice(head)?;
        if head.joints != JOINTS {
            return Err(ClipsError::Joints);
        }
        let mut numbers = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)));
        let count: usize = head.clips.iter().map(|clip| clip.poses).sum();
        if numbers.len() != count * (3 + 4 * COUNT) || head.clips.iter().any(|clip| clip.poses < 2) {
            return Err(ClipsError::Broken);
        }
        let mut next = || numbers.next().unwrap_or_default();
        let poses = (0..count)
            .map(|_| Pose {
                hips: Vec3::new(next(), next(), next()) * head.step,
                turns: std::array::from_fn(|_| Quat::from_xyzw(next(), next(), next(), next()).normalize()),
            })
            .collect();
        let range = |clip: &Clip| {
            let at = head.clips.iter().position(|entry| entry.name == clip.name());
            let at = at.ok_or(ClipsError::Missing(clip.name()))?;
            let first = head.clips[..at].iter().map(|entry| entry.poses).sum();
            Ok((first, head.clips[at].poses))
        };
        let ranges = Clip::ALL.iter().map(range).collect::<Result<_, ClipsError>>()?;
        Ok(Self {
            rate: head.rate,
            ranges,
            poses,
        })
    }

    pub fn seconds(&self, clip: Clip) -> f32 {
        (self.ranges[clip as usize].1 - 1) as f32 / self.rate
    }

    /// The pose after some seconds. A clip that is over keeps its last pose.
    pub fn at(&self, clip: Clip, seconds: f32) -> Pose {
        let (first, count) = self.ranges[clip as usize];
        let place = (seconds * self.rate).clamp(0.0, (count - 1) as f32);
        let before = (place as usize).min(count - 2);
        let mut pose = self.poses[first + before];
        let after = &self.poses[first + before + 1];
        let share = place - before as f32;
        // Neighbours are close to each other and on the same side, so this is all a blend has to do.
        pose.hips = pose.hips.lerp(after.hips, share);
        for (turn, after) in pose.turns.iter_mut().zip(&after.turns) {
            *turn = between(*turn, *after, share);
        }
        pose
    }

    /// The pose at a share of a clip that begins again and again.
    pub fn around(&self, clip: Clip, share: f32) -> Pose {
        self.at(clip, share.rem_euclid(1.0) * self.seconds(clip))
    }
}

#[derive(Default, TypePath)]
pub struct ClipsLoader;

impl AssetLoader for ClipsLoader {
    type Asset = Clips;
    type Settings = ();
    type Error = ClipsError;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<Clips, ClipsError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Clips::read(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["clips"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_is_refused() {
        assert!(matches!(Clips::read(b"nothing"), Err(ClipsError::Broken)));
        assert!(matches!(Clips::read(b"TSCLIPS1\xff\0\0\0"), Err(ClipsError::Broken)));
        assert!(matches!(Clips::read(b"TSCLIPS1\x02\0\0\0{}"), Err(ClipsError::Head(_))));
    }
}
