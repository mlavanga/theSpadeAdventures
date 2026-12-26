//! What the people of the village say, page by page, and what the answers lead to.

use serde::Deserialize;
use ts_core::{EnemyKind, PersonId, Progress};
use ts_i18n::key;

use crate::data::{Known, Text};
use crate::{
    Event, LORDS, News, Quest, accept, finish, happen, is_just_won, is_news, note_said, now, people, quests, request,
    tell, welcome,
};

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
    /// Neither of the two: the hero has never taken it on.
    New(Known),
    /// The hero carries so many ancient seeds, or more. After the ending they are planted.
    Seeds(u8),
    Won,
    /// The same, and Mirta has not talked to the hero since. What stands behind a scene with this is heard the next time.
    JustWon,
    /// So many lords of the zones have fallen, or more.
    Lords(u8),
    /// This lord has not fallen yet.
    Lives(EnemyKind),
    /// This lord has fallen, the hero was asked to defeat the lords, and nobody has spoken of it in a scene like this yet.
    Fell(EnemyKind),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// It is offered if all of them hold.
    #[serde(default)]
    pub when: Vec<When>,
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
            Self::New(quest) => now(progress, quest.0).is_none() && !progress.has_finished(quest.0.name),
            Self::Seeds(seeds) => !progress.is_won && progress.seed_count() >= seeds,
            Self::Won => progress.is_won,
            Self::JustWon => is_just_won(progress),
            Self::Lords(lords) => progress.bosses_defeated.count_ones() >= lords.into(),
            Self::Lives(lord) => !progress.has_beaten(lord),
            Self::Fell(lord) => is_news(progress, lord),
        }
    }
}

fn all_hold(when: &[When], progress: &Progress) -> bool {
    when.iter().all(|when| when.holds(progress))
}

/// Somebody of the village talks to the hero. `ts_story` shows every page as a `ts_contracts::Speech` and passes the answers on. Nothing
/// happens before it is over: whoever leaves the game in the middle hears it again.
#[derive(Clone, Debug)]
pub struct Conversation {
    who: PersonId,
    scene: &'static Scene,
    /// What there is to choose.
    choices: Vec<&'static Choice>,
    /// The answer that was chosen: now its own lines are said.
    chosen: Option<&'static Choice>,
    line: usize,
    /// The player has read what is asked at the end.
    was_asked: bool,
}

impl Conversation {
    /// The first page of what this person has to say at the moment.
    pub fn begin(progress: &Progress, who: PersonId) -> Self {
        let mut scenes = people()
            .iter()
            .filter(|person| person.id == who)
            .flat_map(|person| &person.scenes);
        let scene = scenes.find(|scene| all_hold(&scene.when, progress));
        let scene = scene.expect("the last scene has no conditions");
        let choices = scene.answers.iter().filter(|choice| all_hold(&choice.when, progress));
        Self {
            who,
            scene,
            choices: choices.collect(),
            chosen: None,
            line: 0,
            was_asked: false,
        }
    }

    pub fn who(&self) -> PersonId {
        self.who
    }

    /// Whether the hero can accept this quest at the end.
    pub(crate) fn offers(&self, quest: &Quest) -> bool {
        let mut choices = self.choices.iter();
        choices.any(|choice| matches!(choice.does, Deed::Accept(offered) if offered.0.name == quest.name))
    }

    fn lines(&self) -> &'static [Text] {
        self.chosen.map_or(&self.scene.says, |choice| &choice.then)
    }

    fn is_last_line(&self) -> bool {
        self.line + 1 >= self.lines().len()
    }

    /// Whether the player has to choose on this page.
    fn asks(&self) -> bool {
        self.chosen.is_none() && self.is_last_line() && !self.choices.is_empty()
    }

    /// The answer of whoever does not want to hear the rest.
    fn skipped(&self) -> Option<&'static Choice> {
        let esc = self.scene.esc.map(Text::name);
        let named = self.choices.iter().find(|choice| Some(choice.says.name()) == esc);
        named.or(self.choices.last()).copied()
    }

    /// Name of the text of this page.
    pub fn text(&self) -> &'static str {
        self.lines().get(self.line).map_or("", |line| line.name())
    }

    /// Names of the answers of this page, the usual one first. Never empty.
    pub fn answers(&self) -> Vec<&'static str> {
        if self.asks() {
            self.choices.iter().map(|choice| choice.says.name()).collect()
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
        self.was_asked |= self.asks();
        if answer == u8::MAX {
            self.chosen = self.chosen.or_else(|| self.skipped());
            return Some(self.end(progress));
        }
        if self.asks() {
            let choice = *self.choices.get(usize::from(answer))?;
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
        for when in &self.scene.when {
            if let When::Fell(lord) = when {
                tell(progress, *lord);
            }
        }
        if self.who == PersonId::Mirta {
            welcome(progress);
            if self.was_asked && quests().iter().any(|quest| quest.name == LORDS && self.offers(quest)) {
                note_said(progress, request(progress));
            }
        }
        if let Deed::Accept(quest) = does {
            news.extend(accept(progress, quest.0));
        }
        news
    }
}
