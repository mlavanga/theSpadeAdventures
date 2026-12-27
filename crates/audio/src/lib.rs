//! `ts_audio` (engine): everything that is heard. There are no sound files: every wave is made from `assets/data/audio.ron` while loading.
//!
//! The next weapon, power, enemy or person: its entries under `sounds`, named by its `key()` (see [`names`] and [`blow_of`]). A test says
//! which one is missing. Any other sound that the game plays: an entry named like its value in `ts_contracts::Sound`, and a line in
//! [`names`]. The next voice of the forest, animal, wind or rush of air: an entry under `forest`. The next mood of the music: an entry under
//! `music` and a line in [`mood`]. A sound that no mixture of the present layers can make: one more kind of layer in `layers.rs`.
//! `examples/listen.rs` writes everything into files, to look at and to listen to.
//!
//! What the title does not need says `late` in the data and is made behind it, in thin slices ([`prepare`]). [`Studio::entry`] knows what is
//! heard until then.
//!
//! ```text
//! data ─ library ─ layers ─ synth                 waves, made while loading
//! game ┬ blows                                    which weapon has struck
//!      └ director ┬ voices                        who may sound, and how it arrives at the camera
//!                 ├ forest, music                 what happens by itself
//!                 └ native (mixer) or browser     whoever makes it audible
//! ```

use bevy::platform::collections::HashMap;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use ts_contracts::{
    AppState, Banner, Body, BossFight, Enemy, Game, Hero, Landmark, Life, Loading, MainCamera, Options, Phase,
    PlaySound, Realm, Sound, Way, Wound,
};
use ts_core::{EnemyKind, PersonId, PowerId, Settings, WeaponId};

use crate::blows::Weapons;
use crate::director::{Director, Moment, Output};
use crate::library::{Library, Touch, Water};
use crate::platform::Speaker;
use crate::voices::Ear;

pub mod asleep;
mod blows;
mod director;
mod forest;
mod layers;
mod library;
#[cfg(test)]
mod listen;
#[cfg(not(target_arch = "wasm32"))]
mod mixer;
mod music;
mod reverb;
mod synth;
mod voices;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod platform;
#[cfg(not(target_arch = "wasm32"))]
#[path = "native.rs"]
mod platform;

/// Our name in [`Loading`].
const PART: &str = "sound";
/// Share of the last frame that goes into making waves, and its limits in seconds. Where frames are long, because other parts load at the
/// same time or the computer is slow, more happens in each of them, or loading would take for ever.
const SHARE: f32 = 0.35;
const SLICE: (f32, f32) = (0.008, 0.060);
/// Seconds of a frame behind the title that go into the waves for which nobody waits. No picture may stop for them.
const THIN: f32 = 0.001;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        let library = match Library::read() {
            Ok(library) => library,
            Err(error) => {
                error!("the game stays silent, assets/data/audio.ron: {error}");
                return;
            }
        };
        // Nothing to prepare where nothing can be heard.
        let Some(speaker) = Speaker::new(app, &library.mix) else {
            return;
        };
        app.world_mut().get_resource_or_init::<Loading>().report(PART, 0.0);
        app.insert_non_send(speaker)
            .insert_resource(Studio::new(library))
            .add_systems(Update, prepare.run_if(|studio: Res<Studio>| !studio.is_complete()))
            // At the end of the frame, so that everything is heard in the frame in which it happens.
            .add_systems(
                PostUpdate,
                perform
                    .after(TransformSystems::Propagate)
                    .run_if(|studio: Res<Studio>| studio.is_ready),
            );
    }
}

/// Every sound of the game and the name of its entry in the data.
fn names(library: &Library) -> impl Iterator<Item = (Sound, String)> {
    macro_rules! names {
        ($($sound:ident),+ $(,)?) => { [$((Sound::$sound, stringify!($sound))),+] };
    }
    let plain = names!(
        Step,
        Land,
        Whoosh,
        VineGrab,
        VineRelease,
        Scratch,
        HeroHurt,
        Evaded,
        Fallen,
        Cast,
        PowerReady,
        CannotCast,
        Ambush,
        Seed,
        LevelUp,
        Altar,
        Victory,
        Sip,
        ErrandNew,
        ErrandDone,
        Bell,
        MenuMove,
        MenuAccept,
        MenuBack,
    );
    let plain = plain.into_iter().map(|(sound, name)| (sound, name.to_owned()));
    let toucan = (Sound::Toucan, "tucano".to_owned());
    let weapons = WeaponId::ALL.iter().map(|id| (Sound::Weapon(*id), id.key().to_owned()));
    let powers = PowerId::ALL.iter().map(|id| (Sound::Power(*id), id.key().to_owned()));
    let enemies = EnemyKind::ALL.iter().flat_map(|kind| {
        let key = voice_of(library, *kind).key();
        [
            (Sound::Struck(*kind), key.to_owned()),
            (Sound::EnemyDown(*kind), format!("{key}-cade")),
            (Sound::Voice(*kind), format!("{key}-voce")),
        ]
    });
    let people = PersonId::ALL.iter().map(|id| (Sound::Speech(*id), murmur_of(*id)));
    plain
        .chain([toucan])
        .chain(weapons)
        .chain(powers)
        .chain(enemies)
        .chain(people)
}

/// What somebody of the village murmurs.
fn murmur_of(id: PersonId) -> String {
    format!("{}-voce", id.key())
}

/// Whose sounds an enemy has: its own, or as long as it has none those of the first of its family.
fn voice_of(library: &Library, kind: EnemyKind) -> EnemyKind {
    if library.sounds.contains_key(kind.key()) {
        kind
    } else {
        kind.elder()
    }
}

/// What the hero has his feet in: metres up to its surface, and whether it is mud.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Puddle {
    depth: f32,
    is_mud: bool,
}

impl Puddle {
    /// The one over the ground on which somebody stands, or hangs, however high above it.
    fn under(soles: Vec3, realm: &Realm, water: &Water) -> Option<Self> {
        let level = realm.solids.water(soles.x, soles.z)?;
        Some(Self::at(soles, level, &realm.places.landmarks, water))
    }

    /// `level` is the height of its surface. The world does not tell mud from water, but there is mud only in some places.
    fn at(soles: Vec3, level: f32, landmarks: &[Landmark], water: &Water) -> Self {
        let is_mud = |place: &Landmark| !place.is_zone() && water.mud.iter().any(|name| name == place.name);
        let mut here = landmarks
            .iter()
            .filter(|place| place.center.distance(soles) < place.radius);
        Self {
            depth: level - soles.y,
            is_mud: here.any(is_mud),
        }
    }

