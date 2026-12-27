//! Listens to the finished sounds in place of a player, with numbers: how loud something is, where it lies between low and high, and
//! what is heard over what. Only for tests.

use std::f32::consts::PI;
use std::sync::Arc;

use glam::Vec3;
use ts_core::{EnemyKind, PersonId, PowerId, WeaponId};

use crate::director::{Director, Moment};
use crate::library::{Library, Touch, Wave};
use crate::mixer::{CHUNK, Mixer, RATE};
use crate::synth::decibel;
use crate::voices::Ear;

/// Third octaves from 50 Hz to 12.5 kHz.
const BANDS: usize = 25;

/// What the ear makes of a sound.
struct Heard {
    /// Loudest 0.4 seconds in decibels (ITU-R BS.1770).
    loud: f32,
    /// Energy in each third octave, as the ear weighs it.
    bands: [f32; BANDS],
}

impl Heard {
    fn new(sides: &[&[f32]], rate: f32) -> Self {
        let weighed: Vec<Vec<f32>> = sides.iter().map(|side| weigh(side, rate)).collect();
        let count = weighed[0].len();
        let power = |index: usize| weighed.iter().map(|side| side[index] * side[index]).sum::<f32>();
        let window = (0.4 * rate) as usize;
        let (mut sum, mut most) = (0.0_f64, 0.0_f64);
        for index in 0..count {
            sum += f64::from(power(index));
            if index >= window {
                sum -= f64::from(power(index - window));
            }
            most = most.max(sum);
        }
        let mut bands = [0.0; BANDS];
        for side in &weighed {
            // In pieces, so that a long sound does not need a long transform.
            for piece in side.chunks(1 << 14) {
                let (length, energy) = spectrum(piece);
                for (index, energy) in energy.into_iter().enumerate().skip(1) {
                    let band = (3.0 * libm::log2f(index as f32 * rate / length as f32 / 44.7)).floor();
                    if (0.0..BANDS as f32).contains(&band) {
                        bands[band as usize] += energy / length as f32;
                    }
                }
            }
        }
        Self {
            loud: level((most / window as f64) as f32),
            bands,
        }
    }

    /// The part of its energy that lies above a frequency.
    fn above(&self, hz: f32) -> f32 {
        let first = (3.0 * libm::log2f(hz / 44.7)).round() as usize;
        self.bands[first..].iter().sum::<f32>() / self.bands.iter().sum::<f32>()
    }

    /// Half of its energy is below, and half above.
    fn middle(&self) -> f32 {
        let half = 0.5 * self.bands.iter().sum::<f32>();
        let mut sum = 0.0;
        let band = self.bands.iter().position(|energy| {
            sum += energy;
            sum >= half
        });
        50.0 * libm::exp2f(band.unwrap_or(0) as f32 / 3.0)
    }

    /// 0 for two sounds with the same colour, 1 for two that have nothing in common. Neighbouring bands count as half the same.
    fn differs(&self, other: &Self) -> f32 {
        let blurred = |heard: &Self| {
            let sum: f32 = heard.bands.iter().sum();
            let at = |band: usize| heard.bands.get(band).copied().unwrap_or(0.0) / sum;
            std::array::from_fn::<f32, BANDS, _>(|band| {
                0.25 * at(band.wrapping_sub(1)) + 0.5 * at(band) + 0.25 * at(band + 1)
            })
        };
        let (one, two) = (blurred(self), blurred(other));
        0.5 * one.iter().zip(two).map(|(a, b)| (a - b).abs()).sum::<f32>()
    }
}

fn level(power: f32) -> f32 {
    -0.691 + 10.0 * libm::log10f(power.max(1e-12))
}

