//! The desktop program: our own mixer runs on the sound thread, as one endless sound of the engine. Without a sound device nobody asks
//! for samples, the clock stands still, and the game plays on in silence.

use std::sync::atomic::{AtomicU64, Ordering};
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

enum Order {
    Keep(Arc<Wave>),
    Start(Start),
    Steer(usize, Heard),
    Stop(usize, f32),
    Volume(f32),
}

pub struct Speaker {
    orders: Sender<Order>,
    /// Seconds that the mixer has made, as the bits of a number, and when that changed last.
    clock: Arc<AtomicU64>,
    last: (u64, Instant),
}

impl Speaker {
    /// `None` if this app has no sound at all, as in tests and on `ts_contracts::Stage`.
    pub fn new(app: &mut App, mix: &Mix) -> Option<Self> {
        if !app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            return None;
        }
        let (speaker, stream) = Self::open(mix);
        app.add_audio_source::<Endless>();
        let world = app.world_mut();
        let endless = world
            .resource_mut::<Assets<Endless>>()
            .add(Endless(Mutex::new(Some(stream))));
        world.spawn((Name::new("sound"), AudioPlayer(endless)));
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
            last: (0, Instant::now()),
        };
        (speaker, stream)
    }

    pub fn keep(&mut self, wave: Wave) {
        self.send(Order::Keep(Arc::new(wave)));
    }

    /// Seconds on the clock of the output, or `None` while nothing can be heard.
    pub fn now(&mut self) -> Option<f64> {
        let now = self.clock.load(Ordering::Relaxed);
        if now != self.last.0 {
            self.last = (now, Instant::now());
        }
        let is_running = now > 0 && self.last.1.elapsed() < PATIENCE;
        is_running.then(|| f64::from_bits(now))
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

/// The engine asks it once for its stream.
#[derive(Asset, TypePath)]
struct Endless(Mutex<Option<Stream>>);

impl Decodable for Endless {
    type Decoder = Player;

    fn decoder(&self) -> Player {
        Player(self.0.lock().unwrap_or_else(PoisonError::into_inner).take())
    }
}

/// Ends at once if somebody else plays the stream already.
struct Player(Option<Stream>);

impl Iterator for Player {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.0.as_mut().map(Stream::sample)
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