    /// The entry of a step or a landing in it, or `None` if it sounds as on dry ground.
    fn entry(self, sound: Sound, water: &Water) -> Option<&'static str> {
        if self.depth < water.splashes {
            return None;
        }
        match (sound, self.is_mud) {
            (Sound::Step, true) => Some("Step-fango"),
            (Sound::Step, false) if self.depth < water.wades => Some("Step-acqua"),
            (Sound::Step, false) => Some("Step-guado"),
            (Sound::Land, true) => Some("Land-fango"),
            (Sound::Land, false) => Some("Land-acqua"),
            _ => None,
        }
    }
}

/// The entry with which a weapon meets something. It is heard together with what it meets: an enemy, wood or stone.
fn blow_of(id: WeaponId) -> String {
    format!("{}-colpo", id.key())
}

#[derive(Resource)]
struct Studio {
    director: Director,
    /// Entry of every sound of the game.
    entries: HashMap<Sound, usize>,
    /// What is heard of a weapon when it meets something.
    weapons: Weapons,
    is_ready: bool,
    /// Seconds that went into making the waves.
    work: f32,
    /// Seconds of real time until which it still counts as a fight, and until which the storyteller speaks.
    fight_ends: f32,
    line_ends: f32,
}

impl Studio {
    fn new(library: Library) -> Self {
        let director = Director::new(library);
        let entries = names(director.library()).filter_map(|(sound, name)| Some((sound, director.find(&name)?)));
        let entries = entries.collect();
        let weapons = Weapons::new(|id| director.find(&blow_of(id)));
        Self {
            director,
            entries,
            weapons,
            is_ready: false,
            work: 0.0,
            fight_ends: 0.0,
            line_ends: 0.0,
        }
    }

    fn is_complete(&self) -> bool {
        self.director.finished() == self.director.count()
    }

    /// The entry of a sound. An enemy whose waves are not finished yet borrows those of the first of its family.
    fn entry(&self, sound: Sound) -> Option<usize> {
        let own = self.entries.get(&sound).copied();
        let elder = match sound {
            Sound::Struck(kind) => Sound::Struck(kind.elder()),
            Sound::EnemyDown(kind) => Sound::EnemyDown(kind.elder()),
            Sound::Voice(kind) => Sound::Voice(kind.elder()),
            _ => return own,
        };
        own.filter(|entry| self.director.is_made(*entry))
            .or_else(|| self.entries.get(&elder).copied())
    }

    /// Plays a step or a landing in water or mud. Returns whether it was one.
    fn splash(&mut self, now: f64, ear: &Ear, asked: &PlaySound, puddle: Puddle, out: &mut impl Output) -> bool {
        let water = &self.director.library().water;
        let touch = water.touch(puddle.depth);
        let entry = puddle
            .entry(asked.sound, water)
            .and_then(|name| self.director.find(name));
        let Some(entry) = entry.filter(|entry| self.director.is_made(*entry)) else {
            return false;
        };
        self.director.play(now, ear, entry, asked.at, touch, out);
        true
    }

    /// Plays what the game asks for. A blow that lands is heard as what it strikes and as the weapon that strikes, and as hard as it is.
    /// `time` is the clock of the game, by which blows and shots go.
    fn play(&mut self, now: f64, time: f32, ear: &Ear, asked: &PlaySound, wounds: &[Wound], out: &mut impl Output) {
        let Some(entry) = self.entry(asked.sound) else {
            return;
        };
        let is_pain = matches!(asked.sound, Sound::Struck(_) | Sound::HeroHurt);
        let wounds = wounds.iter().filter(|wound| is_pain && wound.lost > 0.0);
        let wound = wounds.clone().find(|wound| Some(wound.strike.at) == asked.at);
        let touch = wound.map_or(Touch::PLAIN, |wound| self.touch(wound));
        // Nobody says two things at once, however quickly the player turns the pages.
        if matches!(asked.sound, Sound::Speech(_)) {
            self.director.break_off(now, entry, out);
        }
        self.director.play(now, ear, entry, asked.at, touch, out);
        let blow = match asked.sound {
            Sound::Weapon(id) => {
                self.weapons.hear(id, time);
                None
            }
            Sound::Scratch => self.weapons.on_wood(time).map(|blow| (blow, asked.at, touch)),
            // The fights let only one of all wounds of a step be heard. It may be one of a power, while the weapon has struck as well.
            Sound::Struck(_) => wound.and_then(|heard| {
                let mut of_hero = wounds.filter(|wound| wound.strike.by == heard.strike.by);
                of_hero.find_map(|wound| {
                    let blow = self.weapons.behind(&wound.strike, time)?;
                    Some((blow, Some(wound.strike.at), self.touch(wound)))
                })
            }),
            _ => None,
        };
        if let Some((blow, at, touch)) = blow {
            self.director.play(now, ear, blow, at, touch, out);
        }
    }

    /// Whom the hero has to fight: `nearest` is how far away the nearest enemy is. The music of a fight lingers, that of a lord ends with him.
    fn threat(&mut self, time: f32, has_lord: bool, nearest: f32) -> Threat {
        if has_lord {
            self.fight_ends = 0.0;
            return Threat::Lord;
        }
        let fight = self.director.library().fight;
        let is_fighting = self.fight_ends > time;
        if nearest < if is_fighting { fight.ends } else { fight.begins } {
            self.fight_ends = time + fight.lingers;
        }
        if self.fight_ends > time {
            Threat::Enemies
        } else {
            Threat::None
        }
    }

    fn touch(&self, wound: &Wound) -> Touch {
        let blows = &self.director.library().blows;
        blows.touch(wound.strike.damage, wound.is_critical)
    }
}

/// What was asked for while the output could not be heard. A browser needs some frames until the first key has woken it, and that key wants
/// to be heard as well.
struct Waiting(Vec<(f32, PlaySound)>);

impl Waiting {
    /// Seconds after which nobody wants to hear it any more, and the most that waits.
    const PATIENCE: f32 = 0.3;
    const MOST: usize = 8;

    fn put(&mut self, time: f32, asked: PlaySound) {
        if self.0.len() < Self::MOST {
            self.0.push((time, asked));
        }
    }

    /// Hands out what is still young enough, and forgets the rest.
    fn take(&mut self, time: f32) -> impl Iterator<Item = PlaySound> {
        let is_young = move |(since, _): &(f32, PlaySound)| time - since <= Self::PATIENCE;
        self.0.drain(..).filter(is_young).map(|(_, asked)| asked)
    }

    fn forget(&mut self, time: f32) {
        self.0.retain(|(since, _)| time - since <= Self::PATIENCE);
    }
}