/// Takes away what the ear hardly notices and lifts what it notices more (K-weighting).
fn weigh(samples: &[f32], rate: f32) -> Vec<f32> {
    let shelf = |k: f32| {
        let (high, band, q) = (1.584_864_7_f32, 1.258_720_9_f32, 0.707_175_24_f32);
        let one = 1.0 + k / q + k * k;
        let back = [2.0 * (k * k - 1.0) / one, (1.0 - k / q + k * k) / one];
        let ahead = [
            high + band * k / q + k * k,
            2.0 * (k * k - high),
            high - band * k / q + k * k,
        ];
        (ahead.map(|x| x / one), back)
    };
    let pass = |k: f32| {
        let q = 0.500_327_04_f32;
        let one = 1.0 + k / q + k * k;
        (
            [1.0, -2.0, 1.0],
            [2.0 * (k * k - 1.0) / one, (1.0 - k / q + k * k) / one],
        )
    };
    let mut out = samples.to_vec();
    for (ahead, back) in [
        shelf(libm::tanf(PI * 1_681.974_5 / rate)),
        pass(libm::tanf(PI * 38.135_47 / rate)),
    ] {
        let (mut one, mut two) = (0.0_f64, 0.0_f64);
        let ([a, b, c], [d, e]) = (ahead.map(f64::from), back.map(f64::from));
        for value in &mut out {
            let x = f64::from(*value);
            let y = a * x + one;
            one = b * x - d * y + two;
            two = c * x - e * y;
            *value = y as f32;
        }
    }
    out
}

/// Energy of every frequency, and the length of the transform.
fn spectrum(samples: &[f32]) -> (usize, Vec<f32>) {
    let length = samples.len().next_power_of_two();
    let bits = length.trailing_zeros();
    let mut real = vec![0.0; length];
    let mut other = vec![0.0; length];
    for (index, sample) in samples.iter().enumerate() {
        real[index.reverse_bits() >> (usize::BITS - bits)] = *sample;
    }
    let mut half = 1;
    while half < length {
        for turn in 0..half {
            let (sine, cosine) = libm::sincosf(-PI * turn as f32 / half as f32);
            for low in (turn..length).step_by(2 * half) {
                let high = low + half;
                let x = real[high] * cosine - other[high] * sine;
                let y = real[high] * sine + other[high] * cosine;
                (real[high], other[high]) = (real[low] - x, other[low] - y);
                (real[low], other[low]) = (real[low] + x, other[low] + y);
            }
        }
        half *= 2;
    }
    let energy = (0..length / 2).map(|index| real[index] * real[index] + other[index] * other[index]);
    (length, energy.collect())
}

/// The enemies that have sounds of their own.
fn voiced() -> impl Iterator<Item = EnemyKind> {
    let library = library();
    let has_own = move |kind: &EnemyKind| library.sounds.contains_key(kind.key());
    EnemyKind::ALL.iter().copied().filter(has_own)
}

fn library() -> Library {
    Library::read().unwrap_or_else(|error| panic!("assets/data/audio.ron: {error}"))
}

/// A sound as it is played close to the hero.
fn sample(library: &Library, name: &str) -> Heard {
    let recipe = &library.sounds.get(name).unwrap_or_else(|| panic!("{name} is missing"));
    let gain = decibel(recipe.gain + library.mix.master);
    let quiet = |rate: f32| vec![0.0; (0.4 * rate) as usize];
    // All its variants one after the other.
    let mut all = Vec::new();
    let mut rate = 0.0;
    for take in 0..recipe.takes {
        let wave = recipe.make(name, take, library.seed);
        rate = wave.rate as f32;
        all.extend(wave.samples.iter().map(|sample| gain * sample));
        all.extend(quiet(rate));
    }
    Heard::new(&[&all], rate)
}

/// Each of its variants alone, as it is played close to the hero.
fn takes(library: &Library, name: &str) -> Vec<Heard> {
    let recipe = &library.sounds.get(name).unwrap_or_else(|| panic!("{name} is missing"));
    let gain = decibel(recipe.gain + library.mix.master);
    let take = |take: u32| {
        let Wave { samples, rate } = recipe.make(name, take, library.seed);
        let silence = std::iter::repeat_n(0.0, (0.4 * rate as f32) as usize);
        let played: Vec<f32> = samples.iter().map(|sample| gain * sample).chain(silence).collect();
        Heard::new(&[&played], rate as f32)
    };
    (0..recipe.takes).map(take).collect()
}

