//! The desktop program and the app: our own mixer runs on the sound thread, as one endless sound of the engine. Without a sound device nobody
//! asks for samples, the clock stands still, and the game plays on in silence.
//!
//! The engine opens the device once, at the start. But a device goes away: somebody puts headphones on or takes them off, or the system starts its
//! sound again, and Android cuts the stream then. So the mixer is only lent, and as soon as nobody asks for samples any more, the game opens the
//! device that the system offers now ([`Device`]) and goes on where the sound has stopped.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::platform::time::Instant;
use bevy::prelude::*;

use crate::director::Output;
use crate::library::Wave;
use crate::mixer::{CHUNK, Mixer, RATE};
use crate::voices::{Heard, Mix, Start};

/// A device that has asked for nothing for so long is gone.
const PATIENCE: Duration = Duration::from_millis(700);
/// After so long the game looks for another one. As long as none answers it waits twice as long each time, up to the second value.
const SEARCH: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(60)];

enum Order {
    Keep(Arc<Wave>),
    Start(Start),
    Steer(usize, Heard),
    Stop(usize, f32),
    Volume(f32),
}

pub struct Speaker {
    orders: Sender<Order>,
    /// Seconds that the mixer has made, as the bits of a number, and when that changed last. That counts from the first look: a slow phone has
    /// much to do between the start of the program and its first picture.
    clock: Arc<AtomicU64>,
    last: (u64, Option<Instant>),
    /// Nothing in a test that listens.
    device: Option<Device>,
}

/// Lends the mixer to the engine of the game first, and to a small app that has nothing but the sound of the engine if that falls silent.
///
/// The main thread opens every device, and that has to stay so. On Windows the library for sound (cpal 0.17) keeps one connection to the system
/// for the whole program, which belongs to the thread that opened the first device and is gone with it. After that every other thread crashes
/// that looks for a device (issue 1302 of RustAudio/cpal). An `App` cannot go to another thread, and so this cannot either.
struct Device {
    loan: Endless,
    spare: Option<App>,
    wait: Duration,
    /// The app is out of sight, and silent on purpose.
    is_resting: bool,
}

impl Device {
    fn new(stream: Stream) -> Self {
        Self {
            loan: Endless {
                stream: Arc::new(Mutex::new(stream)),
                turns: Arc::default(),
                turn: 0,
            },
            spare: None,
            wait: SEARCH[0],
            is_resting: false,
        }
    }

    /// Whoever has played until now stops by himself, if he still can.
    fn open_another(&mut self) {
        // After a rest it is sought at once, but then it gets the time to begin as well.
        self.wait = (2 * self.wait).clamp(SEARCH[0], SEARCH[1]);
        // Some systems have only one.
        self.spare = None;
        self.loan.turn = self.loan.turns.fetch_add(1, Ordering::Relaxed) + 1;
        let mut app = App::new();
        app.add_plugins((AssetPlugin::default(), bevy::audio::AudioPlugin::default()));
        play(&mut app, self.loan.clone());
        app.finish();
        app.cleanup();
        // This frame starts the sound, and it needs no other one.
        app.update();
        self.spare = Some(app);
    }
}

fn play(app: &mut App, endless: Endless) {
    app.add_audio_source::<Endless>();
    let world = app.world_mut();
    let endless = world.resource_mut::<Assets<Endless>>().add(endless);
    world.spawn((Name::new("sound"), AudioPlayer(endless)));
}

