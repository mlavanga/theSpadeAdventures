//! What the people of the village say, page by page, and what the answers lead to.

use serde::Deserialize;
use ts_core::{PersonId, Progress};
use ts_i18n::key;

use crate::data::{Known, Text};
use crate::{Event, News, accept, finish, happen, now, people};

/// Somebody of the village.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Villager {
    pub id: PersonId,
    /// Where he stands: metres from the place where a new game begins, and degrees to the right of the way that the hero looks there.
    pub away: f32,
    pub turn: f32,
    pub(crate) scenes: Vec<Scene>,
}

impl Villager {
    /// Whether there is something to say whatever has happened.
    pub(crate) fn always_talks(&self) -> bool {
        self.scenes.last().is_some_and(|scene| scene.when.is_empty())
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// All of them have to hold.
    pub when: Vec<When>,
    pub says: Vec<Text>,
    #[serde(default)]
    pub answers: Vec<Choice>,
    /// The answer of whoever skips the rest. `None`: the last one.
    #[serde(default)]
    pub esc: Option<Text>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum When {
    /// This quest is open at this task.
    Step(Known, u8),
    Done(Known),
    /// So many ancient seeds have been found, or more.
    Seeds(u8),
    Won,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub says: Text,
    #[serde(default)]
    pub does: Deed,
    /// What is said to this answer.
    #[serde(default)]
    pub then: Vec<Text>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub enum Deed {
    #[default]
    Nothing,
    Accept(Known),
    Finish(Known),
}

impl When {
    fn holds(self, progress: &Progress) -> bool {
        match self {
            Self::Step(quest, step) => now(progress, quest.0).is_some_and(|now| now.step == usize::from(step)),
            Self::Done(quest) => progress.has_finished(quest.0.name),
            Self::Seeds(seeds) => progress.seed_count() >= seeds,
            Self::Won => progress.is_won,
        }
    }
}

impl Scene {
    fn skipped(&self) -> Option<&Choice> {
        let is_named = |choice: &&Choice| self.esc.is_some_and(|esc| esc.name() == choice.says.name());
        self.answers.iter().find(is_named).or(self.answers.last())
    }
}

/// Somebody of the village talks to the hero. `ts_story` shows every page as a `ts_contracts::Speech` and passes the answers on. Nothing
/// happens before it is over: whoever leaves the game in the middle hears it again.
#[derive(Clone, Copy, Debug)]
pub struct Conversation {
    who: PersonId,
    scene: &'static Scene,
    /// The answer that was chosen: now its own lines are said.
    chosen: Option<&'static Choice>,
    line: usize,
}

impl Conversation {
    /// The first page of what this person has to say at the moment.
    pub fn begin(progress: &Progress, who: PersonId) -> Self {
        let mut scenes = people()
            .iter()
            .filter(|person| person.id == who)
            .flat_map(|person| &person.scenes);
        let scene = scenes.find(|scene| scene.when.iter().all(|when| when.holds(progress)));
        Self {
            who,
            scene: scene.expect("the last scene has no conditions"),
            chosen: None,
            line: 0,
        }
    }

    pub fn who(&self) -> PersonId {
        self.who
    }

    fn lines(&self) -> &'static [Text] {
        self.chosen.map_or(&self.scene.says, |choice| &choice.then)
    }

    fn is_last_line(&self) -> bool {
        self.line + 1 >= self.lines().len()
    }

    /// Whether the player has to choose on this page.
    fn asks(&self) -> bool {
        self.chosen.is_none() && self.is_last_line() && !self.scene.answers.is_empty()
    }

    /// Name of the text of this page.
    pub fn text(&self) -> &'static str {
        self.lines().get(self.line).map_or("", |line| line.name())
    }

    /// Names of the answers of this page, the usual one first. Never empty.
    pub fn answers(&self) -> Vec<&'static str> {
        if self.asks() {
            self.scene.answers.iter().map(|choice| choice.says.name()).collect()
        } else if self.is_last_line() {
            vec![key!("risposta-ciao").name()]
        } else {
            vec![key!("risposta-avanti").name()]
        }
    }

    /// The player gives the answer with this number, or skips the rest with `u8::MAX` (`ts_contracts::Answer::SKIP`).
    ///
    /// `None`: it goes on, with another page or, if there is no such answer, with the same one. `Some`: it is over, and this has come of
    /// it. Skipping loses only words: what the hero gets he gets, and nothing is accepted that he has not read.
    pub fn answer(&mut self, progress: &mut Progress, answer: u8) -> Option<Vec<News>> {
        if answer == u8::MAX {
            self.chosen = self.chosen.or_else(|| self.scene.skipped());
            return Some(self.end(progress));
        }
        if self.asks() {
            let choice = self.scene.answers.get(usize::from(answer))?;
            (self.chosen, self.line) = (Some(choice), 0);
            if !choice.then.is_empty() {
                return None;
            }
        } else if answer > 0 {
            return None;
        } else if !self.is_last_line() {
            self.line += 1;
            return None;
        }
        Some(self.end(progress))
    }

    fn end(&self, progress: &mut Progress) -> Vec<News> {
        let does = self.chosen.map(|choice| choice.does).unwrap_or_default();
        let mut news = Vec::new();
        // A quest that ends here does not go on first, and nobody has talked yet about one that begins here.
        if let Deed::Finish(quest) = does {
            news.extend(finish(progress, quest.0));
        }
        news.extend(happen(progress, Event::Talked(self.who)));
        if let Deed::Accept(quest) = does {
            news.extend(accept(progress, quest.0));
        }
        news
    }
}
