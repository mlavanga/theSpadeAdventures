//! Which page is shown, and what happens when the player chooses something.

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{
    Answer, AppState, Follow, FrameInput, Game, Keep, Listening, Options, Overwrite, Panel, Phase, PlaySound,
    SaveTrouble, SavedGame, Saving, Sound, Travel,
};
use ts_core::{Control, Difficulty, HeroId, Progress};

use crate::bindings::Outcome;
use crate::curtain::{Behind, Curtain};
use crate::options::{Change, Choice, Part, Wish};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Title,
    Menu,
    /// Which of the heroes
    Heroes,
    /// How difficult
    Trial,
    Pause,
    /// The hero, the quests and the gifts
    Sheet,
    /// The forest from above
    Map,
    /// What somebody of the village says
    Talk,
    Options,
    Powers,
    Controls,
    Credits,
    /// Whether to begin anew, although that costs a game or this one cannot be saved
    Replace,
    /// Whether the game of another device may be lost
    Conflict,
    Fallen,
    Won,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// From the title to the menu
    Enter,
    Open(Page),
    Back,
    Continue,
    /// Asks first if there is a game to go on with, or if none can be saved.
    New,
    /// Begins anew whatever that costs.
    Replace,
    Choose(HeroId),
    Begin(Difficulty),
    Change(Choice, Change),
    /// The next key is for this control.
    Bind(Control),
    /// Every control gets the key that everybody has.
    UsualKeys,
    /// Gives this answer to whoever talks.
    Answer(u8),
    /// The compass leads to this quest from now on.
    Follow(&'static str),
    /// The hero runs to this place by himself.
    Travel(Vec3),
    Resume,
    Save,
    /// Saves and goes to the menu.
    Leave,
    /// On from the last altar
    Rise,
    /// Keeps this game instead of the one of the other device.
    Overwrite,
    /// Goes to the menu and leaves the other game as it is.
    Yield,
    Quit,
}

/// The player has chosen something, with a key or with the pointer.
#[derive(Message, Clone, Copy, Debug)]
pub struct Chosen(pub Action);

/// The hero on the screen where the player chooses.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Candidate(pub HeroId);

/// The pages that lie on top of each other. Only the one on top is shown.
#[derive(Resource, Debug, Default)]
pub struct Pages {
    /// The page that belongs to the state of the game.
    base: Option<Page>,
    /// Each with the number of the item that is lit. If that one is not there, the next one is meant ([`crate::items::lit`]).
    open: Vec<(Page, usize)>,
    /// What opens instead of the menu when the next pause begins: the page whose key was pressed.
    asked: Option<Page>,
    /// Another device has saved a game, and the player has not said yet which one counts.
    is_undecided: bool,
    /// The page on top has to be drawn again, because it shows something that has changed.
    pub is_stale: bool,
}

impl Pages {
    pub fn top(&self) -> Option<Page> {
        self.open.last().map(|(page, _)| *page)
    }

    pub fn lit(&self) -> usize {
        self.open.last().map_or(0, |(_, lit)| *lit)
    }

    pub fn light(&mut self, item: usize) {
        if let Some((_, lit)) = self.open.last_mut() {
            *lit = item;
        }
    }

    pub fn open(&mut self, page: Page, lit: usize) {
        self.open.push((page, lit));
    }

    /// Whether there is a page to go back to.
    pub fn is_over_another(&self) -> bool {
        self.open.len() > 1
    }

    fn has(&self, wanted: Page) -> bool {
        self.open.iter().any(|(page, _)| *page == wanted)
    }