impl Speaker {
    /// `None` if this app has no sound at all, as in tests and on `ts_contracts::Stage`.
    pub fn new(app: &mut App, mix: &Mix) -> Option<Self> {
        if !app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            return None;
        }
        let (mut speaker, stream) = Self::open(mix);
        let device = Device::new(stream);
        play(app, device.loan.clone());
        speaker.device = Some(device);
        Some(speaker)
    }

    /// Both ends: the one that takes the orders of the game, and the one at which the device asks for samples, or a test that listens.
    pub fn open(mix: &Mix) -> (Self, Stream) {
        let (orders, inbox) = channel();
        let clock = Arc::<AtomicU64>::default();
        let stream = Stream {
            mixer: Mixer::new(mix),
            inbox,
            clock: clock.clone(),
            chunk: [[0.0; 2]; CHUNK],
            at: 2 * CHUNK,
        };
        let speaker = Self {
            orders,
            clock,
            last: (0, None),
            device: None,
        };
        (speaker, stream)
    }

    pub fn keep(&mut self, wave: Wave) {
        self.send(Order::Keep(Arc::new(wave)));
    }

    /// Seconds on the clock of the output, or `None` while nothing can be heard.
    pub fn now(&mut self) -> Option<f64> {
        let now = self.clock.load(Ordering::Relaxed);
        let has_moved = now != self.last.0;
        if has_moved {
            self.last = (now, None);
        }
        let silence = self.last.1.get_or_insert_with(Instant::now).elapsed();
        if let Some(device) = &mut self.device {
            if has_moved {
                device.wait = SEARCH[0];
            } else if silence > device.wait && !device.is_resting {
                device.open_another();
                self.last.1 = None;
                return None;
            }
        }
        (now > 0 && silence < PATIENCE).then(|| f64::from_bits(now))
    }

    /// While the app is out of sight nobody looks for another device, and one that the game has opened by itself sleeps as well.
    pub fn rest(&mut self, is_resting: bool) {
        let Some(device) = &mut self.device else { return };
        if std::mem::replace(&mut device.is_resting, is_resting) == is_resting {
            return;
        }
        self.last.1 = None;
        if is_resting && device.spare.take().is_some() {
            // It opens again as soon as the player goes on.
            device.wait = Duration::ZERO;
        }
    }

    /// From 0 to 1.
    pub fn volume(&mut self, volume: f32) {
        self.send(Order::Volume(volume));
    }

    fn send(&self, order: Order) {
        // Nobody listens any more only when the program ends.
        let _ = self.orders.send(order);
    }
}

impl Output for Speaker {
    fn start(&mut self, start: Start) {
        self.send(Order::Start(start));
    }

    fn steer(&mut self, slot: usize, heard: &Heard) {
        self.send(Order::Steer(slot, *heard));
    }

    fn stop(&mut self, slot: usize, seconds: f32) {
        self.send(Order::Stop(slot, seconds));
    }
}

/// The mixer on loan. It belongs to whoever has the last turn.
#[derive(Asset, TypePath, Clone)]
struct Endless {
    stream: Arc<Mutex<Stream>>,
    turns: Arc<AtomicU32>,
    turn: u32,
}

impl Decodable for Endless {
    type Decoder = Player;

    fn decoder(&self) -> Player {
        Player {
            loan: self.clone(),
            chunk: [[0.0; 2]; CHUNK],
            at: 2 * CHUNK,
        }
    }
}

/// Ends as soon as somebody else has his turn.
struct Player {
    loan: Endless,
    chunk: [[f32; 2]; CHUNK],
    at: usize,
}

impl Iterator for Player {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at == 2 * CHUNK {
            if self.loan.turns.load(Ordering::Relaxed) != self.loan.turn {
                return None;
            }
            let mut stream = self.loan.stream.lock().unwrap_or_else(PoisonError::into_inner);
            self.chunk
                .iter_mut()
                .flatten()
                .for_each(|value| *value = stream.sample());
            self.at = 0;
        }
        let value = self.chunk[self.at / 2][self.at % 2];
        self.at += 1;
        Some(value)
    }
}