fn murmurs() -> impl Iterator<Item = String> {
    PersonId::ALL.iter().map(|id| format!("{}-voce", id.key()))
}

/// What the story brings.
const NEWS: [&str; 4] = ["Sip", "ErrandNew", "ErrandDone", "Bell"];

fn blows() -> impl Iterator<Item = String> {
    WeaponId::ALL.iter().map(|id| format!("{}-colpo", id.key()))
}

/// Everything that is close to the hero and that he causes or suffers.
fn close() -> Vec<String> {
    let weapons = WeaponId::ALL.iter().map(|id| id.key().to_owned());
    let powers = PowerId::ALL.iter().map(|id| id.key().to_owned());
    let enemies = voiced().flat_map(|kind| ["", "-voce", "-cade"].map(|end| format!("{}{end}", kind.key())));
    let others = [
        "Scratch",
        "HeroHurt",
        "Evaded",
        "PowerReady",
        "CannotCast",
        "Cast",
        "Whoosh",
        "VineGrab",
    ];
    weapons
        .chain(blows())
        .chain(powers)
        .chain(enemies)
        .chain(murmurs())
        .chain(NEWS.map(Into::into))
        .chain(others.map(Into::into))
        .collect()
}

#[test]
fn the_measure_measures() {
    let tone = |hz: f32, rate: f32| -> Vec<f32> {
        (0..rate as usize)
            .map(|index| 0.5 * libm::sinf(2.0 * PI * hz * index as f32 / rate))
            .collect()
    };
    for rate in [22_050.0, 44_100.0, 48_000.0] {
        let heard = Heard::new(&[&tone(997.0, rate)], rate);
        // A tone of 997 Hz at full scale has −3.01 dB.
        assert!((heard.loud + 9.03).abs() < 0.1, "{rate}: {}", heard.loud);
        assert!((heard.middle() - 1000.0).abs() < 60.0, "{}", heard.middle());
        assert!(heard.above(1300.0) < 0.01 && heard.above(700.0) > 0.99);
        assert!(heard.differs(&Heard::new(&[&tone(3000.0, rate)], rate)) > 0.99);
        assert!(heard.differs(&Heard::new(&[&tone(990.0, rate)], rate)) < 0.05);
    }
}

/// Names of the sounds for which `complain` has something to say, with what it says.
fn complaints(complain: impl Fn(&Heard) -> Option<String>) -> String {
    let library = library();
    let all = close().into_iter();
    let bad = all.filter_map(|name| complain(&sample(&library, &name)).map(|text| format!("{name}: {text}")));
    bad.collect::<Vec<_>>().join(", ")
}

/// Loudness of the part that lies above a frequency.
fn high(heard: &Heard, hz: f32) -> f32 {
    heard.loud + 10.0 * libm::log10f(heard.above(hz).max(1e-6))
}

#[test]
fn nothing_close_to_the_hero_is_shrill() {
    let shrill = complaints(|heard| {
        let (share, loud) = (heard.above(4000.0), high(heard, 3000.0));
        (share > 0.2 || loud > -21.0).then(|| format!("{share:.2} above 4 kHz, {loud:.1} dB above 3 kHz"))
    });
    assert_eq!(shrill, "");
}

/// The loudspeakers of a tablet or a laptop have nothing below 300 Hz. Whoever plays there has to feel the blows as well.
#[test]
fn everything_that_counts_is_heard_on_a_small_loudspeaker() {
    let silent = complaints(|heard| {
        let small = high(heard, 315.0);
        (small < -29.0).then(|| format!("{small:.1} dB of {:.1}", heard.loud))
    });
    assert_eq!(silent, "");
}