    /// Back to the page below. The last one stays.
    fn close(&mut self) -> bool {
        let is_over_another = self.is_over_another();
        if is_over_another {
            self.open.pop();
        }
        is_over_another
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<Pages>()
        .insert_resource(Candidate(HeroId::ALL[0]))
        .add_message::<Chosen>();
}

fn page_of(state: &AppState, phase: Option<&Phase>) -> Option<Page> {
    match (state, phase) {
        (AppState::Title, _) => Some(Page::Title),
        (AppState::MainMenu, _) => Some(Page::Menu),
        (AppState::CharacterSelect, _) => Some(Page::Heroes),
        (AppState::InGame, Some(Phase::Paused)) => Some(Page::Pause),
        (AppState::InGame, Some(Phase::Talking)) => Some(Page::Talk),
        (AppState::InGame, Some(Phase::Fallen)) => Some(Page::Fallen),
        (AppState::InGame, Some(Phase::Won)) => Some(Page::Won),
        (AppState::Loading | AppState::InGame, _) => None,
    }
}

/// The page with this key.
fn page_for(panel: Panel) -> Page {
    match panel {
        Panel::Map => Page::Map,
        Panel::Sheet => Page::Sheet,
    }
}

/// Shows the page that belongs to the state of the game, whoever has changed it.
pub fn follow_game(
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    candidate: Res<Candidate>,
    mut pages: ResMut<Pages>,
) {
    let base = page_of(state.get(), phase.as_ref().map(|phase| phase.get()));
    if pages.base != base {
        let lit = match base {
            Some(Page::Heroes) => HeroId::ALL.iter().position(|hero| *hero == candidate.0).unwrap_or(0),
            _ => 0,
        };
        pages.base = base;
        let asked = pages.asked.take().filter(|_| base == Some(Page::Pause));
        pages.open.clear();
        pages.open.extend(asked.or(base).map(|page| (page, lit)));
    }
}

/// The player pauses the game or wants to look at a page, or something else has taken away the keyboard or the screen. If the running game
/// ends in this very frame, by a defeat or because somebody talks, there is nothing left to pause.
pub fn pause(
    input: Res<FrameInput>,
    phase: Option<Res<State<Phase>>>,
    mut pages: ResMut<Pages>,
    mut next: ResMut<NextState<Phase>>,
) {
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    if !is_running || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let asked = input.panel.map(page_for);
    if asked.is_some() || input.toggle_pause || input.is_interrupted {
        pages.asked = asked;
        next.set(Phase::Paused);
    }
}

/// Another device has saved a game: the player has to decide, once per conflict and with the game at rest. The first answer replaces
/// nothing. Until he has given one nothing is saved, so the question comes back whenever something else clears the pages, such as the end of a
/// pause or the way to the menu.
pub fn ask_about_conflict(
    saving: Res<Saving>,
    curtain: Res<Curtain>,
    phase: Option<Res<State<Phase>>>,
    mut next: ResMut<NextState<Phase>>,
    mut pages: ResMut<Pages>,
    mut before: Local<Saving>,
) {
    if *before != *saving {
        *before = *saving;
        pages.is_undecided = *saving == Saving::Conflict;
    }
    // While it gets dark, nobody could read it to the end.
    if !pages.is_undecided || pages.has(Page::Conflict) || curtain.is_closing() {
        return;
    }
    if phase.is_some_and(|phase| *phase.get() == Phase::Running) {
        // A defeat or a talk that begins in this very frame comes first. And a hero who has just got up needs some steps of the game.
        if curtain.is_open() && matches!(*next, NextState::Unchanged) {
            next.set(Phase::Paused);
        }
    } else if pages.top().is_some() {
        pages.open(Page::Conflict, 0);
    }
}

/// The hero whose card is lit steps in front of the camera.
pub fn choose_hero(mut pages: ResMut<Pages>, mut candidate: ResMut<Candidate>) {
    if pages.top() == Some(Page::Heroes)
        && let Some(hero) = HeroId::ALL.get(pages.lit())
        && candidate.0 != *hero
    {
        candidate.0 = *hero;
        pages.is_stale = true;
    }
}

/// Everything that a choice can change.
#[derive(SystemParam)]
pub struct Reach<'w> {
    pages: ResMut<'w, Pages>,
    curtain: ResMut<'w, Curtain>,
    phase: Option<Res<'w, State<Phase>>>,
    next_state: ResMut<'w, NextState<AppState>>,
    next_phase: ResMut<'w, NextState<Phase>>,
    candidate: ResMut<'w, Candidate>,
    saved: Res<'w, SavedGame>,
    trouble: Res<'w, SaveTrouble>,
    wish: ResMut<'w, Wish>,
    options: ResMut<'w, Options>,
    game: Option<Res<'w, Game>>,
    part: ResMut<'w, Part>,
    keys: (ResMut<'w, Listening>, ResMut<'w, Outcome>),
    keep: MessageWriter<'w, Keep>,
    overwrite: MessageWriter<'w, Overwrite>,
    answer: MessageWriter<'w, Answer>,
    follow: MessageWriter<'w, Follow>,
    travel: MessageWriter<'w, Travel>,
    exit: MessageWriter<'w, AppExit>,
    sounds: MessageWriter<'w, PlaySound>,
}

