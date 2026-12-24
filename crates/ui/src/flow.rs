//! Which page is shown, and what happens when the player chooses something.

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{
    AppState, FrameInput, Game, Keep, Options, Overwrite, Phase, PlaySound, SaveTrouble, SavedGame, Saving, Sound,
};
use ts_core::{Difficulty, HeroId, Progress};

use crate::curtain::{Behind, Curtain};
use crate::options::{Change, Choice, Wish};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Title,
    Menu,
    /// Which of the heroes
    Heroes,
    /// How difficult
    Trial,
    Pause,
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

    /// Back to the page below. The last one stays.
    fn close(&mut self) -> bool {
        let is_open = self.open.len() > 1;
        if is_open {
            self.open.pop();
        }
        is_open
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
        (AppState::InGame, Some(Phase::Fallen)) => Some(Page::Fallen),
        (AppState::InGame, Some(Phase::Won)) => Some(Page::Won),
        (AppState::Loading | AppState::InGame, _) => None,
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
        pages.open.clear();
        pages.open.extend(base.map(|page| (page, lit)));
    }
}

/// The player pauses the game, or something else has taken away the keyboard or the screen.
pub fn pause(input: Res<FrameInput>, phase: Option<Res<State<Phase>>>, mut next: ResMut<NextState<Phase>>) {
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    if is_running && (input.toggle_pause || input.is_interrupted) {
        next.set(Phase::Paused);
    }
}

/// Another device has saved a game: the player has to decide, once per conflict and with the game at rest. The first answer replaces
/// nothing.
pub fn ask_about_conflict(
    saving: Res<Saving>,
    phase: Option<Res<State<Phase>>>,
    mut next: ResMut<NextState<Phase>>,
    mut pages: ResMut<Pages>,
    mut before: Local<Saving>,
    mut is_waiting: Local<bool>,
) {
    if *before != *saving {
        *before = *saving;
        *is_waiting = *saving == Saving::Conflict;
    }
    if !*is_waiting {
        return;
    }
    if phase.is_some_and(|phase| *phase.get() == Phase::Running) {
        next.set(Phase::Paused);
    } else if pages.top().is_some() {
        pages.open(Page::Conflict, 0);
        *is_waiting = false;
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
    keep: MessageWriter<'w, Keep>,
    overwrite: MessageWriter<'w, Overwrite>,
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
            Action::Open(page) => self.pages.open(page, 0),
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
            Action::Resume => self.next_phase.set(Phase::Running),
            Action::Save => {
                self.keep.write(Keep);
            }
            Action::Leave => self.curtain.close(Behind::Menu),
            Action::Rise => self.curtain.close(Behind::Altar),
            Action::Overwrite => {
                self.overwrite.write(Overwrite);
                self.pages.close();
            }
            Action::Yield if self.phase.is_some() => self.curtain.close(Behind::Screen(AppState::MainMenu)),
            Action::Yield => {
                self.pages.close();
            }
            Action::Quit => {
                self.exit.write(AppExit::Success);
            }
        }
    }

    fn go_back(&mut self) {
        match self.pages.top() {
            // This question needs an answer.
            Some(Page::Conflict) => {}
            Some(Page::Pause) => self.next_phase.set(Phase::Running),
            Some(Page::Heroes) => self.curtain.close(Behind::Screen(AppState::MainMenu)),
            _ => {
                self.pages.close();
            }
        }
    }
}
