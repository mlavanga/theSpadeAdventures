//! `ts_quests` (pure, no engine dependency): the quests of the village, what counts for them, where they lead, and what the people say.
//!
//! - The next quest: an entry in `assets/data/quests.ron`, the scenes of its giver in `people.ron`, their words in
//!   `assets/i18n/it/dialoghi.ftl`, and for a gift its value in `rules.ron`.
//! - The next thing that somebody can ask for: a value of [`What`], the [`Event`] that counts for it (`What::hears`), and where the compass
//!   leads meanwhile ([`goal`]).
//! - The next person: `ts_core::PersonId` and an entry in `people.ron`.
//! - The next lord of a zone: his bit in `ts_core::EnemyKind::lord`, and at its place in [`Lords`] an entry in `quests.ron`.
//!
//! The state of every quest is in [`Progress`]: `errands` and `follows`. The main story, `semi`, is never written there: it follows
//! from the seeds that were found. What this program does not know in a saved game is passed over and kept.
//!
//! For `ts_story`: [`begin`] whenever a game starts, [`happen`] for every [`Event`], a [`Conversation`] when the hero talks to somebody,
//! and [`follow`] when the player chooses a quest. Experience, flasks, sounds and saving follow from the [`News`]. What the forest itself
//! says about the [`Lords`] is in [`lords`].
//!
//! Whoever shows what is to be done asks [`open`], [`followed`] and [`goal`]. `follows` alone does not say what the compass shows: after the
//! ending that is whatever is left.

mod data;
mod talk;

#[cfg(test)]
mod tests;

use serde::Deserialize;
use ts_core::{EnemyKind, Errand, Family, PersonId, Progress};

pub use data::{lords, people, quests};
pub use talk::{Conversation, Villager};

/// The first lesson.
pub const LESSON: &str = "passi";
/// The main story.
pub const SEEDS: &str = "semi";
/// The one for whoever wants to fight the lords of the zones. The story does without it.
pub const LORDS: &str = "signori";