/// What looks alike sounds alike: a player who does not look has to know what it was.
#[test]
fn weapons_blows_enemies_and_people_are_told_apart() {
    let library = library();
    let of = |names: Vec<String>| -> Vec<(String, Heard)> {
        names
            .into_iter()
            .map(|name| (name.clone(), sample(&library, &name)))
            .collect()
    };
    let enemies = |end: &str| voiced().map(|kind| format!("{}{end}", kind.key())).collect::<Vec<_>>();
    let weapons = WeaponId::ALL.iter().map(|id| id.key().to_owned()).collect();
    let powers = PowerId::ALL.iter().map(|id| id.key().to_owned()).collect();
    let mut alike = Vec::new();
    for (group, least) in [
        (of(weapons), 0.30),
        (of(blows().collect()), 0.22),
        (of(powers), 0.25),
        (of(enemies("")), 0.30),
        (of(enemies("-voce")), 0.30),
        (of(enemies("-cade")), 0.25),
        (of(murmurs().collect()), 0.30),
    ] {
        for (index, (name, heard)) in group.iter().enumerate() {
            for (other, there) in &group[index + 1..] {
                let differs = heard.differs(there);
                if differs < least {
                    alike.push(format!("{name} and {other}: {differs:.2}"));
                }
            }
        }
    }
    assert!(alike.is_empty(), "too much alike: {}", alike.join(", "));
}

#[test]
fn a_blow_that_the_hero_takes_is_duller_than_every_blow_that_he_lands() {
    let library = library();
    let hurt = sample(&library, "HeroHurt").above(1000.0);
    assert!(hurt < 0.1, "{hurt:.2} of it is above 1 kHz");
    let power = |heard: &Heard| libm::powf(10.0, 0.1 * heard.loud);
    let mut dull = Vec::new();
    for blow in blows() {
        let weapon = sample(&library, &blow);
        for kind in voiced() {
            let enemy = sample(&library, kind.key());
            // Both are heard together.
            let bright = weapon.above(1000.0) * power(&weapon) + enemy.above(1000.0) * power(&enemy);
            let share = bright / (power(&weapon) + power(&enemy));
            if share < 1.5 * hurt {
                dull.push(format!(
                    "{blow} on {}: {share:.2}, {hurt:.2} when he is hurt",
                    kind.key()
                ));
            }
        }
    }
    assert!(dull.is_empty(), "{}", dull.join(", "));
}

/// A place to listen to the game: director and mixer with all their waves.
struct Stage {
    director: Director,
    mixer: Mixer,
}

const STILL: Moment = Moment {
    ear: Ear {
        at: Vec3::ZERO,
        right: Vec3::X,
        ahead: Vec3::NEG_Z,
    },
    height: 2.0,
    mood: None,
    is_paused: false,
    is_watched: false,
    is_told: false,
    is_talking: false,
    speed: 0.0,
    home: &|_| None,
    // The toucan is back, and the generator still runs: everything that there is can be heard.
    is_settled: &|quest| quest == "rami",
};

impl Stage {
    fn new(library: Library) -> Self {
        let mut director = Director::new(library);
        let mut mixer = Mixer::new(&director.library().mix);
        while let Some(wave) = director.make() {
            mixer.keep(Arc::<Wave>::new(wave));
        }
        mixer.volume(1.0);
        Self { director, mixer }
    }

    /// Plays something at a place, now.
    fn sound(&mut self, name: &str, at: Vec3) {
        let sound = self.director.find(name).unwrap_or_else(|| panic!("{name} is missing"));
        let now = self.mixer.now();
        self.director
            .play(now, &STILL.ear, sound, Some(at), Touch::PLAIN, &mut self.mixer);
    }

    /// Goes on for some seconds and gives back what was heard on the left and on the right.
    fn listen(&mut self, seconds: f32, moment: &Moment) -> [Vec<f32>; 2] {
        let mut sides = [Vec::new(), Vec::new()];
        for chunk in 0..(seconds * RATE as f32) as usize / CHUNK {
            if chunk % 11 == 0 {
                let now = self.mixer.now();
                self.director.go_on(now, moment, &mut self.mixer);
            }
            let mut out = [[0.0; 2]; CHUNK];
            self.mixer.fill(&mut out);
            for [left, right] in out {
                sides[0].push(left);
                sides[1].push(right);
            }
        }
        sides
    }
}

