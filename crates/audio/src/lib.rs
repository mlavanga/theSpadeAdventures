//! `ts_audio` (engine): everything that is heard. There are no sound files: every wave is made from `assets/data/audio.ron` while loading.
//!
//! The next sound: one entry under `sounds` in the data, and, if the game itself plays it, its name in [`names`] below. The next voice of
//! the forest, animal, wind or rush of air: an entry under `forest`. The next mood of the music: an entry under `music` and a line in
//! [`mood`]. A sound that no mixture of the present layers can make: one more kind of layer in `layers.rs`. `examples/listen.rs` writes
//! everything into files, to look at and to listen to.
//!
//! ```text
//! data ─ library ─ layers ─ synth                 waves, made while loading
//! game ─ director ┬ voices                        who may sound, and how it arrives at the camera
//!                 ├ forest, music                 what happens by itself
//!                 └ native (mixer) or browser     whoever makes it audible
//! ```

use bevy::platform::collections::HashMap;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use ts_contracts::{AppState, Body, Enemy, Hero, Life, Loading, MainCamera, Options, Phase, PlaySound, Realm, Sound};
use ts_core::{EnemyKind, PowerId, WeaponId};

use crate::director::{Director, Moment};
use crate::library::Library;
use crate::platform::Speaker;
use crate::voices::Ear;

mod director;
mod forest;
mod layers;
mod library;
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
fn names() -> impl Iterator<Item = (Sound, &'static str)> {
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
        SpiderHiss,
        DroneSaw,
        TrollRoar,
        Ambush,
        Seed,
        LevelUp,
        Altar,
        Victory,
        MenuMove,
        MenuAccept,
        MenuBack,
    );
    let weapons = WeaponId::ALL.iter().map(|id| (Sound::Weapon(*id), of_weapon(*id)));
    let powers = PowerId::ALL.iter().map(|id| (Sound::Power(*id), of_power(*id)));
    let enemies = EnemyKind::ALL.iter();
    let enemies = enemies.flat_map(|kind| [(Sound::Struck(*kind), "Hit"), (Sound::EnemyDown(*kind), "EnemyDown")]);
    plain
        .into_iter()
        .map(stand_in)
        .chain(weapons)
        .chain(powers)
        .chain(enemies)
}

/// Not every weapon, power and enemy has a sound of its own yet. This is the nearest one.
fn stand_in((sound, name): (Sound, &'static str)) -> (Sound, &'static str) {
    let name = match sound {
        Sound::Scratch => "Hit",
        Sound::Evaded => "Whoosh",
        Sound::PowerReady => "MenuMove",
        _ => name,
    };
    (sound, name)
}

fn of_weapon(id: WeaponId) -> &'static str {
    match id {
        WeaponId::ArcoDiOssidiana | WeaponId::BalestraARampino => "Bow",
        WeaponId::LameGemelle | WeaponId::FalceDiLuna => "Blade",
        WeaponId::MartelloSismico | WeaponId::AsciaBipenne => "Heavy",
        WeaponId::BastoneDelleMaree => "Water",
        WeaponId::GuantoVoltaico => "Spark",
    }
}

fn of_power(id: PowerId) -> &'static str {
    match id {
        PowerId::PioggiaDiSpine | PowerId::BalzoDelGiaguaro => "Whoosh",
        PowerId::ScossaTellurica => "Shockwave",
        PowerId::CortecciaDiFerro => "Heavy",
        PowerId::MareaCurativa => "Heal",
        PowerId::SpiritoDellAnaconda => "Water",
        PowerId::ImpulsoEmp | PowerId::SciameDiLucciole => "Spark",
    }
}

#[derive(Resource)]
struct Studio {
    director: Director,
    /// Entry of every sound of the game.
    entries: HashMap<Sound, usize>,
    is_ready: bool,
    /// Seconds that went into making the waves.
    work: f32,
    /// Seconds of real time until which it still counts as a fight.
    fight_ends: f32,
}