pub fn act(mut commands: Commands, time: Res<Time<Real>>, mut chosen: MessageReader<Chosen>, mut reach: Reach) {
    for Chosen(action) in chosen.read() {
        let sound = match action {
            Action::Change(..) => Sound::MenuMove,
            Action::Back | Action::Yield => Sound::MenuBack,
            _ => Sound::MenuAccept,
        };
        reach.sounds.write(PlaySound { sound, at: None });
        reach.act(*action, &mut commands, &time);
    }
}

impl Reach<'_> {
    fn act(&mut self, action: Action, commands: &mut Commands, time: &Time<Real>) {
        match action {
            Action::Enter => self.next_state.set(AppState::MainMenu),
            Action::Open(page) => {
                *self.part = Part::of(self.hero());
                self.pages.open(page, 0);
            }
            Action::Back => self.go_back(),
            Action::Continue => {
                if let Some(progress) = self.wish.granted(&self.saved) {
                    self.wish.0 = None;
                    commands.insert_resource(Game(progress));
                    self.curtain.close(Behind::Screen(AppState::InGame));
                }
            }
            Action::New if self.saved.0.is_some() || *self.trouble == SaveTrouble::TooNew => {
                self.pages.open(Page::Replace, 0);
            }
            Action::New | Action::Replace => self.curtain.close(Behind::Screen(AppState::CharacterSelect)),
            Action::Choose(hero) => {
                self.candidate.0 = hero;
                let last = self.options.0.difficulty;
                let lit = Difficulty::ALL.iter().position(|difficulty| *difficulty == last);
                self.pages.open(Page::Trial, lit.unwrap_or(0));
            }
            Action::Begin(difficulty) => {
                self.wish.0 = None;
                if self.options.0.difficulty != difficulty {
                    self.options.0.difficulty = difficulty;
                }
                // Nobody presses a key at the same nanosecond twice.
                let seed = time.elapsed().as_nanos() as u64;
                commands.insert_resource(Game(Progress::new(self.candidate.0, difficulty, seed)));
                self.curtain.close(Behind::Screen(AppState::InGame));
            }
            // Done by `options::apply`.
            Action::Change(..) => {}
            Action::Bind(control) => {
                *self.keys.0 = Listening(Some(control));
                *self.keys.1 = Outcome::Nothing;
                self.pages.is_stale = true;
            }
            Action::UsualKeys => {
                *self.keys.1 = Outcome::Nothing;
                self.pages.is_stale = true;
                if !self.options.0.keys.is_empty() {
                    self.options.0.keys.clear();
                }
            }
            Action::Answer(answer) => {
                self.answer.write(Answer(answer));
            }
            Action::Follow(quest) => {
                self.follow.write(Follow(quest));
            }
            Action::Travel(place) => {
                self.travel.write(Travel(place));
                self.next_phase.set(Phase::Running);
            }
            Action::Resume => self.next_phase.set(Phase::Running),
            Action::Save => {
                self.keep.write(Keep);
            }
            Action::Leave => self.curtain.close(Behind::Menu),
            Action::Rise => self.curtain.close(Behind::Altar),
            Action::Overwrite => {
                self.overwrite.write(Overwrite);
                self.pages.is_undecided = false;
                self.pages.close();
            }
            Action::Yield => {
                self.pages.is_undecided = false;
                if self.phase.is_some() {
                    self.curtain.close(Behind::Screen(AppState::MainMenu));
                } else {
                    self.pages.close();
                }
            }
            Action::Quit => {
                self.exit.write(AppExit::Success);
            }
        }
    }

    /// Whom the player plays with: in this game, otherwise in the saved one, otherwise the one whom he looked at last.
    fn hero(&self) -> HeroId {
        let running = self
            .game
            .as_ref()
            .filter(|_| self.phase.is_some())
            .map(|game| game.0.hero);
        let saved = || self.saved.0.as_ref().map(|game| game.hero);
        running.or_else(saved).unwrap_or(self.candidate.0)
    }

    fn go_back(&mut self) {
        match self.pages.top() {
            // This question needs an answer.
            Some(Page::Conflict) => {}
            Some(Page::Heroes) => self.curtain.close(Behind::Screen(AppState::MainMenu)),
            // The story decides what becomes of the rest, and ends the conversation.
            Some(Page::Talk) => {
                self.answer.write(Answer::SKIP);
            }
            _ => {
                let is_paused = self.phase.as_ref().is_some_and(|phase| *phase.get() == Phase::Paused);
                if !self.pages.close() && is_paused {
                    self.next_phase.set(Phase::Running);
                }
            }
        }
    }
}