impl Default for Waiting {
    fn default() -> Self {
        Self(Vec::with_capacity(Self::MOST))
    }
}

/// Makes the waves: while loading those that the title needs, and behind the title all others, a layer or two in every frame.
fn prepare(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    mut studio: ResMut<Studio>,
    mut speaker: NonSendMut<Speaker>,
    mut loading: ResMut<Loading>,
) {
    let is_behind = studio.is_ready;
    // The other parts still need the time.
    if is_behind && *state.get() == AppState::Loading {
        return;
    }
    let start = Instant::now();
    let (count, slice) = if is_behind {
        (studio.director.count(), THIN)
    } else {
        let slice = (SHARE * time.delta_secs()).clamp(SLICE.0, SLICE.1);
        (studio.director.needed(), slice)
    };
    while studio.director.finished() < count && start.elapsed().as_secs_f32() < slice {
        if let Some(wave) = studio.director.make_a_little() {
            speaker.keep(wave);
        }
    }
    studio.work += start.elapsed().as_secs_f32();
    let finished = studio.director.finished();
    if finished == count {
        debug!("{count} waves made in {:.2} s", studio.work);
    }
    if !is_behind {
        studio.is_ready = finished == count;
        let share = finished as f32 / count.max(1) as f32;
        loading.report(PART, if studio.is_ready { 1.0 } else { share.min(0.99) });
    }
}

fn perform(
    mut studio: ResMut<Studio>,
    mut speaker: NonSendMut<Speaker>,
    mut sounds: MessageReader<PlaySound>,
    mut wounds: MessageReader<Wound>,
    mut banners: MessageReader<Banner>,
    options: Res<Options>,
    (time, clock): (Res<Time<Real>>, Res<Time>),
    (state, phase): (Res<State<AppState>>, Option<Res<State<Phase>>>),
    boss: Res<BossFight>,
    (realm, game): (Option<Res<Realm>>, Option<Res<Game>>),
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<(&GlobalTransform, Option<&Body>, Option<&Way>), With<Hero>>,
    enemies: Query<(&GlobalTransform, &Life), With<Enemy>>,
    mut volume: Local<Option<f32>>,
    mut waiting: Local<Waiting>,
    mut hurt: Local<Vec<Wound>>,
) {
    let wanted = options.0.volume.clamp(0.0, 1.0);
    if *volume != Some(wanted) {
        speaker.volume(wanted);
        *volume = Some(wanted);
    }
    studio.director.set_volumes(volumes(&options.0));
    let time = time.elapsed_secs();
    hurt.clear();
    hurt.extend(wounds.read());
    if banners.read().filter(|banner| is_of_the_story(banner)).count() > 0 {
        studio.line_ends = time + studio.director.library().mix.hush.line;
    }
    let Some(now) = speaker.now() else {
        waiting.forget(time);
        sounds.read().for_each(|asked| waiting.put(time, *asked));
        return;
    };
    let studio = &mut *studio;
    let ear = cameras.iter().next().map_or_else(Ear::default, |camera| Ear {
        at: camera.translation(),
        right: camera.right().into(),
        ahead: camera.forward().into(),
    });
    for asked in waiting.take(time).chain(sounds.read().copied()) {
        let water = &studio.director.library().water;
        let puddle = asked.at.zip(realm.as_deref());
        let puddle = puddle.and_then(|(soles, realm)| Puddle::under(soles, realm, water));
        if !puddle.is_some_and(|puddle| studio.splash(now, &ear, &asked, puddle, &mut *speaker)) {
            studio.play(now, clock.elapsed_secs(), &ear, &asked, &hurt, &mut *speaker);
        }
    }

    let phase = phase.map(|phase| *phase.get());
    let shy_of = studio.director.library().forest.shy_of;
    // If there are several heroes, the one that the camera follows.
    let hero = heroes.iter().min_by(|(a, ..), (b, ..)| {
        let far = |hero: &GlobalTransform| hero.translation().distance_squared(ear.at);
        far(a).total_cmp(&far(b))
    });
    let nearest = hero.map_or(f32::INFINITY, |(hero, ..)| {
        let living = enemies.iter().filter(|(_, life)| life.now > 0.0);
        let far = living.map(|(enemy, _)| enemy.translation().distance(hero.translation()));
        far.fold(f32::INFINITY, f32::min)
    });
    let has_lord = boss
        .0
        .is_some_and(|lord| enemies.get(lord).is_ok_and(|(_, life)| life.now > 0.0));
    let threat = if phase.is_some() {
        studio.threat(time, has_lord, nearest)
    } else {
        Threat::None
    };
    let home = |name: &str| {
        let landmarks = &realm.as_ref()?.places.landmarks;
        let landmark = landmarks.iter().find(|landmark| landmark.name == name)?;
        Some((landmark.center, landmark.radius))
    };
    let ground = realm
        .as_ref()
        .map_or(0.0, |realm| realm.solids.ground(ear.at.x, ear.at.z));
    let speed = hero
        .filter(|_| phase == Some(Phase::Running))
        .map_or(0.0, |(_, body, way)| {
            body.map_or(0.0, |Body { mover, .. }| {
                air(mover.velocity, mover.ground.is_some(), way.copied().unwrap_or_default())
            })
        });
    let moment = Moment {
        ear,
        height: ear.at.y - ground,
        mood: mood(*state.get(), phase, threat),
        is_paused: phase == Some(Phase::Paused),
        is_watched: threat != Threat::None || nearest < shy_of,
        is_told: studio.line_ends > time,
        is_talking: phase == Some(Phase::Talking),
        speed,
        home: &home,
        // Behind the title the forest is whole.
        is_settled: &|quest| game.as_ref().is_none_or(|game| ts_quests::is_settled(&game.0, quest)),
    };
    studio.director.go_on(now, &moment, &mut *speaker);
}

/// Whether the storyteller speaks. All other lines are only notes.
fn is_of_the_story(banner: &Banner) -> bool {
    banner.text.starts_with("storia-")
}

/// How fast the air rushes past somebody who hangs on a vine, leaps or falls. On his feet he does not hear it.
fn air(velocity: Vec3, is_on_ground: bool, way: Way) -> f32 {
    let flies = match way {
        Way::Vine(_) => true,
        Way::Climb(..) => false,
        Way::Free | Way::Dash => !is_on_ground,
    };
    if flies { velocity.length() } else { 0.0 }
}

/// The three volumes below the one above all, in the order of `voices::Group`.
fn volumes(settings: &Settings) -> [f32; 3] {
    [settings.effects, settings.ambience, settings.music].map(|volume| volume.clamp(0.0, 1.0))
}

