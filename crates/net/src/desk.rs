//! Decides what is sent to the store, when, and what the game hears about it. It knows neither the engine nor a network, so everything can be
//! tried step by step.
//!
//! One request at a time; the newest state waits and replaces an older one that is still waiting. What fails is tried again with growing
//! pauses. A game of another device is never replaced without a question.

use serde::Serialize;
use serde::de::DeserializeOwned;
use ts_contracts::{Cause, SaveTrouble, Saving};
use ts_save::{Document, Reading, Schema, Slot, Trouble, Unreadable, Written};

/// Seconds between attempts: the first pause, which doubles each time, and the longest one.
const PAUSES: (f32, f32) = (2.0, 30.0);
/// So many seconds of a running game are lost at most if it ends and nobody has said so. Safari tells its page nothing when somebody quits it,
/// and an empty battery tells nobody anything.
const UNSTORED: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    Read(Slot),
    Write {
        slot: Slot,
        /// Only if this is still the revision of the slot. `None`: in any case.
        based_on: Option<u64>,
        document: Document,
    },
}

#[derive(Clone, Debug)]
pub enum Answer {
    Read(Reading),
    Written(Written),
    /// No answer, or one that says that the store does not work. The request may have done its work all the same.
    Nothing(String),
}

/// What happens if another device has changed the slot meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The player decides.
    Ask,
    /// The last one to write is right.
    LastWins,
}

/// Everything about one slot.
pub struct Desk<T: 'static> {
    slot: Slot,
    schema: Schema<T>,
    rule: Rule,
    /// What lies in the slot, as far as anybody here knows, and its revision. `None` until the first answer.
    stored: Option<T>,
    seen: Option<u64>,
    /// The revision that the menu shows.
    shown: Option<u64>,
    /// The revision that may be replaced, because the player knew it when this game began.
    agreed: Option<u64>,
    /// The game as it is now. A page that closes stores it.
    now: Option<T>,
    /// Has to be stored next.
    waiting: Option<T>,
    underway: Option<Underway<T>>,
    /// The last attempt without an answer. It may lie in the slot.
    lost: Option<(Document, T)>,
    saving: Saving,
    /// What was wrong with what lay in the slot.
    trouble: SaveTrouble,
    /// Seconds until the next attempt, and how long the pause after that one will be.
    pause: f32,
    next_pause: f32,
    /// Seconds for which nothing of the running game has been stored.
    unstored: f32,
    /// A newer version of the game has written what is there. This one leaves it alone.
    is_closed: bool,
    has_news: bool,
    is_in_game: bool,
    /// From the choice in the menu until the end of the game.
    is_playing: bool,
    /// Somebody may have changed the slot since this one looked.
    is_stale: bool,
}

enum Underway<T> {
    Reading,
    Writing(Document, T),
}

impl<T: Clone + PartialEq + Serialize + DeserializeOwned> Desk<T> {
    pub fn new(slot: Slot, schema: Schema<T>, rule: Rule) -> Self {
        Self {
            slot,
            schema,
            rule,
            stored: None,
            seen: None,
            shown: None,
            agreed: None,
            now: None,
            waiting: None,
            underway: None,
            lost: None,
            saving: Saving::Idle,
            trouble: SaveTrouble::None,
            pause: 0.0,
            next_pause: PAUSES.0,
            unstored: 0.0,
            is_closed: false,
            has_news: false,
            is_in_game: false,
            is_playing: false,
            is_stale: false,
        }
    }

    /// How saving goes. A question that comes up between the choice in the menu and the beginning of the game waits until then: behind the
    /// curtain nobody could answer it.
    pub fn saving(&self) -> Saving {
        if self.saving == Saving::Conflict && self.is_playing && !self.is_in_game {
            Saving::Busy
        } else {
            self.saving
        }
    }

    pub fn trouble(&self) -> SaveTrouble {
        self.trouble
    }

    /// Whether the first question has been answered, be it by nobody.
    pub fn is_asked(&self) -> bool {
        self.seen.is_some() || self.is_closed || self.next_pause > PAUSES.0
    }

    /// Whether somebody has looked into the slot, even if nothing lies there.
    pub fn is_read(&self) -> bool {
        self.seen.is_some()
    }