fn both(sides: &[Vec<f32>; 2]) -> Heard {
    Heard::new(&[&sides[0], &sides[1]], RATE as f32)
}

/// Loudness of everything together, not only of the loudest part.
fn whole(sides: &[Vec<f32>; 2]) -> f32 {
    let power = |side: &Vec<f32>| {
        let weighed = weigh(side, RATE as f32);
        weighed.iter().map(|x| x * x).sum::<f32>() / side.len() as f32
    };
    level(power(&sides[0]) + power(&sides[1]))
}

/// S4: the speeds are those of the real hero. He swings with 7 to 10 metres per second and falls with up to 18.
#[test]
fn the_air_of_a_swing_is_heard_and_grows_with_its_speed() {
    let roam = |speed| Moment {
        mood: Some("roam"),
        speed,
        ..STILL
    };
    let mut stage = Stage::new(library());
    stage.listen(3.0, &roam(0.0));
    let still = stage.listen(20.0, &roam(0.0));
    let around = both(&still);
    // The air alone
    let mut library = library();
    library.forest.beds.clear();
    library.forest.calls.clear();
    let mut stage = Stage::new(library);
    let mut at = |speed: f32| {
        stage.listen(0.5, &Moment { speed, ..STILL });
        let sides = stage.listen(4.0, &Moment { speed, ..STILL });
        (whole(&sides), both(&sides))
    };
    let swings = [7.0, 8.0, 10.0, 14.0, 18.0].map(&mut at);
    let less = whole(&still) - swings[1].0;
    assert!(
        less < 1.5,
        "at 8 m/s it is {less:.1} dB softer than all the rest together"
    );
    let second = |heard: &Heard, seconds: f32| heard.bands.map(|energy| energy / seconds);
    let pairs = second(&swings[0].1, 4.0).into_iter().zip(second(&around, 20.0));
    let best = pairs
        .map(|(air, rest)| 10.0 * libm::log10f(air / rest))
        .fold(-99.0, f32::max);
    assert!(
        best > 6.0,
        "at 7 m/s it is {best:.1} dB above the rest in its best band"
    );
    for (pair, least) in swings.windows(2).zip([0.8, 1.5, 3.0, 2.0]) {
        let more = pair[1].0 - pair[0].0;
        assert!(more > least, "it does not grow any more: {more:.1} dB");
    }
    assert!(
        at(0.0).0 < -60.0 && at(4.5).0 < -60.0,
        "nobody hears it after the landing"
    );
}

/// E15: the lords of the zones are deeper and larger than their elders, and they are heard from farther away.
#[test]
fn a_lord_sounds_deeper_and_larger_than_his_elder() {
    let library = library();
    for lord in EnemyKind::ALL.iter().filter(|kind| kind.is_boss()) {
        for end in ["", "-voce", "-cade"] {
            let [(name, own), (_, elder)] = [*lord, lord.elder()].map(|kind| {
                let name = format!("{}{end}", kind.key());
                let heard = sample(&library, &name);
                (name, heard)
            });
            assert!(own.middle() < elder.middle(), "{name}: {} Hz", own.middle());
            assert!(own.loud >= elder.loud, "{name}: {:.1} dB, {:.1}", own.loud, elder.loud);
            let reach = |kind: EnemyKind| library.sounds[&format!("{}{end}", kind.key())].reach;
            assert!(reach(*lord) >= 1.2 * reach(lord.elder()), "{name}");
        }
    }
}

/// The drums of the fight, slower and lower.
#[test]
fn the_music_of_a_lord_is_slower_and_lower_than_that_of_a_fight() {
    let library = library();
    let [boss, fight] = ["boss", "fight"].map(|mood| &library.music[mood]);
    assert!(boss.step > 1.2 * fight.step && boss.key < fight.key);
    let mut stage = Stage::new(library.clone());
    let [boss, fight] = ["boss", "fight"].map(|mood| {
        let moment = Moment {
            mood: Some(mood),
            is_watched: true,
            ..STILL
        };
        stage.listen(5.0, &moment);
        both(&stage.listen(12.0, &moment))
    });
    assert!(
        boss.middle() < fight.middle(),
        "{} and {} Hz",
        boss.middle(),
        fight.middle()
    );
    let louder = boss.loud - fight.loud;
    assert!((-3.0..3.0).contains(&louder), "{louder:.1} dB louder than a fight");
}