/// Whom the hero has to fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Threat {
    None,
    Enemies,
    Lord,
}

/// Which music belongs to this moment.
fn mood(state: AppState, phase: Option<Phase>, threat: Threat) -> Option<&'static str> {
    match (state, phase) {
        (AppState::Loading, _) => None,
        (AppState::Title | AppState::MainMenu | AppState::CharacterSelect, _) => Some("title"),
        (AppState::InGame, Some(Phase::Won)) => Some("victory"),
        (AppState::InGame, Some(Phase::Fallen)) => Some("fallen"),
        (AppState::InGame, _) => Some(match threat {
            Threat::Lord => "boss",
            Threat::Enemies => "fight",
            Threat::None => "roam",
        }),
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::AssetPlugin;
    use bevy::state::app::StatesPlugin;
    use ts_contracts::{ContractsPlugin, Harm, Strike};

    use super::*;
    use crate::library::{Fight, PEAK, Recipe, Wave, peak};
    use crate::voices::{Group, Heard, Start};

    fn library() -> Library {
        Library::read().unwrap_or_else(|error| panic!("assets/data/audio.ron: {error}"))
    }

    fn waves(library: &Library) -> impl Iterator<Item = (&String, &Recipe, Wave)> {
        let takes = library
            .sounds
            .iter()
            .flat_map(|(name, recipe)| (0..recipe.takes).map(move |take| (name, recipe, take)));
        takes.map(|(name, recipe, take)| (name, recipe, recipe.make(name, take, library.seed)))
    }

    #[test]
    fn every_wave_is_clean_and_has_a_plausible_length_and_level() {
        let library = library();
        let mut bytes = 0;
        for (name, recipe, wave) in waves(&library) {
            let samples = &wave.samples;
            bytes += samples.len() * size_of::<f32>();
            assert!(samples.iter().all(|sample| sample.is_finite()), "{name} is broken");
            assert!(
                (peak(samples) - PEAK).abs() < 1e-3,
                "{name} clips or is empty: {}",
                peak(samples)
            );
            let seconds = wave.seconds();
            assert!((0.03..=10.0).contains(&seconds), "{name} lasts {seconds} s");
            let (first, last) = (samples[0], samples[samples.len() - 1]);
            if recipe.repeats > 0.0 {
                // The seam is no larger than any other step.
                let step = samples
                    .windows(2)
                    .map(|pair| (pair[1] - pair[0]).abs())
                    .fold(0.0, f32::max);
                assert!((first - last).abs() <= step, "{name} clicks at its seam");
            } else {
                assert!(first.abs() < 1e-3 && last.abs() < 1e-3, "{name} clicks: {first} {last}");
            }
            let power = samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
            let level = 10.0 * power.log10();
            assert!((-30.0..-3.0).contains(&level), "{name} has {level} dB");
        }
        assert!(bytes < 30_000_000, "{bytes} bytes");
    }

    #[test]
    fn every_sound_of_the_game_has_an_entry_and_the_frequent_ones_have_variants() {
        let library = library();
        for (sound, name) in names(&library) {
            assert!(library.sounds.contains_key(&name), "{name} is missing for {sound:?}");
            if let Sound::Speech(id) = sound {
                assert!(name.starts_with(id.key()), "{id:?} has the voice of somebody else");
            }
            let is_frequent = matches!(
                sound,
                Sound::Step | Sound::Weapon(_) | Sound::Struck(_) | Sound::HeroHurt | Sound::Speech(_)
            );
            assert!(
                !is_frequent || library.sounds[&name].takes >= 3,
                "{name} is always the same"
            );
        }
        for id in WeaponId::ALL {
            let blow = library.sounds.get(&blow_of(*id));
            let blow = blow.unwrap_or_else(|| panic!("{} is missing", blow_of(*id)));
            assert!(blow.takes >= 3, "{} is always the same", blow_of(*id));
        }
        for kind in EnemyKind::ALL {
            let voice = &library.sounds[&format!("{}-voce", voice_of(&library, *kind).key())];
            assert!(
                voice.speaks && voice.near > 12.0,
                "{kind:?} is not heard before it strikes"
            );
        }
        let studio = Studio::new(library);
        let library = studio.director.library();
        for (sound, name) in names(library) {
            assert_eq!(studio.director.find(&name), studio.entries.get(&sound).copied());
        }
        let blows = WeaponId::ALL
            .iter()
            .filter_map(|id| studio.director.find(&blow_of(*id)));
        let mut entries: Vec<usize> = studio.entries.values().copied().chain(blows).collect();
        entries.sort_unstable();
        entries.dedup();
        let borrow = |kind: &&EnemyKind| voice_of(library, **kind) != **kind;
        let borrowed = 3 * EnemyKind::ALL.iter().filter(borrow).count();
        assert_eq!(
            entries.len(),
            studio.entries.len() - borrowed + WeaponId::ALL.len(),
            "two of them sound the same"
        );
    }

    #[test]
    fn the_forest_and_the_music_only_use_sounds_that_exist() {
        let library = library();
        let forest = &library.forest;
        let of_forest = forest
            .beds
            .iter()
            .map(|bed| &bed.sound)
            .chain(forest.calls.iter().map(|call| &call.sound));
        let of_music = library
            .music
            .values()
            .flat_map(|score| score.parts.iter().map(|part| &part.sound));
        for sound in of_forest.chain(of_music) {
            assert!(library.sounds.contains_key(sound), "{sound} is missing");
        }
        for sound in forest
            .beds
            .iter()
            .map(|bed| &bed.sound)
            .chain(forest.rush.iter().map(|rush| &rush.sound))
        {
            assert!(library.sounds[sound].repeats > 0.0, "{sound} ends");
        }
    }

    /// E15: they do not sound like their elders, and the title does not wait for them.
    #[test]
    fn who_comes_later_has_a_voice_of_his_own_and_until_it_is_made_that_of_his_elder() {
        let library = library();
        for kind in [
            EnemyKind::GiaguaroDOmbra,
            EnemyKind::SentinellaTrivella,
            EnemyKind::TrollDelleRadici,
            EnemyKind::Mapinguari,
            EnemyKind::ColossoDisboscatore,
            EnemyKind::ReDellaFangaia,
        ] {
            for end in ["", "-voce", "-cade"] {
                let name = format!("{}{end}", kind.key());
                let recipe = library.sounds.get(&name);
                let recipe = recipe.unwrap_or_else(|| panic!("{name} is missing"));
                assert!(recipe.late, "the title waits for {name}");
            }
        }
        let mut studio = Studio::new(library);
        while studio.director.finished() < studio.director.needed() {
            studio.director.make_a_little();
        }
        let sounds = |kind| [Sound::Struck(kind), Sound::Voice(kind), Sound::EnemyDown(kind)];
        for kind in EnemyKind::ALL {
            for (sound, elder) in sounds(*kind).into_iter().zip(sounds(kind.elder())) {
                let entry = studio.entry(sound).expect("everybody is heard");
                assert!(studio.director.is_made(entry), "{sound:?} is silent");
                assert_eq!(entry, studio.entries[&elder]);
            }
        }
        while studio.director.make().is_some() {}
        for (sound, entry) in &studio.entries {
            assert_eq!(studio.entry(*sound), Some(*entry));
        }
    }

    #[test]
    fn steps_splash_in_water_and_smack_in_mud_and_the_deeper_it_is_the_louder_and_darker() {
        let mut studio = Studio::new(library());
        let water = studio.director.library().water.clone();
        let step = |depth, is_mud| Puddle { depth, is_mud }.entry(Sound::Step, &water);
        assert_eq!(step(-1.5, false), None, "on a bridge");
        assert_eq!(step(0.0, true), None, "at the edge");
        assert_eq!(step(0.2, false), Some("Step-acqua"));
        assert_eq!(step(0.5, false), Some("Step-guado"));
        assert_eq!([0.2, 0.5].map(|depth| step(depth, true)), [Some("Step-fango"); 2]);
        let [ankle, knee, hip] = [0.1, 0.45, 0.9].map(|depth| water.touch(depth));
        assert!(ankle.gain < knee.gain && knee.gain < hip.gain && hip.gain <= 0.0);
        assert!(ankle.speed > knee.speed && knee.speed > hip.speed && hip.speed > 0.8);

        let mut now = 0.0;
        let mut hear = |studio: &mut Studio, sound: Sound, depth: f32, is_mud: bool| {
            let asked = PlaySound {
                sound,
                at: Some(Vec3::ZERO),
            };
            // The same sound twice at the same moment is heard once.
            now += 1.0;
            let mut out = Count::default();
            let is_wet = studio.splash(now, &Ear::default(), &asked, Puddle { depth, is_mud }, &mut out);
            assert_eq!(out.0.len(), usize::from(is_wet));
            is_wet
        };
        assert!(!hear(&mut studio, Sound::Step, 0.3, false), "it is not made yet");
        while studio.director.make().is_some() {}
        for is_mud in [false, true] {
            for sound in [Sound::Step, Sound::Land] {
                assert!(!hear(&mut studio, sound, -0.4, is_mud));
                assert!(hear(&mut studio, sound, 0.2, is_mud) && hear(&mut studio, sound, 0.6, is_mud));
            }
            assert!(!hear(&mut studio, Sound::HeroHurt, 0.3, is_mud));
        }
        // The heavy steps of large enemies are landings.
        for name in ["Step-acqua", "Step-guado", "Step-fango", "Land-acqua", "Land-fango"] {
            assert!(
                studio.director.library().sounds[name].takes >= 3,
                "{name} is always the same"
            );
        }
    }

    /// The whole way from a message to the ears. There is no device: the test takes the samples itself.
    struct Room {
        app: App,
        stream: crate::platform::Stream,
    }

    impl Room {
        /// A game that has just begun. `volumes` are those of forest and music.
        fn new(library: Library, volumes: [f32; 2]) -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, ContractsPlugin));
            let settings = &mut app.world_mut().resource_mut::<Options>().0;
            settings.volume = 1.0;
            [settings.ambience, settings.music] = volumes;
            let (mut speaker, stream) = Speaker::open(&library.mix);
            let mut studio = Studio::new(library);
            while let Some(wave) = studio.director.make() {
                speaker.keep(wave);
            }
            app.insert_non_send(speaker)
                .insert_resource(studio)
                .add_systems(PostUpdate, perform);
            let mut room = Self { app, stream };
            room.listen(0.1);
            room.go(AppState::InGame);
            room
        }

        fn go<S: bevy::state::state::FreelyMutableState>(&mut self, state: S) {
            self.app.world_mut().resource_mut::<NextState<S>>().set(state);
        }

        /// Goes on for some seconds. Returns how loud they were, in decibels.
        fn listen(&mut self, seconds: f32) -> f32 {
            let (mut power, mut count) = (0.0, 0);
            for _ in 0..(60.0 * seconds) as usize {
                self.app.update();
                for _ in 0..2 * crate::mixer::RATE / 60 {
                    power += self.stream.sample().powi(2);
                    count += 1;
                }
            }
            10.0 * (power / count as f32).max(1e-12).log10()
        }

        fn hear(&mut self, sound: Sound, at: Vec3) -> f32 {
            let at = Some(at);
            self.app.world_mut().write_message(PlaySound { sound, at });
            self.listen(0.5)
        }
    }

    /// A2: people talked in silence, and errands began and ended without a sound.
    #[test]
    fn people_flask_errands_and_bell_are_heard_when_their_message_arrives_and_the_title_does_not_wait_for_them() {
        let people = PersonId::ALL.iter().map(|id| Sound::Speech(*id));
        let news = [Sound::Sip, Sound::ErrandNew, Sound::ErrandDone, Sound::Bell];
        let library = library();
        let names: HashMap<Sound, String> = names(&library).collect();
        let mut room = Room::new(library.clone(), [0.0; 2]);
        for sound in people.chain(news) {
            let recipe = library.sounds.get(&names[&sound]);
            assert!(recipe.is_some_and(|recipe| recipe.late), "{sound:?}");
            let before = room.listen(0.2);
            assert!(before < -90.0, "{before:.0} dB before {sound:?}");
            let heard = room.hear(sound, Vec3::NEG_Z * 2.0);
            assert!(heard > -40.0, "{sound:?} has {heard:.0} dB");
            // Until its echo has gone as well.
            room.listen(9.0);
        }
    }

    /// The same seconds of forest and music are heard twice, once with a talk in them.
    #[test]
    fn music_and_forest_step_back_a_little_while_somebody_talks_and_come_back() {
        let library = library();
        let listen = |volumes: [f32; 2], phase: Phase| {
            let mut room = Room::new(library.clone(), volumes);
            let before = room.listen(4.0);
            room.go(phase);
            room.listen(0.2);
            let during = room.listen(3.0);
            room.go(Phase::Running);
            room.listen(1.0);
            [before, during, room.listen(3.0)]
        };
        for (volumes, least, most) in [([1.0, 0.0], 2.5, 5.0), ([0.0, 1.0], 4.0, 7.5)] {
            let [quiet, talk] = [Phase::Running, Phase::Talking].map(|phase| listen(volumes, phase));
            let less: Vec<f32> = quiet.iter().zip(talk).map(|(quiet, talk)| quiet - talk).collect();
            assert!(less[0].abs() < 0.1 && less[2].abs() < 0.5, "{volumes:?}: {less:.1?}");
            assert!((least..most).contains(&less[1]), "{volumes:?}: {less:.1?}");
        }
    }

    /// E15: nobody tested the way from the water of the world to the sound of a step in it.
    #[test]
    fn a_step_of_the_hero_is_wet_where_the_world_has_water() {
        let world = || {
            let (mut realm, _) = ts_contracts::course();
            // A lake whose surface lies at 5 m, and mud around an island in it.
            realm.solids = realm.solids.with_water(|x, _| (x > 3.0).then_some(5.0));
            realm.places.landmarks.push(Landmark {
                name: "luogo-isola",
                center: Vec3::new(14.0, 5.0, 0.0),
                radius: 4.0,
            });
            realm
        };
        let places = [
            ("Step", Vec3::new(0.0, 4.5, 0.0)),
            // On a bridge
            ("Step", Vec3::new(6.0, 7.0, 0.0)),
            ("Step-acqua", Vec3::new(6.0, 4.85, 0.0)),
            ("Step-guado", Vec3::new(6.0, 4.5, 0.0)),
            ("Step-fango", Vec3::new(14.0, 4.5, 0.0)),
        ];
        for name in ["Step", "Step-acqua", "Step-guado", "Step-fango"] {
            // The others are played as well, but nobody hears them.
            let mut library = library();
            library.sounds.retain(|sound, _| sound.starts_with("Step"));
            let others = library.sounds.iter_mut().filter(|(sound, _)| *sound != name);
            others.for_each(|(_, recipe)| recipe.gain = -120.0);
            let mut room = Room::new(library, [0.0; 2]);
            room.app.insert_resource(world());
            for (wanted, soles) in places {
                let heard = room.hear(Sound::Step, soles);
                assert_eq!(heard > -70.0, name == wanted, "{name} at {soles}: {heard:.0} dB");
                room.listen(2.5);
            }
        }
    }

    /// Remembers which voices begin, and which are told to end.
    #[derive(Default)]
    struct Slots {
        started: Vec<usize>,
        stopped: Vec<usize>,
    }

    impl Output for Slots {
        fn start(&mut self, start: Start) {
            self.started.push(start.slot);
        }

        fn steer(&mut self, _: usize, _: &Heard) {}

        fn stop(&mut self, slot: usize, _: f32) {
            self.stopped.push(slot);
        }
    }

    #[test]
    fn whoever_turns_the_pages_quickly_hears_one_voice_and_not_two() {
        let mut studio = Studio::new(library());
        while studio.director.make().is_some() {}
        let mut say = |now: f32, who: PersonId| {
            let mut out = Slots::default();
            let asked = PlaySound {
                sound: Sound::Speech(who),
                at: Some(Vec3::NEG_Z * 3.0),
            };
            studio.play(f64::from(now), now, &Ear::default(), &asked, &[], &mut out);
            assert_eq!(out.started.len(), 1, "{who:?} is silent");
            (out.started[0], out.stopped)
        };
        let (first, _) = say(1.0, PersonId::Toro);
        let (second, stopped) = say(1.35, PersonId::Toro);
        assert_eq!(stopped, [first], "he has something else to say");
        assert_ne!(first, second);
        assert!(say(1.6, PersonId::Iara).1.is_empty(), "she lets him finish");
        assert!(say(4.0, PersonId::Toro).1.is_empty(), "he had finished");
    }

    /// In the large world the zone of the mud pit is a marsh with real water, and the mud lies on an island in it.
    #[test]
    fn a_puddle_is_as_deep_as_it_stands_above_the_soles_and_mud_is_only_in_its_places() {
        let water = library().water;
        let place = |name, x: f32, radius| Landmark {
            name,
            center: Vec3::X * x,
            radius,
        };
        let small = [place("luogo-fangaia", -66.0, 25.0), place("luogo-tana", 60.0, 25.0)];
        let large = [
            place("luogo-fangaia", -225.0, 120.0),
            place("luogo-isola", -222.0, 25.0),
        ];
        let puddle = |x: f32, soles: f32, landmarks: &[Landmark]| {
            let puddle = Puddle::at(Vec3::new(x, soles, 0.0), 0.5, landmarks, &water);
            ((puddle.depth * 100.0).round(), puddle.is_mud)
        };
        assert_eq!(puddle(-60.0, 0.25, &small), (25.0, true));
        assert_eq!(puddle(0.0, -0.5, &small), (100.0, false), "between the places");
        assert_eq!(puddle(60.0, 2.5, &small), (-200.0, false), "on a bridge");
        assert_eq!(puddle(-220.0, 0.0, &large), (50.0, true));
        assert_eq!(puddle(-150.0, 0.0, &large), (50.0, false), "in the marsh");
    }

    #[test]
    fn the_music_of_a_fight_lingers_and_that_of_a_lord_ends_with_him() {
        let mut studio = Studio::new(library());
        let Fight { begins, ends, lingers } = studio.director.library().fight;
        let nobody = f32::INFINITY;
        assert_eq!(studio.threat(1.0, false, ends - 1.0), Threat::None, "too far away");
        assert_eq!(studio.threat(2.0, false, begins - 1.0), Threat::Enemies);
        assert_eq!(studio.threat(3.0, false, ends - 1.0), Threat::Enemies, "he steps back");
        assert_eq!(studio.threat(3.0 + 0.9 * lingers, false, nobody), Threat::Enemies);
        assert_eq!(studio.threat(3.0 + 1.1 * lingers, false, nobody), Threat::None);

        assert_eq!(studio.threat(50.0, true, 5.0), Threat::Lord);
        assert_eq!(studio.threat(50.1, false, nobody), Threat::None, "he has fallen");
        assert_eq!(studio.threat(60.0, true, 5.0), Threat::Lord);
        assert_eq!(
            studio.threat(60.1, false, begins - 1.0),
            Threat::Enemies,
            "he was not alone"
        );
    }

    #[test]
    fn every_slider_of_the_settings_has_its_group() {
        let settings = Settings {
            effects: 0.2,
            ambience: 0.5,
            music: 7.0,
            ..Settings::default()
        };
        assert_eq!(volumes(&settings), [0.2, 0.5, 1.0]);
        assert_eq!(
            [Group::Effects, Group::Forest, Group::Music].map(|group| group as usize),
            [0, 1, 2]
        );
    }

    /// With the engine's sound it depends on the computer whether there is a device, and it has to go well in both cases.
    #[test]
    fn the_game_plays_on_with_and_without_sound() {
        crate::platform::on_the_thread_for_devices(|| {
            for has_sound in [false, true] {
                let mut app = App::new();
                app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default(), ContractsPlugin));
                if has_sound {
                    app.add_plugins(bevy::audio::AudioPlugin::default());
                }
                app.add_plugins(AudioPlugin);
                app.world_mut().resource_mut::<Options>().0.volume = 0.0;
                assert_eq!(app.world().contains_resource::<Studio>(), has_sound);
                let has_begun = (0..2000).any(|_| {
                    app.update();
                    *app.world().resource::<State<AppState>>().get() == AppState::Title
                });
                assert!(has_begun, "it loads for ever");
                let is_complete = |app: &App| app.world().get_resource::<Studio>().is_none_or(Studio::is_complete);
                assert_eq!(is_complete(&app), !has_sound, "the title has waited for everything");
                let is_soon_complete = (0..5000).any(|_| {
                    app.update();
                    is_complete(&app)
                });
                assert!(is_soon_complete, "what comes late never comes");
                app.world_mut()
                    .resource_mut::<NextState<AppState>>()
                    .set(AppState::InGame);
                for (sound, _) in names(&library()) {
                    app.world_mut().write_message(PlaySound {
                        sound,
                        at: Some(Vec3::X),
                    });
                    app.update();
                }
            }
        });
    }

    /// S3: the key that wakes the output of a browser was never heard, because the clock of the output runs only some frames later.
    #[test]
    fn what_wakes_the_output_is_heard_as_soon_as_it_runs_and_what_is_older_is_forgotten() {
        let asked = |sound| PlaySound { sound, at: None };
        let mut waiting = Waiting::default();
        waiting.put(1.0, asked(Sound::MenuAccept));
        waiting.put(1.2, asked(Sound::MenuMove));
        let heard: Vec<Sound> = waiting.take(1.25).map(|asked| asked.sound).collect();
        assert_eq!(heard, [Sound::MenuAccept, Sound::MenuMove]);
        assert_eq!(waiting.take(1.25).count(), 0, "nothing is heard twice");

        waiting.put(2.0, asked(Sound::Step));
        waiting.put(2.35, asked(Sound::MenuAccept));
        let heard: Vec<Sound> = waiting.take(2.4).map(|asked| asked.sound).collect();
        assert_eq!(heard, [Sound::MenuAccept], "nobody wants to hear the step any more");

        // An output that never runs does not collect anything, and the newest is still there.
        for frame in 0..600 {
            let time = 3.0 + frame as f32 / 60.0;
            waiting.forget(time);
            waiting.put(time, asked(Sound::Step));
        }
        assert!(waiting.0.len() <= Waiting::MOST && waiting.0.capacity() <= 2 * Waiting::MOST);
        assert!(waiting.take(13.0).count() > 0);
    }

    /// The harder the blow, the louder and the deeper. A swarm that stings twice a second is not a hammer.
    #[test]
    fn a_strong_blow_sounds_stronger_than_a_weak_one() {
        let blows = library().blows;
        let [sting, blade, hammer] = [2.5, 7.5, 26.0].map(|damage| blows.touch(damage, false));
        assert!(sting.gain < blade.gain - 3.0 && blade.gain < hammer.gain - 4.0);
        assert!(sting.speed > blade.speed && blade.speed > hammer.speed);
        assert_eq!(blows.touch(blows.usual, false), Touch::PLAIN);
        assert!(blows.touch(7.5, true).gain > blade.gain + 2.0);
        assert!(blows.touch(1e6, true).gain < 10.0 && blows.touch(0.0, false).gain > -20.0);
    }

    /// Counts what is started, and remembers how loud it is.
    #[derive(Default)]
    struct Count(Vec<f32>);

    impl Output for Count {
        fn start(&mut self, start: Start) {
            self.0.push(start.heard.gain);
        }

        fn steer(&mut self, _: usize, _: &Heard) {}

        fn stop(&mut self, _: usize, _: f32) {}
    }

    /// As the fights tell it.
    fn wound(harm: Harm, damage: f32, at: Vec3) -> Wound {
        Wound {
            strike: Strike {
                to: Entity::PLACEHOLDER,
                by: None,
                damage,
                harm,
                at,
                push: Vec3::ZERO,
                stun: 0.0,
            },
            lost: damage,
            is_critical: false,
        }
    }

    #[test]
    fn a_weapon_is_heard_in_what_it_strikes_and_a_power_is_not_taken_for_it() {
        let mut studio = Studio::new(library());
        while studio.director.make().is_some() {}
        let at = Vec3::new(0.0, 0.0, -3.0);
        let mut time = 0.0;
        let mut hear = |sound: Sound, after: f32, harm: Harm, damage: f32| {
            time += after;
            let mut out = Count::default();
            let asked = PlaySound { sound, at: Some(at) };
            let wounds = [wound(harm, damage, at)];
            studio.play(f64::from(time), time, &Ear::default(), &asked, &wounds, &mut out);
            out.0
        };
        let bow = Sound::Weapon(WeaponId::ArcoDiOssidiana);
        let struck = Sound::Struck(EnemyKind::TrollDiFango);
        // Shot at once, and from a fully drawn bow.
        let (quick, drawn) = (9.5, 32.3);
        assert_eq!(
            hear(struck, 1.0, Harm::Arrow, quick).len(),
            1,
            "nobody knows who struck"
        );
        assert_eq!(hear(bow, 1.0, Harm::Arrow, quick).len(), 1);
        let weak = hear(struck, 0.2, Harm::Arrow, quick);
        let strong = hear(struck, 0.3, Harm::Arrow, drawn);
        assert_eq!((weak.len(), strong.len()), (2, 2), "the troll and the arrow");
        assert!(strong.iter().zip(&weak).all(|(strong, weak)| *strong > 1.5 * weak));
        assert_eq!(
            hear(Sound::Scratch, 0.2, Harm::Arrow, quick).len(),
            2,
            "the trunk and the arrow"
        );
        assert_eq!(hear(struck, 3.0, Harm::Arrow, quick).len(), 1, "that was long ago");
        hear(bow, 1.0, Harm::Arrow, quick);
        hear(Sound::Power(PowerId::PioggiaDiSpine), 0.2, Harm::Arrow, quick);
        assert_eq!(
            hear(struck, 0.2, Harm::Thorn, 6.0).len(),
            1,
            "the thorns strike, not the bow"
        );
        assert_eq!(
            hear(struck, 0.2, Harm::Arrow, quick).len(),
            2,
            "the arrow was still on its way"
        );
    }

    /// The fights let only one of all wounds of a step be heard, and which one that is depends on who was asked first.
    #[test]
    fn a_blow_is_not_lost_when_a_power_strikes_in_the_same_moment() {
        let mut studio = Studio::new(library());
        while studio.director.make().is_some() {}
        let mut world = World::new();
        let [hero, drone] = [(); 2].map(|()| world.spawn_empty().id());
        let by = |by: Entity, mut wound: Wound| {
            wound.strike.by = Some(by);
            wound
        };
        let mut time = 0.0;
        let mut hear = |weapon: WeaponId, wounds: &[Wound]| {
            time += 5.0;
            let mut out = Count::default();
            let struck = (Sound::Struck(EnemyKind::DroneSegatore), wounds[0].strike.at);
            for (sound, at) in [(Sound::Weapon(weapon), Vec3::ZERO), struck] {
                let asked = PlaySound { sound, at: Some(at) };
                studio.play(f64::from(time), time, &Ear::default(), &asked, wounds, &mut out);
            }
            out.0
        };
        let glove = WeaponId::GuantoVoltaico;
        let sting = by(hero, wound(Harm::Spark, 2.5, Vec3::new(-9.0, 0.0, -9.0)));
        let fist = by(hero, wound(Harm::Spark, 9.0, Vec3::new(0.0, 0.0, -2.0)));
        let alone = hear(glove, &[fist]);
        assert_eq!(alone.len(), 3, "the glove, the drone, and what the glove does to it");
        assert_eq!(hear(glove, &[fist, sting]), alone);
        let together = hear(glove, &[sting, fist]);
        assert_eq!(together.len(), 3, "the sting comes first");
        assert_eq!(
            together[2], alone[2],
            "as hard as the glove strikes, and not as the sting"
        );
        assert_eq!(hear(glove, &[sting]).len(), 2, "the glove has hit nobody");
        // Other drones have blades that are as hard as an axe.
        let shock = by(hero, wound(Harm::Blunt, 34.0, Vec3::new(0.0, 0.0, -5.0)));
        let cut = by(drone, wound(Harm::Blade, 22.0, Vec3::ZERO));
        let heard = hear(WeaponId::AsciaBipenne, &[shock, cut]);
        assert_eq!(heard.len(), 2, "the hero is cut, and his axe has hit nobody");
    }

    /// A power that goes on for seconds strikes while the hero goes on with his weapon. A blow that hits nobody has to stay a miss.
    #[test]
    fn the_sting_of_a_firefly_is_not_heard_as_a_blow_of_the_weapon() {
        let at = Vec3::new(0.0, 0.0, -3.0);
        let struck = Sound::Struck(EnemyKind::TrollDiFango);
        // The glove sounds when it lands, a bolt flies for a while: seconds until each of them hits, and until a sting falls in between.
        for (weapon, harm, damage, lands, sting) in [
            (WeaponId::GuantoVoltaico, Harm::Spark, 7.2, 0.0, 0.5),
            (WeaponId::BalestraARampino, Harm::Arrow, 17.5, 0.6, 0.3),
        ] {
            let mut studio = Studio::new(library());
            while studio.director.make().is_some() {}
            let mut hear = |time: f32, sound: Sound, harm: Harm, damage: f32| {
                let wound = Wound {
                    strike: Strike {
                        to: Entity::PLACEHOLDER,
                        by: None,
                        damage,
                        harm,
                        at,
                        push: Vec3::ZERO,
                        stun: 0.0,
                    },
                    lost: damage,
                    is_critical: false,
                };
                let mut out = Count::default();
                let asked = PlaySound { sound, at: Some(at) };
                studio.play(f64::from(time), time, &Ear::default(), &asked, &[wound], &mut out);
                out.0.len()
            };
            hear(1.0, Sound::Power(PowerId::SciameDiLucciole), harm, 0.0);
            hear(2.0, Sound::Weapon(weapon), harm, 0.0);
            assert_eq!(
                hear(2.0 + lands, struck, harm, damage),
                2,
                "{weapon:?} strikes the troll"
            );
            hear(4.0, Sound::Weapon(weapon), harm, 0.0);
            // As `ts_powers` lets the swarm of Zeno strike.
            let heard = hear(4.0 + sting, struck, Harm::Spark, 2.5);
            assert_eq!(heard, 1, "the troll alone: {weapon:?} has hit nobody");
        }
    }

    #[test]
    fn the_storyteller_is_known_by_the_names_of_his_lines() {
        let texts = include_str!("../../../assets/i18n/it/story.ftl");
        let keys: Vec<&'static str> = texts
            .lines()
            .filter_map(|line| Some(line.split_once(" = ")?.0))
            .collect();
        let lines = keys.iter().filter(|text| is_of_the_story(&Banner { text }));
        assert!(
            lines.count() >= 7,
            "how are the lines of the story called now? {keys:?}"
        );
        assert!(
            !is_of_the_story(&Banner { text: "avviso-altare" }),
            "nobody speaks here"
        );
    }

    #[test]
    fn only_somebody_who_swings_or_flies_hears_the_air() {
        let fast = Vec3::new(6.0, -8.0, 0.0);
        assert_eq!(air(fast, true, Way::Free), 0.0, "he runs");
        assert_eq!(air(fast, true, Way::Dash), 0.0, "he dodges");
        assert_eq!(air(fast, false, Way::Climb(0, 1.0)), 0.0, "he climbs");
        assert_eq!(air(fast, false, Way::Free), 10.0, "he falls");
        assert_eq!(air(fast, false, Way::Vine(3)), 10.0, "he swings");
    }

    #[test]
    fn every_moment_has_its_music() {
        let library = library();
        let running = Some(Phase::Running);
        let moments = [
            (AppState::Title, None, Threat::None, "title"),
            (AppState::CharacterSelect, None, Threat::None, "title"),
            (AppState::InGame, running, Threat::None, "roam"),
            (AppState::InGame, running, Threat::Enemies, "fight"),
            (AppState::InGame, running, Threat::Lord, "boss"),
            (AppState::InGame, Some(Phase::Paused), Threat::Lord, "boss"),
            (AppState::InGame, Some(Phase::Fallen), Threat::Lord, "fallen"),
            (AppState::InGame, Some(Phase::Won), Threat::None, "victory"),
        ];
        for (state, phase, threat, music) in moments {
            assert_eq!(mood(state, phase, threat), Some(music));
            assert!(library.music.contains_key(music));
        }
        assert_eq!(mood(AppState::Loading, None, Threat::None), None);
    }
}
