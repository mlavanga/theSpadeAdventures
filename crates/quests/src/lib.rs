//! `ts_quests` (pure, no engine dependency): the quests of the village, what counts for them, and where they lead.
//!
//! The state of every quest is in [`Progress`]: `errands`, `follows` and `sap`. The main story, `semi`, is never written there: it follows
//! from the seeds that were found.

use ts_core::{Family, PersonId, Progress};

/// The first lesson.
pub const LESSON: &str = "passi";
/// The main story.
pub const SEEDS: &str = "semi";

/// Something that somebody asks the hero to do. All names are names of texts, except the first one, which is stored.
#[derive(Clone, Debug)]
pub struct Quest {
    pub name: &'static str,
    pub giver: PersonId,
    pub title: &'static str,
    /// Experience.
    pub worth: u32,
    pub gift: Option<&'static str>,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub what: What,
    pub says: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// To the one who gave the quest.
    Talk,
    Climb,
    Swing,
    /// This superpower: 0 or 1.
    Cast(u8),
    Defeat(Family, u32),
    /// So many different vines without the ground of the forest in between.
    Chain(u32),
    /// Rest at so many different altars.
    Altars(u32),
    /// Get to the place with this name.
    Reach(&'static str),
    /// Defeat so many lords of the zones.
    Lords(u32),
}

/// A quest that is not finished yet, at its present task.
#[derive(Clone, Copy, Debug)]
pub struct Open {
    pub quest: &'static Quest,
    pub task: usize,
    /// How much of the task is done, and how much it asks for.
    pub count: u32,
    pub of: u32,
}

/// Where the compass leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    None,
    Person(PersonId),
    /// The nearest one.
    Ladder,
    /// The nearest one to swing on.
    Vine,
    /// The nearest one that was not found.
    Seed,
    Heart,
    /// The nearest one without a bit here.
    Altars(u32),
    /// The landmark with this name.
    Place(&'static str),
}

/// Every quest except the main story.
pub fn quests() -> &'static [Quest] {
    &[]
}

/// The quests that somebody has asked this hero to do, in the order of [`quests`].
pub fn open(progress: &Progress) -> impl Iterator<Item = Open> {
    quests().iter().filter_map(|quest| {
        let errand = progress
            .errand(quest.name)
            .filter(|errand| errand.step != ts_core::Errand::DONE)?;
        let task = usize::from(errand.step);
        let of = match quest.tasks.get(task)?.what {
            What::Defeat(_, of) | What::Chain(of) | What::Altars(of) | What::Lords(of) => of,
            _ => 1,
        };
        Some(Open {
            quest,
            task,
            count: errand.count,
            of,
        })
    })
}

/// The quest that the compass shows, or `None` for the main story.
pub fn followed(progress: &Progress) -> Option<Open> {
    let name = progress.follows.as_deref()?;
    open(progress).find(|open| open.quest.name == name)
}

pub fn goal(progress: &Progress) -> Goal {
    if progress.is_won {
        Goal::None
    } else if progress.seed_count() >= ts_core::SEEDS {
        Goal::Heart
    } else {
        Goal::Seed
    }
}

/// Whether this person lives in the village. The hero cannot meet himself.
pub fn is_here(progress: &Progress, person: PersonId) -> bool {
    person.hero() != Some(progress.hero)
}

/// Whether the forest looks and sounds as if this quest was done. That of the hero himself does not exist, and its change is there from the
/// beginning.
pub fn is_settled(progress: &Progress, quest: &str) -> bool {
    let giver = quests()
        .iter()
        .find(|known| known.name == quest)
        .map(|known| known.giver);
    progress.has_finished(quest) || giver.is_some_and(|giver| !is_here(progress, giver))
}

#[cfg(test)]
mod tests {
    use ts_core::{Difficulty, HeroId};

    use super::*;

    #[test]
    fn the_compass_leads_through_the_main_story() {
        let mut progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
        assert_eq!(goal(&progress), Goal::Seed);
        progress.seeds_found = 0b111;
        assert_eq!(goal(&progress), Goal::Heart);
        progress.is_won = true;
        assert_eq!(goal(&progress), Goal::None);
    }

    #[test]
    fn nobody_meets_himself() {
        let progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
        assert!(!is_here(&progress, PersonId::Ambra));
        assert!(is_here(&progress, PersonId::Toro) && is_here(&progress, PersonId::Mirta));
    }
}