impl Source for Player {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        const TWO: ChannelCount = ChannelCount::new(2).expect("two is not zero");
        TWO
    }

    fn sample_rate(&self) -> SampleRate {
        const SAMPLES: SampleRate = SampleRate::new(RATE).expect("the rate is not zero");
        SAMPLES
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub struct Stream {
    mixer: Mixer,
    inbox: Receiver<Order>,
    clock: Arc<AtomicU64>,
    chunk: [[f32; 2]; CHUNK],
    at: usize,
}

impl Stream {
    /// The next one: left, right, left ...
    pub fn sample(&mut self) -> f32 {
        if self.at == 2 * CHUNK {
            self.at = 0;
            while let Ok(order) = self.inbox.try_recv() {
                match order {
                    Order::Keep(wave) => self.mixer.keep(wave),
                    Order::Start(start) => self.mixer.start(start),
                    Order::Steer(slot, heard) => self.mixer.steer(slot, &heard),
                    Order::Stop(slot, seconds) => self.mixer.stop(slot, seconds),
                    Order::Volume(volume) => self.mixer.volume(volume),
                }
            }
            self.mixer.fill(&mut self.chunk);
            self.clock.store(self.mixer.now().to_bits(), Ordering::Relaxed);
        }
        let value = self.chunk[self.at / 2][self.at % 2];
        self.at += 1;
        value
    }
}

/// Runs a test that opens a real device. All of them share one thread that lives until the end, like the main thread of the game ([`Device`]).
#[cfg(test)]
pub fn on_the_thread_for_devices(test: fn()) {
    use std::sync::LazyLock;
    use std::thread;

    type Answer = Sender<thread::Result<()>>;
    static TESTS: LazyLock<Sender<(fn(), Answer)>> = LazyLock::new(|| {
        let (tests, inbox) = channel::<(fn(), Answer)>();
        thread::spawn(move || {
            for (test, answer) in inbox {
                // Whoever has asked is waiting for it.
                let _ = answer.send(std::panic::catch_unwind(test));
            }
        });
        tests
    });
    let (answer, result) = channel();
    TESTS.send((test, answer)).expect("the thread lives until the end");
    if let Err(fault) = result.recv().expect("every test gets its answer") {
        std::panic::resume_unwind(fault);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    /// Headphones come and go: the next device goes on where the last one has stopped, and the last one is silent even if it wakes up again.
    #[test]
    fn only_the_last_device_plays_and_it_goes_on_with_the_same_sound() {
        let library = Library::read().expect("the sounds are in the program");
        let (mut speaker, stream) = Speaker::open(&library.mix);
        let mut loan = Device::new(stream).loan;
        let mut first = loan.decoder();
        assert_eq!(first.by_ref().take(20 * CHUNK).count(), 20 * CHUNK);
        let before = speaker.now().expect("it plays");
        loan.turn = loan.turns.fetch_add(1, Ordering::Relaxed) + 1;
        let mut second = loan.decoder();
        assert_eq!(first.next(), None);
        assert_eq!(second.by_ref().take(20 * CHUNK).count(), 20 * CHUNK);
        let played = speaker.now().expect("it plays") - before;
        let expected = 10.0 * CHUNK as f64 / f64::from(RATE);
        assert!((played - expected).abs() < 1e-6, "{played} s instead of {expected} s");
    }

    #[test]
    fn a_resting_speaker_and_one_in_a_test_look_for_no_device() {
        let library = Library::read().expect("the sounds are in the program");
        let (mut speaker, stream) = Speaker::open(&library.mix);
        let long_ago = Instant::now() - 2 * SEARCH[1];
        speaker.last.1 = Some(long_ago);
        assert_eq!(speaker.now(), None);
        speaker.device = Some(Device::new(stream));
        speaker.rest(true);
        speaker.last.1 = Some(long_ago);
        assert_eq!(speaker.now(), None);
        assert!(speaker.device.is_some_and(|device| device.spare.is_none()));
    }

    /// Headphones were put on, then the phone went into a pocket. Whoever goes on gets one device, and that needs a moment until it asks for its
    /// first samples (2048 at once, 43 ms). It must not be closed for the next one in the picture after.
    #[test]
    fn whoever_comes_back_with_other_headphones_opens_one_device_and_waits_for_it() {
        on_the_thread_for_devices(|| {
            let library = Library::read().expect("the sounds are in the program");
            let (mut speaker, stream) = Speaker::open(&library.mix);
            let mut device = Device::new(stream);
            device.spare = Some(App::new());
            let turns = device.loan.turns.clone();
            speaker.device = Some(device);
            speaker.rest(true);
            speaker.rest(false);
            for _ in 0..5 {
                speaker.now();
            }
            assert_eq!(turns.load(Ordering::Relaxed), 1, "devices opened in five pictures");
        });
    }
}