    /// Whether nothing is on its way and nothing can be sent now. A program that ends waits for it, a page cannot.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn is_quiet(&self) -> bool {
        self.underway.is_none() && (self.waiting.is_none() || self.pause > 0.0 || self.is_closed)
    }

    /// What the player would go on with, each time it has changed. Call it after everything that a frame changes, so that the menu never shows
    /// a game that is out of date.
    pub fn news(&mut self) -> Option<Option<T>> {
        std::mem::take(&mut self.has_news).then(|| {
            self.shown = self.seen;
            self.newest().cloned()
        })
    }

    /// The state that is to be stored counts from the first moment, whether it waits, is on its way or cannot be stored. During a conflict
    /// there is none, and what lies in the slot is the game of the other device.
    fn newest(&self) -> Option<&T> {
        let underway = match &self.underway {
            Some(Underway::Writing(_, value)) => Some(value),
            _ => None,
        };
        self.waiting.as_ref().or(underway).or(self.stored.as_ref())
    }

    /// `is_chosen`: the player has just decided which game to play. It begins a moment later, behind the curtain. The decision was about what
    /// the menu has shown, so that may be replaced from now on, but nothing that somebody else stores meanwhile. It also ends an open
    /// question, unless that has come up just now and nobody has read it. Call it before [`Self::news`].
    pub fn play(&mut self, is_in_game: bool, is_chosen: bool) {
        if self.is_in_game && !is_in_game {
            self.is_playing = false;
        } else if is_chosen || (is_in_game && !self.is_playing) {
            self.is_playing = true;
            self.is_stale = false;
            self.agreed = self.shown;
            if self.saving == Saving::Conflict && self.shown == self.seen {
                self.saving = Saving::Idle;
            }
        }
        self.is_in_game = is_in_game;
    }

    /// The player comes back to this page and may have played on another device meanwhile. In the menu only the newest game counts.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn look_again(&mut self) {
        if !self.is_playing {
            self.is_stale = true;
            self.pause = 0.0;
        }
    }

    /// Remembers the state that [`Self::hurry`] would store. Called in every frame.
    pub fn follow(&mut self, now: Option<&T>) {
        if self.now.as_ref() != now {
            self.now = now.cloned();
        }
    }

    /// Stores the running game although nobody has asked for it: every [`UNSTORED`] seconds if what has changed `counts`, and at once when it
    /// `stands_still`. The player hears of it only if it fails or if it meets the game of another device. Called in every frame after
    /// [`Self::follow`].
    pub fn keep_up(&mut self, stands_still: bool, counts: impl Fn(&T, &T) -> bool) {
        let Some(now) = &self.now else {
            self.unstored = 0.0;
            return;
        };
        let is_due = stands_still || self.unstored >= UNSTORED;
        if !is_due || self.underway.is_some() || self.is_closed || self.saving == Saving::Conflict {
            return;
        }
        let is_new = |last: &T| if stands_still { last != now } else { counts(last, now) };
        if self.newest().is_none_or(is_new) {
            // While attempts fail, this one waits for the next of them.
            self.waiting = Some(now.clone());
            self.has_news = true;
        }
        self.unstored = 0.0;
    }

    /// The program may end at any moment: stores the last state unless it is stored already.
    pub fn hurry(&mut self) {
        self.pause = 0.0;
        if let Some(now) = self.now.clone()
            && !self.has(&now)
        {
            self.store(now);
        }
    }

    /// Whether this is stored or will be without another word.
    pub fn has(&self, value: &T) -> bool {
        self.newest() == Some(value)
    }

    pub fn store(&mut self, value: T) {
        // The player has not decided yet.
        if self.saving == Saving::Conflict {
            return;
        }
        self.waiting = Some(value);
        self.has_news = true;
        self.saving = if self.is_closed {
            Saving::Failed(Cause::Other)
        } else {
            Saving::Busy
        };
        self.pause = 0.0;
        self.unstored = 0.0;
    }

    /// The player's answer to a conflict: this one instead of the other one.
    pub fn overwrite(&mut self, value: T) {
        if self.saving == Saving::Conflict {
            self.agreed = self.shown;
            self.saving = Saving::Idle;
            self.store(value);
        }
    }

    pub fn pass(&mut self, seconds: f32) {
        self.pause = (self.pause - seconds).max(0.0);
        self.unstored += seconds;
    }

    /// What has to be sent now.
    pub fn next(&mut self) -> Option<Errand> {
        if self.underway.is_some() || self.pause > 0.0 || self.is_closed {
            return None;
        }
        let based_on = match self.rule {
            Rule::Ask => self.agreed,
            Rule::LastWins => None,
        };
        if let Some(value) = self
            .waiting
            .take_if(|_| based_on.is_some() || self.rule == Rule::LastWins)
        {
            let document = self.schema.write(&value);
            self.underway = Some(Underway::Writing(document.clone(), value));
            let slot = self.slot;
            return Some(Errand::Write {
                slot,
                based_on,
                document,
            });
        }
        // Nobody has looked into the slot yet, or not since the player began.
        if self.waiting.is_some() || self.seen.is_none() || self.is_stale {
            self.underway = Some(Underway::Reading);
            return Some(Errand::Read(self.slot));
        }
        None
    }

    pub fn answered(&mut self, answer: Answer) {
        let attempt = match self.underway.take() {
            Some(Underway::Writing(document, value)) => Some((document, value)),
            _ => None,
        };
        match answer {
            Answer::Nothing(cause) => return self.failed(&cause, attempt),
            Answer::Written(Written::Stored { revision }) => {
                self.seen = Some(revision);
                self.recognise(attempt.map(|attempt| attempt.1));
                self.lost = None;
                self.trouble = SaveTrouble::None;
                if self.waiting.is_none() {
                    self.saving = Saving::Idle;
                }
            }
            Answer::Written(Written::Stale(reading)) => {
                if self.waiting.is_none() {
                    self.waiting = attempt.map(|attempt| attempt.1);
                }
                self.learn(&reading);
            }
            Answer::Read(reading) => self.learn(&reading),
        }
        self.pause = 0.0;
        self.next_pause = PAUSES.0;
        self.has_news = true;
    }

    /// What lies in the slot comes from here. The menu shows it, or something newer, since it was to be stored, so a choice that is made in the
    /// same moment is about this revision.
    fn recognise(&mut self, own: Option<T>) {
        self.stored = own;
        self.shown = self.seen;
        self.agreed = self.seen;
    }

    /// Looks at what somebody else has put there.
    fn learn(&mut self, reading: &Reading) {
        if let Some(trouble) = &reading.trouble {
            bevy::log::warn!("{}: {trouble:?}", self.slot.name());
        }
        self.trouble = match &reading.trouble {
            None => SaveTrouble::None,
            Some(Trouble::Restored(_)) => SaveTrouble::Restored,
            Some(Trouble::Lost(_)) => SaveTrouble::Lost,
        };
        self.seen = Some(reading.revision);
        self.stored = None;
        self.is_stale = false;
        let found = reading.document.as_ref();
        if let Some((_, own)) = self
            .lost
            .take_if(|lost| found.is_some_and(|found| found.checksum == lost.0.checksum))
        {
            // Only the answer got lost.
            self.recognise(Some(own));
            return;
        }
        match found.map(|document| self.schema.read(document)) {
            Some(Ok(theirs)) => self.stored = Some(theirs),
            Some(Err(cause @ Unreadable::TooNew { .. })) => {
                bevy::log::warn!("{} stays untouched: {cause}", self.slot.name());
                self.trouble = SaveTrouble::TooNew;
                self.is_closed = true;
                if self.waiting.is_some() {
                    self.saving = Saving::Failed(Cause::Other);
                }
                return;
            }
            Some(Err(cause)) => {
                bevy::log::warn!("{} is of no use: {cause}", self.slot.name());
                self.trouble = SaveTrouble::Lost;
            }
            None => {}
        }
        if self.stored.is_none() {
            // Nothing can be lost.
            self.agreed = self.seen;
        } else if self.rule == Rule::Ask && self.waiting.take().is_some() {
            self.saving = Saving::Conflict;
        }
    }

    fn failed(&mut self, cause: &str, attempt: Option<(Document, T)>) {
        bevy::log::warn!("{}: {cause}. Next attempt in {} s", self.slot.name(), self.next_pause);
        self.pause = self.next_pause;
        self.next_pause = (self.next_pause * 2.0).min(PAUSES.1);
        if let Some(attempt) = attempt {
            self.waiting.get_or_insert_with(|| attempt.1.clone());
            self.lost = Some(attempt);
        }
        if self.waiting.is_some() {
            self.saving = Saving::Failed(Cause::Other);
            self.has_news = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use ts_core::{Difficulty, HeroId, Progress, Settings};
    use ts_save::{SAVE, SETTINGS};

    use super::*;

    fn game(level: u32) -> Progress {
        Progress {
            level,
            ..Progress::new(HeroId::Iara, Difficulty::Facile, 3)
        }
    }

    fn reading(level: Option<u32>, revision: u64) -> Reading {
        Reading {
            document: level.map(|level| SAVE.write(&game(level))),
            revision,
            trouble: None,
        }
    }

    fn found(level: Option<u32>, revision: u64) -> Answer {
        Answer::Read(reading(level, revision))
    }

    fn stored(revision: u64) -> Answer {
        Answer::Written(Written::Stored { revision })
    }

    fn stale(level: Option<u32>, revision: u64) -> Answer {
        Answer::Written(Written::Stale(reading(level, revision)))
    }

    fn nothing() -> Answer {
        Answer::Nothing("no server".into())
    }

    fn desk() -> Desk<Progress> {
        Desk::new(Slot::Save, SAVE, Rule::Ask)
    }

    /// A player who goes on with the game of this level, or begins one.
    fn playing(level: Option<u32>, revision: u64) -> Desk<Progress> {
        let mut desk = desk();
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(found(level, revision));
        assert_eq!(desk.news(), Some(level.map(game)));
        begin(&mut desk);
        desk
    }

    fn begin(desk: &mut Desk<Progress>) {
        desk.play(true, false);
    }

    fn leave(desk: &mut Desk<Progress>) {
        desk.play(false, false);
    }

    /// The level that is sent, and the revision that it replaces.
    fn sent(desk: &mut Desk<Progress>) -> Option<(u32, Option<u64>)> {
        match desk.next()? {
            Errand::Write { based_on, document, .. } => Some((SAVE.read(&document).unwrap().level, based_on)),
            errand => panic!("{errand:?} instead of a game"),
        }
    }

    #[test]
    fn a_game_is_stored_on_top_of_the_one_it_began_with() {
        let mut desk = playing(Some(4), 9);
        assert_eq!((desk.saving(), desk.next()), (Saving::Idle, None));
        desk.store(game(5));
        assert_eq!(desk.saving(), Saving::Busy);
        assert_eq!(sent(&mut desk), Some((5, Some(9))));
        assert_eq!(
            desk.news(),
            Some(Some(game(5))),
            "the menu need not wait for the answer"
        );
        desk.answered(stored(10));
        assert_eq!((desk.saving(), desk.news()), (Saving::Idle, Some(Some(game(5)))));
        desk.store(game(6));
        assert_eq!(sent(&mut desk), Some((6, Some(10))));
    }

    #[test]
    fn one_request_at_a_time_and_only_the_newest_state_waits() {
        let mut desk = playing(None, 0);
        desk.store(game(1));
        assert_eq!(sent(&mut desk), Some((1, Some(0))));
        desk.store(game(2));
        desk.store(game(3));
        assert_eq!((desk.next(), desk.news()), (None, Some(Some(game(3)))));
        desk.answered(stored(1));
        assert_eq!((desk.saving(), desk.news()), (Saving::Busy, Some(Some(game(3)))));
        assert_eq!(sent(&mut desk), Some((3, Some(1))));
        desk.answered(stored(2));
        assert_eq!((desk.saving(), desk.next()), (Saving::Idle, None));
    }

    #[test]
    fn what_fails_is_tried_again_with_growing_pauses() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        let mut waited = Vec::new();
        for _ in 0..6 {
            assert_eq!(sent(&mut desk), Some((2, Some(1))));
            desk.answered(nothing());
            assert_eq!(desk.saving(), Saving::Failed(Cause::Other));
            let mut seconds = 0;
            while desk.is_quiet() {
                desk.pass(1.0);
                seconds += 1;
            }
            waited.push(seconds);
        }
        assert_eq!(waited, [2, 4, 8, 16, 30, 30]);
        assert_eq!(sent(&mut desk), Some((2, Some(1))));
        desk.answered(stored(2));
        assert_eq!(desk.saving(), Saving::Idle);
        // A new wish does not wait.
        desk.store(game(3));
        assert_eq!(sent(&mut desk), Some((3, Some(2))));
        desk.answered(nothing());
        desk.store(game(4));
        assert_eq!((desk.saving(), sent(&mut desk)), (Saving::Busy, Some((4, Some(2)))));
    }

    #[test]
    fn a_game_that_could_not_be_stored_can_still_be_continued() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        desk.answered(nothing());
        leave(&mut desk);
        assert_eq!(desk.news(), Some(Some(game(2))));
    }

    #[test]
    fn a_game_that_is_still_on_its_way_can_already_be_continued() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        leave(&mut desk);
        // The menu opens at once, the answer of a slow disk or network comes later.
        assert_eq!(desk.news(), Some(Some(game(2))));
    }

    #[test]
    fn the_player_decides_about_the_game_of_another_device() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        desk.answered(stale(Some(7), 5));
        assert_eq!((desk.saving(), desk.news()), (Saving::Conflict, Some(Some(game(7)))));
        // Until then nothing is sent, not even when the page closes.
        desk.store(game(3));
        desk.follow(Some(&game(3)));
        desk.hurry();
        assert_eq!((desk.saving(), desk.next()), (Saving::Conflict, None));

        desk.overwrite(game(3));
        assert_eq!((desk.saving(), sent(&mut desk)), (Saving::Busy, Some((3, Some(5)))));
        // A third device was faster.
        desk.answered(stale(Some(8), 6));
        assert_eq!((desk.saving(), desk.news()), (Saving::Conflict, Some(Some(game(8)))));
    }

    #[test]
    fn whoever_goes_on_with_the_game_of_the_other_device_may_replace_it() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        desk.answered(stale(Some(7), 5));
        assert_eq!(desk.news(), Some(Some(game(7))));
        leave(&mut desk);
        assert_eq!(desk.saving(), Saving::Conflict);
        begin(&mut desk);
        assert_eq!(desk.saving(), Saving::Idle);
        desk.store(game(8));
        assert_eq!(sent(&mut desk), Some((8, Some(5))));
    }

    #[test]
    fn a_player_who_comes_back_to_the_menu_finds_the_game_of_the_other_device() {
        let mut desk = playing(Some(1), 1);
        desk.look_again();
        assert_eq!(desk.next(), None, "not in the middle of a game");
        leave(&mut desk);
        desk.look_again();
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(found(Some(9), 4));
        assert_eq!(
            (desk.saving(), desk.news(), desk.next()),
            (Saving::Idle, Some(Some(game(9))), None)
        );
        begin(&mut desk);
        desk.store(game(10));
        assert_eq!(sent(&mut desk), Some((10, Some(4))));
    }

    #[test]
    fn a_choice_is_about_what_the_menu_has_shown() {
        // The click on "Continua" is also the one that brings the player back to the page, so the choice is faster than the answer.
        // The answer comes before the choice reaches this desk, then behind the curtain, then in the game.
        for moment in 0..3 {
            let mut desk = playing(Some(1), 1);
            leave(&mut desk);
            desk.look_again();
            desk.next();
            for step in 0..3 {
                if step == moment {
                    desk.answered(found(Some(9), 4));
                }
                desk.play(step == 2, step == 0);
                desk.news();
            }
            desk.store(game(2));
            assert_eq!(sent(&mut desk), Some((2, Some(1))), "answer at {moment}");
            desk.answered(stale(Some(9), 4));
            assert_eq!(desk.saving(), Saving::Conflict);
        }
    }

    #[test]
    fn whoever_goes_on_before_the_answer_loses_nothing() {
        // The answer to the save on leaving comes before the choice reaches this desk, then behind the curtain, then in the game.
        for moment in 0..3 {
            let play_on = |answer: Answer| {
                let mut desk = playing(Some(1), 1);
                desk.store(game(2));
                sent(&mut desk);
                leave(&mut desk);
                assert_eq!(desk.news(), Some(Some(game(2))));
                let mut answer = Some(answer);
                for step in 0..3 {
                    if step == moment {
                        desk.answered(answer.take().unwrap());
                    }
                    desk.play(step == 2, step == 0);
                    desk.news();
                    assert!(
                        step == 2 || desk.saving() != Saving::Conflict,
                        "nobody can answer behind the curtain"
                    );
                }
                desk
            };
            let mut desk = play_on(stored(2));
            assert_eq!(desk.saving(), Saving::Idle);
            desk.store(game(3));
            assert_eq!(
                sent(&mut desk),
                Some((3, Some(2))),
                "stored at {moment}, no reason to ask"
            );

            let mut desk = play_on(stale(Some(9), 2));
            assert_eq!(
                desk.saving(),
                Saving::Conflict,
                "another device was faster, known at {moment}"
            );
            desk.overwrite(game(3));
            assert_eq!(sent(&mut desk), Some((3, Some(2))));

            let mut desk = play_on(nothing());
            assert_eq!(desk.saving(), Saving::Failed(Cause::Other));
            desk.store(game(3));
            assert_eq!(sent(&mut desk), Some((3, Some(1))), "not stored, known at {moment}");
        }
    }

    #[test]
    fn a_game_that_somebody_deleted_is_no_reason_to_ask() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        desk.answered(stale(None, 2));
        assert_eq!(desk.saving(), Saving::Busy);
        assert_eq!(sent(&mut desk), Some((2, Some(2))));
    }

    #[test]
    fn a_lost_answer_is_not_another_device() {
        let mut desk = playing(Some(1), 1);
        desk.store(game(2));
        sent(&mut desk);
        // The server has stored it, but the connection broke.
        desk.answered(nothing());
        desk.store(game(3));
        assert_eq!(sent(&mut desk), Some((3, Some(1))));
        desk.answered(stale(Some(2), 2));
        assert_eq!(desk.saving(), Saving::Busy);
        assert_eq!(sent(&mut desk), Some((3, Some(2))));
    }

    #[test]
    fn a_game_that_was_never_seen_is_not_replaced_without_a_question() {
        let mut desk = desk();
        assert!(!desk.is_asked());
        desk.next();
        desk.answered(nothing());
        assert!(desk.is_asked(), "loading does not wait for ever");
        assert_eq!(desk.saving(), Saving::Idle, "nobody has saved yet");
        begin(&mut desk);
        desk.store(game(1));
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(found(Some(20), 40));
        assert_eq!((desk.saving(), desk.news()), (Saving::Conflict, Some(Some(game(20)))));

        // The same if the answer arrives while nothing has to be stored yet.
        let mut desk = self::desk();
        desk.next();
        begin(&mut desk);
        desk.answered(found(Some(20), 40));
        assert_eq!((desk.saving(), desk.next()), (Saving::Idle, None));
        desk.store(game(1));
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(found(Some(20), 40));
        assert_eq!(desk.saving(), Saving::Conflict);
    }

    #[test]
    fn without_a_server_the_first_game_waits_for_one() {
        let mut desk = desk();
        desk.next();
        desk.answered(nothing());
        begin(&mut desk);
        desk.store(game(1));
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(nothing());
        assert_eq!(desk.saving(), Saving::Failed(Cause::Other));
        desk.pass(30.0);
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Save)));
        desk.answered(found(None, 0));
        assert_eq!(sent(&mut desk), Some((1, Some(0))));
        desk.answered(stored(1));
        assert_eq!(desk.saving(), Saving::Idle);
    }

    #[test]
    fn a_game_of_a_newer_version_is_left_alone() {
        let newer = Reading {
            document: Some(Document::new(SAVE.version() + 1, "{}".into())),
            revision: 3,
            trouble: None,
        };
        let mut desk = desk();
        desk.next();
        desk.answered(Answer::Read(newer));
        assert_eq!((desk.news(), desk.trouble()), (Some(None), SaveTrouble::TooNew));
        begin(&mut desk);
        desk.store(game(1));
        assert_eq!((desk.saving(), desk.next()), (Saving::Failed(Cause::Other), None));
        assert_eq!(
            desk.news(),
            Some(Some(game(1))),
            "until this program ends it can be continued"
        );
        assert!(desk.is_quiet(), "a program that ends need not wait");
    }

    #[test]
    fn the_menu_hears_what_happened_to_a_damaged_game_until_one_is_stored() {
        let torn = || "torn".to_owned();
        for (trouble, level, said) in [
            (Some(Trouble::Restored(torn())), Some(4), SaveTrouble::Restored),
            (Some(Trouble::Lost(torn())), None, SaveTrouble::Lost),
            (None, Some(4), SaveTrouble::None),
        ] {
            let mut desk = desk();
            desk.next();
            desk.answered(Answer::Read(Reading {
                trouble,
                ..reading(level, 8)
            }));
            assert_eq!((desk.news(), desk.trouble()), (Some(level.map(game)), said));
            begin(&mut desk);
            desk.store(game(5));
            assert_eq!(sent(&mut desk), Some((5, Some(8))));
            desk.answered(stored(9));
            assert_eq!(desk.trouble(), SaveTrouble::None);
        }
        // The document is whole, but nobody can read what it says.
        let mut desk = desk();
        desk.next();
        desk.answered(Answer::Read(Reading {
            document: Some(Document::new(1, "{}".into())),
            revision: 2,
            trouble: None,
        }));
        assert_eq!(desk.trouble(), SaveTrouble::Lost);
    }

    #[test]
    fn a_page_that_closes_sends_the_last_state_once() {
        let mut desk = playing(Some(1), 1);
        desk.follow(Some(&game(1)));
        desk.hurry();
        assert_eq!(desk.next(), None, "it is stored already");
        desk.follow(Some(&game(2)));
        desk.hurry();
        assert_eq!(sent(&mut desk), Some((2, Some(1))));
        desk.hurry();
        assert_eq!(desk.waiting, None, "it is on its way already");
        desk.answered(stored(2));
        desk.hurry();
        assert_eq!(desk.next(), None);
        desk.follow(None);
        desk.hurry();
        assert_eq!(desk.next(), None, "nobody plays");
    }

    /// What counts in these trials: another level. The experience stands for whatever changes without anybody doing anything.
    fn has_risen(before: &Progress, now: &Progress) -> bool {
        before.level != now.level
    }

    /// Lets so many seconds of the running game go by, in frames, and stops as soon as something is to be sent.
    fn runs(desk: &mut Desk<Progress>, now: &Progress, seconds: f32) -> Option<(u32, Option<u64>)> {
        for _ in 0..(seconds * 10.0) as usize {
            desk.pass(0.1);
            desk.follow(Some(now));
            desk.keep_up(false, has_risen);
            if let Some(sent) = sent(desk) {
                return Some(sent);
            }
        }
        None
    }

    #[test]
    fn a_running_game_is_stored_every_few_seconds_without_a_word() {
        let mut desk = playing(Some(1), 1);
        assert_eq!(runs(&mut desk, &game(2), UNSTORED - 1.0), None, "not in every frame");
        assert_eq!(runs(&mut desk, &game(2), 2.0), Some((2, Some(1))));
        assert_eq!(desk.saving(), Saving::Idle, "the player has not asked for it");
        assert_eq!(
            desk.news(),
            Some(Some(game(2))),
            "this is what \"Continua\" would bring"
        );
        desk.answered(stored(2));
        assert_eq!(desk.saving(), Saving::Idle);
        assert_eq!(runs(&mut desk, &game(2), 3.0 * UNSTORED), None, "nothing has happened");
        assert_eq!(runs(&mut desk, &game(3), 2.0 * UNSTORED), Some((3, Some(2))));
    }

    #[test]
    fn a_game_with_nobody_in_front_of_it_is_left_alone() {
        let mut desk = playing(Some(1), 1);
        let later = Progress {
            experience: 7,
            ..game(1)
        };
        assert_eq!(runs(&mut desk, &later, 3.0 * UNSTORED), None);
        desk.keep_up(true, has_risen);
        assert_eq!(sent(&mut desk), Some((1, Some(1))), "whoever pauses may leave");
    }

    #[test]
    fn a_game_that_is_paused_is_stored_at_once_and_only_once() {
        let mut desk = playing(None, 0);
        desk.follow(Some(&game(1)));
        desk.keep_up(true, has_risen);
        assert_eq!((sent(&mut desk), desk.saving()), (Some((1, Some(0))), Saving::Idle));
        desk.follow(Some(&game(2)));
        desk.keep_up(true, has_risen);
        assert_eq!(desk.next(), None, "one request at a time");
        desk.answered(stored(1));
        desk.keep_up(true, has_risen);
        assert_eq!(sent(&mut desk), Some((2, Some(1))));
        desk.answered(stored(2));
        desk.keep_up(true, has_risen);
        assert_eq!(desk.next(), None);
    }

    #[test]
    fn whoever_asks_for_it_hears_of_it_even_if_the_same_was_stored_just_now() {
        let mut desk = playing(Some(1), 1);
        desk.follow(Some(&game(2)));
        desk.keep_up(true, has_risen);
        assert_eq!(sent(&mut desk), Some((2, Some(1))));
        desk.store(game(2));
        assert_eq!(desk.saving(), Saving::Busy);
        desk.answered(stored(2));
        assert_eq!(desk.saving(), Saving::Busy, "his own is still to come");
        assert_eq!(sent(&mut desk), Some((2, Some(2))));
        desk.answered(stored(3));
        assert_eq!(desk.saving(), Saving::Idle);
    }

    #[test]
    fn what_cannot_be_stored_quietly_is_told_and_does_not_press_the_server() {
        let mut desk = playing(Some(1), 1);
        assert_eq!(runs(&mut desk, &game(2), 2.0 * UNSTORED), Some((2, Some(1))));
        desk.answered(nothing());
        assert_eq!(desk.saving(), Saving::Failed(Cause::Other));
        let mut attempts = 0;
        for level in 3..33 {
            if runs(&mut desk, &game(level), UNSTORED).is_some() {
                attempts += 1;
                desk.answered(nothing());
            }
        }
        assert!(
            attempts <= 13,
            "{attempts} attempts in 300 s, although the pauses grow to {} s",
            PAUSES.1
        );
        assert_eq!(desk.saving(), Saving::Failed(Cause::Other));
        let last = runs(&mut desk, &game(33), 2.0 * PAUSES.1);
        assert!(
            last.is_some_and(|(level, _)| level >= 32),
            "the newest state goes: {last:?}"
        );
        desk.answered(stored(2));
        assert_eq!(desk.saving(), Saving::Idle);
    }

    #[test]
    fn a_quiet_save_never_replaces_the_game_of_another_device() {
        let mut desk = playing(Some(1), 1);
        assert_eq!(runs(&mut desk, &game(2), 2.0 * UNSTORED), Some((2, Some(1))));
        desk.answered(stale(Some(9), 5));
        assert_eq!((desk.saving(), desk.news()), (Saving::Conflict, Some(Some(game(9)))));
        assert_eq!(
            runs(&mut desk, &game(3), 3.0 * UNSTORED),
            None,
            "the player has not decided"
        );
        desk.keep_up(true, has_risen);
        assert_eq!(desk.next(), None);
        desk.overwrite(game(3));
        assert_eq!(sent(&mut desk), Some((3, Some(5))));
        desk.answered(stored(6));
        leave(&mut desk);
        desk.follow(None);
        desk.pass(3.0 * UNSTORED);
        desk.keep_up(true, has_risen);
        assert_eq!(desk.next(), None, "nobody plays");
    }

    #[test]
    fn the_last_change_of_an_option_wins() {
        let quiet = Settings {
            volume: 0.1,
            ..Settings::default()
        };
        let mut desk = Desk::new(Slot::Settings, SETTINGS, Rule::LastWins);
        assert_eq!(desk.next(), Some(Errand::Read(Slot::Settings)));
        desk.answered(nothing());
        desk.store(quiet.clone());
        let write = Errand::Write {
            slot: Slot::Settings,
            based_on: None,
            document: SETTINGS.write(&quiet),
        };
        assert_eq!(desk.next(), Some(write));
        desk.answered(stored(8));
        assert_eq!((desk.news(), desk.next()), (Some(Some(quiet)), None));
    }
}
