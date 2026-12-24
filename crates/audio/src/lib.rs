//! `ts_audio` (engine): everything that is heard. There are no sound files: every wave is made from `assets/data/audio.ron` while loading.
//!
//! The next weapon, power or enemy: its entries under `sounds`, named by its `key()` (see [`names`] and [`blow_of`]). A test says which one
//! is missing. Any other sound that the game plays: an entry named like its value in `ts_contracts::Sound`, and a line in [`names`]. The
//! next voice of the forest, animal, wind or rush of air: an entry under `forest`. The next mood of the music: an entry under `music` and
//! a line in [`mood`]. A sound that no mixture of the present layers can make: one more kind of layer in `layers.rs`.
//! `examples/listen.rs` writes everything into files, to look at and to listen to.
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
    AppState, Banner, Body, Enemy, Hero, Life, Loading, MainCamera, Options, Phase, PlaySound, Realm, Sound, Way, Wound,
};
use ts_core::{EnemyKind, PowerId, WeaponId};

use crate::blows::Weapons;
use crate::director::{Director, Moment, Output};
use crate::library::{Library, Touch};
use crate::platform::Speaker;
use crate::voices::Ear;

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
            .add_systems(Update, prepare.run_if(|studio: Res<Studio>| !studio.is_ready))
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
        MenuMove,
        MenuAccept,
        MenuBack,
    );
    let plain = plain.into_iter().map(|(sound, name)| (sound, name.to_owned()));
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
    plain.chain(weapons).chain(powers).chain(enemies)
}

/// Whose sounds an enemy has: its own, or as long as it has none those of the first of its family.
fn voice_of(library: &Library, kind: EnemyKind) -> EnemyKind {
    if library.sounds.contains_key(kind.key()) {
        kind
    } else {
        kind.elder()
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

    /// Plays what the game asks for. A blow that lands is heard as what it strikes and as the weapon that strikes, and as hard as it is.
    /// `time` is the clock of the game, by which blows and shots go.
    fn play(&mut self, now: f64, time: f32, ear: &Ear, asked: &PlaySound, wounds: &[Wound], out: &mut impl Output) {
        let Some(entry) = self.entries.get(&asked.sound).copied() else {
            return;
        };
        let is_pain = matches!(asked.sound, Sound::Struck(_) | Sound::HeroHurt);
        let wounds = wounds.iter().filter(|wound| is_pain && wound.lost > 0.0);
        let wound = wounds.clone().find(|wound| Some(wound.strike.at) == asked.at);
        let touch = wound.map_or(Touch::PLAIN, |wound| self.touch(wound));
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

/// Makes the waves, a few in every frame.
fn prepare(
    time: Res<Time<Real>>,
    mut studio: ResMut<Studio>,
    mut speaker: NonSendMut<Speaker>,
    mut loading: ResMut<Loading>,
) {
    let start = Instant::now();
    let slice = (SHARE * time.delta_secs()).clamp(SLICE.0, SLICE.1);
    while start.elapsed().as_secs_f32() < slice {
        match studio.director.make() {
            Some(wave) => speaker.keep(wave),
            None => {
                studio.is_ready = true;
                break;
            }
        }
    }
    studio.work += start.elapsed().as_secs_f32();
    let (finished, count) = (studio.director.finished(), studio.director.count());
    if studio.is_ready {
        debug!("{count} waves made in {:.2} s", studio.work);
        loading.report(PART, 1.0);
    } else {
        loading.report(PART, (finished as f32 / count.max(1) as f32).min(0.99));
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
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    realm: Option<Res<Realm>>,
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
        studio.play(now, clock.elapsed_secs(), &ear, &asked, &hurt, &mut *speaker);
    }

    let phase = phase.map(|phase| *phase.get());
    let (fight, shy_of) = (studio.director.library().fight, studio.director.library().forest.shy_of);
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
    let is_fighting = studio.fight_ends > time;
    if nearest < if is_fighting { fight.ends } else { fight.begins } {
        studio.fight_ends = time + fight.lingers;
    }
    let is_fight = phase.is_some() && studio.fight_ends > time;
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
        mood: mood(*state.get(), phase, is_fight),
        is_paused: phase == Some(Phase::Paused),
        is_watched: is_fight || nearest < shy_of,
        is_told: studio.line_ends > time,
        speed,
        home: &home,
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

/// Which music belongs to this moment.
fn mood(state: AppState, phase: Option<Phase>, is_fight: bool) -> Option<&'static str> {
    match (state, phase) {
        (AppState::Loading, _) => None,
        (AppState::Title | AppState::MainMenu | AppState::CharacterSelect, _) => Some("title"),
        (AppState::InGame, Some(Phase::Won)) => Some("victory"),
        (AppState::InGame, Some(Phase::Fallen)) => Some("fallen"),
        (AppState::InGame, _) if is_fight => Some("fight"),
        (AppState::InGame, _) => Some("roam"),
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::AssetPlugin;
    use bevy::state::app::StatesPlugin;
    use ts_contracts::{ContractsPlugin, Harm, Strike};

    use super::*;
    use crate::library::{PEAK, Recipe, Wave, peak};
    use crate::voices::{Heard, Start};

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
            let is_frequent = matches!(
                sound,
                Sound::Step | Sound::Weapon(_) | Sound::Struck(_) | Sound::HeroHurt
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

    /// With the engine's sound it depends on the computer whether there is a device, and it has to go well in both cases.
    #[test]
    fn the_game_plays_on_with_and_without_sound() {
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
            (AppState::Title, None, false, "title"),
            (AppState::CharacterSelect, None, false, "title"),
            (AppState::InGame, running, false, "roam"),
            (AppState::InGame, running, true, "fight"),
            (AppState::InGame, Some(Phase::Fallen), true, "fallen"),
            (AppState::InGame, Some(Phase::Won), false, "victory"),
        ];
        for (state, phase, is_fight, music) in moments {
            assert_eq!(mood(state, phase, is_fight), Some(music));
            assert!(library.music.contains_key(music));
        }
        assert_eq!(mood(AppState::Loading, None, false), None);
    }
}