/// Something that somebody asks the hero to do. All names are names of texts, except the first one, which is stored.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quest {
    pub name: &'static str,
    pub giver: PersonId,
    #[serde(deserialize_with = "data::text")]
    pub title: &'static str,
    /// Experience.
    pub worth: u32,
    /// What the hero keeps. The text that says what it does has the same name with `-effetto` behind it.
    #[serde(default, deserialize_with = "data::text_if_any")]
    pub gift: Option<&'static str>,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub what: What,
    #[serde(deserialize_with = "data::text")]
    pub says: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum What {
    /// To the one who gave the quest.
    Talk,
    Climb,
    Swing,
    /// This superpower: 0 or 1.
    Cast(u8),
    /// After the ending nobody attacks any more, so this counts as done.
    Defeat(Family, u32),
    /// So many different vines without the ground of the forest in between.
    Chain(u32),
    /// Rest at so many different altars. The saved game keeps one bit for each of them.
    Altars(u32),
    /// Get to the place with this name.
    Reach(#[serde(deserialize_with = "data::text")] &'static str),
    /// Defeat so many lords of the zones, before or after it was asked. `Progress` knows who has fallen. The count of the quest keeps one bit
    /// for each of them of whose end the giver has spoken ([`talk::When::Fell`]).
    Lords(u32),
}

/// The lords of the zones: where they are, and what the forest says about them, whether somebody has asked for them or not. All lines are names
/// of texts, one said after the other.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lords {
    /// Metres from the edge of an arena: from here on the hero is warned, and from here on no more, because he has no time to read.
    pub near: f32,
    pub silent: f32,
    /// Seconds from one line to the next.
    pub apart: f32,
    /// Seconds from the fall of a lord, from the first seed, or from the start of a game with a seed, to the first line about it. Something
    /// else is said at once.
    pub pause: f32,
    /// By the numbers of [`EnemyKind::lord`].
    pub each: Vec<Lord>,
    /// Mirta wants to speak of them: after the first seed, and after the ending.
    #[serde(deserialize_with = "data::text")]
    pub mirta_asks: &'static str,
    /// The last one of them has fallen.
    #[serde(deserialize_with = "data::text")]
    pub none_left: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lord {
    /// The landmark where he waits.
    #[serde(deserialize_with = "data::text")]
    pub arena: &'static str,
    /// To whoever comes near for the first time.
    #[serde(deserialize_with = "data::texts")]
    pub before: Vec<&'static str>,
    /// When he has fallen.
    #[serde(deserialize_with = "data::texts")]
    pub after: Vec<&'static str>,
}

/// Something that the hero does. It counts for every open quest that is waiting for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    // What happens at one moment is reported once.
    /// He has talked to this person to the end. A [`Conversation`] reports it itself.
    Talked(PersonId),
    /// He has left a vine on which he was swinging.
    Swung,
    /// He has cast this superpower: 0 or 1.
    Cast(u8),
    /// He has defeated somebody of this family, a lord as well.
    Defeated(Family),

    // What lasts may be reported in every step. So it counts at once for a quest that begins or goes on meanwhile.
    /// He stands high up in the trees.
    Climbed,
    /// So many different vines lie behind him since he last stood on the ground of the forest: 0 as soon as he touches it.
    Chained(u32),
    /// He rests at the altar with this number in `ts_contracts::Places`.
    Rested(usize),
    /// He is at the landmark with this name.
    At(&'static str),
    /// He goes his own way, far from the village or with an ancient seed: the first lesson is over.
    Left,
}

/// What has become of a quest. Whoever gets it saves the game.
#[derive(Clone, Copy, Debug)]
pub enum News {
    /// Somebody has asked the hero to do it. The compass shows it at once, except during the first lesson.
    Begun(&'static Quest),
    /// Its next task.
    Further(&'static Quest),
    /// It is time for its reward: experience, full flasks, and the gift, which works by itself (`ts_rules::boon`).
    Finished(&'static Quest),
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

impl Open {
    pub fn what(&self) -> What {
        self.quest.tasks[self.task].what
    }

    /// Name of the text that says what is to be done now. Its values are `fatti` and `tutti`: [`Open::count`] and [`Open::of`].
    pub fn says(&self) -> &'static str {
        self.quest.tasks[self.task].says
    }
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
    /// The nearest of the landmarks with these names, except those that have a bit here: arenas whose lord still lives.
    Places(&'static [&'static str], u32),
}

/// What an event means for a task.
enum Effect {
    Nothing,
    /// This is counted from now on.
    Count(u32),
    Done,
}

impl What {
    /// How often it has to be done.
    fn of(self) -> u32 {
        match self {
            Self::Defeat(_, of) | Self::Chain(of) | Self::Altars(of) | Self::Lords(of) => of,
            _ => 1,
        }
    }

    /// How much of it is done, if the saved game has this count.
    fn done(self, count: u32, progress: &Progress) -> u32 {
        let done = match self {
            Self::Defeat(_, of) if progress.is_won => of,
            Self::Defeat(..) | Self::Chain(_) => count,
            Self::Altars(_) => count.count_ones(),
            Self::Lords(_) => progress.bosses_defeated.count_ones(),
            // At once or not at all.
            _ => 0,
        };
        done.min(self.of())
    }

    fn is_done(self, count: u32, progress: &Progress) -> bool {
        self.done(count, progress) == self.of()
    }

    /// `giver` has given the quest, and `count` was counted so far, which is not enough yet.
    fn hears(self, event: Event, giver: PersonId, count: u32) -> Effect {
        let is_done = match (self, event) {
            (Self::Defeat(family, _), Event::Defeated(beaten)) if family == beaten => {
                return Effect::Count(count + 1);
            }
            (Self::Chain(_), Event::Chained(vines)) => return Effect::Count(vines),
            (Self::Altars(_), Event::Rested(altar)) => {
                let bit = u32::try_from(altar).ok().and_then(|altar| 1_u32.checked_shl(altar));
                return Effect::Count(count | bit.unwrap_or(0));
            }
            (Self::Talk, Event::Talked(who)) => who == giver,
            (Self::Climb, Event::Climbed) | (Self::Swing, Event::Swung) => true,
            (Self::Cast(slot), Event::Cast(cast)) => slot == cast,
            (Self::Reach(place), Event::At(here)) => place == here,
            _ => false,
        };
        if is_done { Effect::Done } else { Effect::Nothing }
    }
}

/// Where a quest is at the moment.
struct Now {
    step: usize,
    task: &'static Task,
    count: u32,
}

/// `None` for a quest that is not open: a finished one, one of the hero himself, one at a task that does not exist. Tasks for which
/// nothing is left to do are passed over.
fn now(progress: &Progress, quest: &'static Quest) -> Option<Now> {
    let errand = progress
        .errand(quest.name)
        .filter(|errand| errand.step != Errand::DONE && is_here(progress, quest.giver))?;
    let at = |step: usize, count| quest.tasks.get(step).map(|task| Now { step, task, count });
    let mut now = at(errand.step.into(), errand.count)?;
    while now.task.what.is_done(now.count, progress) {
        now = at(now.step + 1, 0)?;
    }
    Some(now)
}

/// Whether the giver would ask the hero for this quest if they talked now.
fn is_offered(progress: &Progress, quest: &str) -> bool {
    let quest = quests().iter().find(|known| known.name == quest);
    quest.is_some_and(|quest| Conversation::begin(progress, quest.giver).offers(quest))
}

/// Whether somebody has asked this hero to do it, and it is not finished yet.
fn is_open(progress: &Progress, quest: &str) -> bool {
    open(progress).any(|open| open.quest.name == quest)
}

/// The quest that asks for the lords of the zones at the moment.
fn hunt(progress: &Progress) -> Option<(&'static Quest, Now)> {
    quests().iter().find_map(|quest| {
        let now = now(progress, quest)?;
        matches!(now.task.what, What::Lords(_)).then_some((quest, now))
    })
}

/// Whether this lord has fallen, somebody has asked the hero for all of them, and has not spoken of this one yet.
fn is_news(progress: &Progress, lord: EnemyKind) -> bool {
    let is_told = |(_, now): (_, Now)| lord.lord().is_some_and(|lord| now.count & (1 << lord) != 0);
    progress.has_beaten(lord) && hunt(progress).is_some_and(|hunt| !is_told(hunt))
}

/// The giver has spoken of the end of this lord.
fn tell(progress: &mut Progress, lord: EnemyKind) {
    if let (Some((quest, now)), Some(lord)) = (hunt(progress), lord.lord()) {
        note(progress, quest.name, now.step as u8, now.count | (1 << lord));
    }
}

/// What Mirta has said to the hero, a bit for each. The saved game has no place of its own for that. So the count of her lesson keeps it, which is
/// over before there is anything of this kind and counts nothing any more.
mod said {
    /// Thanks for the heart of the forest, which burns again
    pub const THANKS: u32 = 1;
    /// What she wants from him: that he fights the lords. She asks once more after the ending.
    pub const REQUEST: u32 = 2;
    pub const REQUEST_AFTER_THE_ENDING: u32 = 4;
}

fn has_said(progress: &Progress, what: u32) -> bool {
    let lesson = progress.errand(LESSON);
    lesson.is_some_and(|lesson| lesson.step == Errand::DONE && lesson.count & what != 0)
}

fn note_said(progress: &mut Progress, what: u32) {
    let lesson = progress.errand(LESSON).filter(|lesson| lesson.step == Errand::DONE);
    if let Some(count) = lesson.map(|lesson| lesson.count | what) {
        note(progress, LESSON, Errand::DONE, count);
    }
}

/// Whether the heart of the forest burns again and Mirta has not talked to the hero since.
fn is_just_won(progress: &Progress) -> bool {
    progress.is_won && progress.has_finished(LESSON) && !has_said(progress, said::THANKS)
}

/// Mirta has talked to the hero. From now on the ending is no news to her.
fn welcome(progress: &mut Progress) {
    if progress.is_won {
        note_said(progress, said::THANKS);
    }
}

fn request(progress: &Progress) -> u32 {
    if progress.is_won {
        said::REQUEST_AFTER_THE_ENDING
    } else {
        said::REQUEST
    }
}

/// Whether Mirta would ask the hero to fight the lords if they talked now, and has not done so yet. Whoever has put her off knows what she wants.
pub fn is_wanted_by_mirta(progress: &Progress) -> bool {
    !has_said(progress, request(progress)) && is_offered(progress, LORDS)
}

/// Writes down how far the quest with this name is.
fn note(progress: &mut Progress, quest: &str, step: u8, count: u32) {
    match progress.errands.iter_mut().find(|errand| errand.name == quest) {
        Some(errand) => (errand.step, errand.count) = (step, count),
        None => progress.errands.push(Errand {
            name: quest.into(),
            step,
            count,
        }),
    }
}

fn accept(progress: &mut Progress, quest: &'static Quest) -> Option<News> {
    if progress.has_finished(quest.name) || now(progress, quest).is_some() {
        return None;
    }
    // Whoever is still learning how to climb is not led away from it. The new quest waits on his sheet, where he can choose it.
    if !is_open(progress, LESSON) {
        progress.follows = Some(quest.name.into());
    }
    note(progress, quest.name, 0, 0);
    Some(News::Begun(quest))
}

fn finish(progress: &mut Progress, quest: &'static Quest) -> Option<News> {
    if progress.has_finished(quest.name) {
        return None;
    }
    note(progress, quest.name, Errand::DONE, 0);
    // The compass goes back to the story. After the first lesson it always does: Mirta says that the golden sign leads to the first seed.
    if quest.name == LESSON || progress.follows.as_deref() == Some(quest.name) {
        progress.follows = None;
    }
    Some(News::Finished(quest))
}

/// A game starts, a new one or a saved one. As long as no seed was found, Mirta is waiting for the hero with the first lesson, unless he
/// has finished it.
pub fn begin(progress: &mut Progress) {
    if progress.seeds_found == 0
        && !progress.is_won
        && let Some(lesson) = quests().iter().find(|quest| quest.name == LESSON)
    {
        accept(progress, lesson);
    }
}

/// Counts what the hero has done for every quest that is waiting for it.
pub fn happen(progress: &mut Progress, event: Event) -> Vec<News> {
    let mut news = Vec::new();
    for quest in quests() {
        let Some(now) = now(progress, quest) else { continue };
        let what = now.task.what;
        let (step, count) = match what.hears(event, quest.giver, now.count) {
            Effect::Nothing => (now.step, now.count),
            Effect::Count(count) if !what.is_done(count, progress) => (now.step, count),
            _ => (now.step + 1, 0),
        };
        if step == quest.tasks.len() || (event == Event::Left && quest.name == LESSON) {
            news.extend(finish(progress, quest));
            continue;
        }
        // It may have moved by itself since the last event.
        let was = progress.errand(quest.name).map_or(0, |errand| errand.step);
        let step = step as u8;
        note(progress, quest.name, step, count);
        if step != was {
            news.push(News::Further(quest));
        }
    }
    news
}

/// The compass shows this quest from now on: one that is open, or the main story ([`SEEDS`]).
pub fn follow(progress: &mut Progress, quest: &str) {
    if is_open(progress, quest) {
        progress.follows = Some(quest.into());
    } else if quest == SEEDS {
        progress.follows = None;
    }
}

/// The quests that somebody has asked this hero to do, in the order of [`quests`].
pub fn open(progress: &Progress) -> impl Iterator<Item = Open> {
    quests().iter().filter_map(|quest| {
        let now = now(progress, quest)?;
        Some(Open {
            quest,
            task: now.step,
            count: now.task.what.done(now.count, progress),
            of: now.task.what.of(),
        })
    })
}

/// The quest that the compass shows, or `None` for the main story. After the ending that has nothing more to show. So then it is the first
/// quest that is left, unless the player has chosen another one.
pub fn followed(progress: &Progress) -> Option<Open> {
    let chosen = progress.follows.as_deref();
    let chosen = open(progress).find(|open| Some(open.quest.name) == chosen);
    chosen.or_else(|| open(progress).next().filter(|_| progress.is_won))
}

pub fn goal(progress: &Progress) -> Goal {
    let Some((quest, now)) = followed(progress).and_then(|open| Some((open.quest, now(progress, open.quest)?))) else {
        return match progress.seed_count() {
            _ if progress.is_won => Goal::None,
            seeds if seeds >= ts_core::SEEDS => Goal::Heart,
            _ => Goal::Seed,
        };
    };
    match now.task.what {
        What::Talk => Goal::Person(quest.giver),
        What::Climb => Goal::Ladder,
        What::Swing | What::Chain(_) => Goal::Vine,
        What::Cast(_) => Goal::None,
        What::Defeat(family, _) => data::home(family).map_or(Goal::None, Goal::Place),
        What::Altars(_) => Goal::Altars(now.count),
        What::Reach(place) => Goal::Place(place),
        What::Lords(_) => Goal::Places(data::arenas(), progress.bosses_defeated.into()),
    }
}

/// Whether this person lives in the village. The hero cannot meet himself.
pub fn is_here(progress: &Progress, person: PersonId) -> bool {
    person.hero() != Some(progress.hero)
}

/// Whether the forest looks and sounds as if this quest was done. That of the hero himself does not exist, and its change is there from the
/// beginning. When the heart of the forest burns again, everything has come right, except what the hero is still asked to do.
pub fn is_settled(progress: &Progress, quest: &str) -> bool {
    let Some(quest) = quests().iter().find(|known| known.name == quest) else {
        return false;
    };
    let is_healed = progress.is_won && now(progress, quest).is_none();
    progress.has_finished(quest.name) || !is_here(progress, quest.giver) || is_healed
}