/// Before an enemy strikes it is heard from its side over the music, which steps back for it, from as far as it can reach the hero.
#[test]
fn an_enemy_that_gets_ready_is_heard_over_the_music_from_its_side() {
    for mood in ["fight", "boss"] {
        let fight = Moment {
            mood: Some(mood),
            is_watched: true,
            ..STILL
        };
        let mut stage = Stage::new(library());
        stage.listen(4.0, &fight);
        let music = both(&stage.listen(6.0, &fight));
        // The lords have music of their own. Whom they call for help has to be heard over it as well.
        for kind in voiced().filter(|kind| !kind.is_boss() || mood == "boss") {
            let name = format!("{}-voce", kind.key());
            // On the right, a little behind the camera: nobody sees it there.
            let place = Vec3::new(12.0, 0.0, 4.0);
            stage.sound(&name, place);
            let sides = stage.listen(0.5, &fight);
            let more = both(&sides).loud - music.loud;
            assert!(more > 5.0, "{name} is only {more:.1} dB louder than the music");
            let [left, right] = sides.map(|side| Heard::new(&[&side], RATE as f32).loud);
            assert!(
                right > left + 3.0,
                "{name} comes from everywhere: {left:.1} and {right:.1} dB"
            );
            stage.listen(2.0, &fight);
        }
    }
}

/// How loud the music is that this moment makes, without anybody else.
#[test]
fn the_music_steps_back_while_somebody_speaks_near_the_hero() {
    let mut library = library();
    // Only the music is heard, and the voice so softly that it does not count.
    library.forest.beds.clear();
    library.forest.calls.clear();
    library.mix.effects = -50.0;
    let hush = library.mix.hush;
    assert!((-8.0..=-5.0).contains(&hush.by), "about 6 dB, not {}", hush.by);
    let mut played = Vec::new();
    let far = hush.within + 10.0;
    for (far, is_told) in [(None, false), (Some(12.0), false), (Some(far), false), (None, true)] {
        let mut stage = Stage::new(library.clone());
        let moment = Moment {
            mood: Some("fight"),
            ..STILL
        };
        stage.listen(4.0, &moment);
        if let Some(far) = far {
            stage.sound("troll_di_fango-voce", Vec3::X * far);
        }
        let during = stage.listen(0.6, &Moment { is_told, ..moment });
        stage.listen(2.0, &moment);
        played.push([whole(&during), whole(&stage.listen(2.0, &moment))]);
    }
    let less = |index: usize, time: usize| played[index][time] - played[0][time];
    assert!((-7.5..-4.0).contains(&less(1, 0)), "{:.1} dB", less(1, 0));
    assert!(less(1, 1).abs() < 0.5, "it comes back: {:.1} dB", less(1, 1));
    assert!(less(2, 0).abs() < 0.5, "far away nobody cares: {:.1} dB", less(2, 0));
    assert!((-7.5..-4.0).contains(&less(3, 0)), "the story: {:.1} dB", less(3, 0));
}

/// A2: no words, only a breath of a voice, and never the same one on two pages.
#[test]
fn everybody_murmurs_in_three_ways_for_half_a_second_to_almost_a_whole_one() {
    let library = library();
    for name in murmurs() {
        let recipe = &library.sounds.get(&name).unwrap_or_else(|| panic!("{name} is missing"));
        assert!(recipe.takes >= 3, "{name} is always the same");
        for take in 0..recipe.takes {
            let seconds = recipe.make(&name, take, library.seed).seconds();
            assert!((0.5..=0.9).contains(&seconds), "{name} lasts {seconds:.2} s");
        }
    }
}