impl Studio {
    fn new(library: Library) -> Self {
        let director = Director::new(library);
        let entries = names().filter_map(|(sound, name)| Some((sound, director.find(name)?)));
        let entries = entries.collect();
        Self {
            director,
            entries,
            is_ready: false,
            work: 0.0,
            fight_ends: 0.0,
        }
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
    options: Res<Options>,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    realm: Option<Res<Realm>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    heroes: Query<(&GlobalTransform, Option<&Body>), With<Hero>>,
    enemies: Query<(&GlobalTransform, &Life), With<Enemy>>,
    mut volume: Local<Option<f32>>,
) {
    let wanted = options.0.volume.clamp(0.0, 1.0);
    if *volume != Some(wanted) {
        speaker.volume(wanted);
        *volume = Some(wanted);
    }
    let Some(now) = speaker.now() else {
        // Nobody wants to hear all of this later.
        sounds.clear();
        return;
    };
    let studio = &mut *studio;
    let ear = cameras.iter().next().map_or_else(Ear::default, |camera| Ear {
        at: camera.translation(),
        right: camera.right().into(),
        ahead: camera.forward().into(),
    });
    for PlaySound { sound, at } in sounds.read() {
        if let Some(entry) = studio.entries.get(sound) {
            studio.director.play(now, &ear, *entry, *at, &mut *speaker);
        }
    }

    let phase = phase.map(|phase| *phase.get());
    let fight = &studio.director.library().fight;
    let is_fighting = studio.fight_ends > time.elapsed_secs();
    let reach = if is_fighting { fight.ends } else { fight.begins };
    // If there are several heroes, the one that the camera follows.
    let hero = heroes.iter().min_by(|(a, _), (b, _)| {
        let far = |hero: &GlobalTransform| hero.translation().distance_squared(ear.at);
        far(a).total_cmp(&far(b))
    });
    let is_near = |hero: &GlobalTransform| {
        enemies
            .iter()
            .any(|(enemy, life)| life.now > 0.0 && enemy.translation().distance(hero.translation()) < reach)
    };
    if hero.is_some_and(|(place, _)| is_near(place)) {
        studio.fight_ends = time.elapsed_secs() + fight.lingers;
    }
    let is_fight = phase.is_some() && studio.fight_ends > time.elapsed_secs();
    let home = |name: &str| {
        let landmarks = &realm.as_ref()?.places.landmarks;
        let landmark = landmarks.iter().find(|landmark| landmark.name == name)?;
        Some((landmark.center, landmark.radius))
    };
    let speed = hero.and_then(|(_, body)| Some(body?.mover.velocity.length()));
    let moment = Moment {
        ear,
        mood: mood(*state.get(), phase, is_fight),
        is_paused: phase == Some(Phase::Paused),
        is_fight,
        speed: speed.filter(|_| phase == Some(Phase::Running)).unwrap_or(0.0),
        home: &home,
    };
    studio.director.go_on(now, &moment, &mut *speaker);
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
    use ts_contracts::ContractsPlugin;

    use super::*;
    use crate::library::{PEAK, Recipe, Wave, peak};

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
        for (sound, name) in names() {
            assert!(library.sounds.contains_key(name), "{sound:?} is missing");
            let is_frequent = matches!(
                sound,
                Sound::Step | Sound::Weapon(_) | Sound::Struck(_) | Sound::HeroHurt
            );
            assert!(
                !is_frequent || library.sounds[name].takes >= 3,
                "{sound:?} is always the same"
            );
        }
        let studio = Studio::new(library);
        for (sound, name) in names() {
            assert_eq!(studio.director.find(name), studio.entries.get(&sound).copied());
        }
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
            for (sound, _) in names() {
                app.world_mut().write_message(PlaySound {
                    sound,
                    at: Some(Vec3::X),
                });
                app.update();
            }
        }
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