/// A2: the hero stands two metres from whoever talks to him, and the camera so near that everything has its full loudness. What the village
/// lets hear at its loudest is compared with the softest murmur.
#[test]
fn a_murmur_is_heard_over_music_and_forest_and_nothing_clips() {
    let library = library();
    let home = |name: &str| (name == "luogo-villaggio").then_some((Vec3::ZERO, 20.0));
    let talk = Moment {
        mood: Some("roam"),
        is_talking: true,
        home: &home,
        ..STILL
    };
    let mut stage = Stage::new(library.clone());
    stage.listen(4.0, &talk);
    let around = both(&stage.listen(30.0, &talk)).loud;
    let place = Vec3::NEG_Z * 2.0;
    let mut soft = Vec::new();
    for name in murmurs() {
        let more = takes(&library, &name)
            .iter()
            .map(|take| take.loud - around)
            .fold(f32::MAX, f32::min);
        if more < 5.0 {
            soft.push(format!("{name}: {more:.1} dB"));
        }
        stage.sound(&name, place);
        let peak = highest(&stage.listen(1.0, &talk));
        assert!(peak < 0.55, "the mixer presses {name} together: {peak:.2}");
    }
    assert!(soft.is_empty(), "too soft over {around:.1} dB: {}", soft.join(", "));
    // The worst that can happen: a quest ends, a level comes with it, the bell rings, and everybody has something to say.
    let all = murmurs().chain(NEWS.map(String::from));
    all.chain(["LevelUp".into()]).for_each(|name| stage.sound(&name, place));
    let peak = highest(&stage.listen(3.0, &talk));
    assert!(peak < 1.0, "it clips: {peak:.2}");
}

fn highest(sides: &[Vec<f32>; 2]) -> f32 {
    sides.iter().flatten().fold(0.0, |peak, value| peak.max(value.abs()))
}

/// A minute of the forest does not come round again: the beds are compared with themselves some time later.
#[test]
fn no_bed_comes_round_again() {
    let mut library = library();
    library.forest.calls.clear();
    // One after the other alone, without gusts, because those are a slow wave of their own.
    let beds = std::mem::take(&mut library.forest.beds);
    let rushes = std::mem::take(&mut library.forest.rush);
    let mut alone = Vec::new();
    for mut bed in beds {
        bed.sway = 0.0;
        bed.home = None;
        bed.above = None;
        let mut one = library.clone();
        one.forest.beds = vec![bed.clone()];
        alone.push((bed.sound, one));
    }
    for rush in rushes {
        let mut one = library.clone();
        one.forest.rush = vec![rush.clone()];
        alone.push((rush.sound, one));
    }
    // Only somebody who flies hears the air.
    let moment = Moment { speed: 14.0, ..STILL };
    for (name, one) in alone {
        let longest = one.sounds[&name].repeats;
        let mut stage = Stage::new(one);
        stage.listen(6.0, &moment);
        let [left, _] = stage.listen(24.0, &moment);
        // Loudness of short pieces is what one recognises: its likeness with itself after one round of the wave, and near it.
        let pieces: Vec<f32> = left
            .chunks(RATE as usize / 100)
            .map(|piece| piece.iter().map(|x| x * x).sum::<f32>().sqrt())
            .collect();
        let mean = pieces.iter().sum::<f32>() / pieces.len() as f32;
        assert!(mean > 1e-4, "{name} is silent: {mean}");
        let alike = |shift: usize| {
            let pairs = pieces.iter().zip(&pieces[shift..]);
            let (mut both, mut own) = (0.0, 0.0);
            for (a, b) in pairs {
                both += (a - mean) * (b - mean);
                own += 0.5 * ((a - mean) * (a - mean) + (b - mean) * (b - mean));
            }
            both / own
        };
        let round = (longest * 100.0) as usize;
        let most = (round * 9 / 10..round * 11 / 10).map(alike).fold(0.0, f32::max);
        assert!(
            most < 0.5,
            "{name} comes round again after about {longest} s: {most:.2}"
        );
    }
}
