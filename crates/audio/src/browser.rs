//! The browser: Web Audio mixes on a thread of its own, so a slow frame of the game cannot be heard. The engine's own sound output would
//! mix on the only thread that the game has, in pieces of 46 ms, and would stutter whenever a frame takes longer.
//!
//! ```text
//! wave ─ filter ┬ loudness ─ side ┬ master ─ limiter ─ volume ─ the player
//!               └ echo ─ forest ──┘
//! ```
//!
//! Browsers start sound only while they handle a key or a click, so every one of them wakes the output if it sleeps: at the first key
//! press, and again if Safari has interrupted it. While the page is hidden, everything stands still.

use std::rc::Rc;

use bevy::prelude::*;
use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AddEventListenerOptions, AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, AudioNode,
    AudioParam, AudioScheduledSourceNode, BiquadFilterNode, GainNode, StereoPannerNode,
};

use crate::director::Output;
use crate::library::Wave;
use crate::reverb::Reverb;
use crate::synth::decibel;
use crate::voices::{Heard, Mix, Start};

/// Seconds in which loudness and side follow, and in which a voice fades that has to give way to another one at once.
const EASE: f64 = 0.012;
const GIVE_WAY: f64 = 0.02;
/// Seconds in which a loop comes up.
const COME_UP: f64 = 0.3;
/// Seconds between two looks at a value that the browser does not follow for every single sample.
const LOOK: f64 = 0.003;
/// The limiter makes everything louder by this many decibels, as the standard demands. The master takes them back.
const LIMITER_GAIN: f32 = 2.6;

pub struct Speaker {
    context: AudioContext,
    volume: GainNode,
    slots: Vec<Slot>,
    /// In the order in which they were made. A gap is a wave that this browser did not take.
    waves: Vec<Option<AudioBuffer>>,
}

struct Slot {
    /// Where a wave goes in. The nodes behind it are kept as well, or the browser may throw them away.
    clear: BiquadFilterNode,
    _behind: (GainNode, StereoPannerNode, GainNode),
    /// Loudness, side, end of the high tones and loudness in the echo, as in [`Heard`], and what they were told last.
    params: [AudioParam; 4],
    heard: Heard,
    /// The wave of the last voice. It stays here while it fades, or it would come up again with the next voice.
    source: Option<AudioBufferSourceNode>,
    begins: f64,
    ends: f64,
    is_leaving: bool,
}

impl Speaker {
    /// `None` if this browser has no sound. Then the game plays on in silence.
    pub fn new(_app: &mut App, mix: &Mix) -> Option<Self> {
        Self::open(mix).inspect_err(|error| warn!("no sound: {error:?}")).ok()
    }

    fn open(mix: &Mix) -> Result<Self, JsValue> {
        let context = AudioContext::new()?;
        let volume = context.create_gain()?;
        volume.gain().set_value(0.0);
        volume.connect_with_audio_node(&context.destination())?;
        let limiter = context.create_dynamics_compressor()?;
        limiter.threshold().set_value(-10.0);
        limiter.knee().set_value(10.0);
        limiter.ratio().set_value(8.0);
        limiter.attack().set_value(0.002);
        limiter.release().set_value(0.18);
        limiter.connect_with_audio_node(&volume)?;
        let master = context.create_gain()?;
        master.gain().set_value(decibel(mix.master - LIMITER_GAIN));
        master.connect_with_audio_node(&limiter)?;
        let forest = echo(&context, mix)?;
        forest.connect_with_audio_node(&master)?;
        let slots = (0..mix.voices).map(|_| Slot::new(&context, &master, &forest));
        let slots = slots.collect::<Result<_, JsValue>>()?;
        wake_by_itself(&context)?;
        Ok(Self {
            context,
            volume,
            slots,
            waves: Vec::new(),
        })
    }

    pub fn keep(&mut self, wave: Wave) {
        // The browser keeps a copy of its own, in which it can play every rate.
        let kept = self
            .context
            .create_buffer(1, wave.samples.len().max(1) as u32, wave.rate as f32)
            .and_then(|buffer| buffer.copy_to_channel(&wave.samples, 0).map(|()| buffer));
        let kept = kept.inspect_err(|error| warn!("a wave is lost: {error:?}"));
        self.waves.push(kept.ok());
    }

    /// Seconds on the clock of the output, or `None` while nothing can be heard.
    pub fn now(&mut self) -> Option<f64> {
        (self.context.state() == AudioContextState::Running).then(|| self.context.current_time())
    }

    /// From 0 to 1, as the ear judges it.
    pub fn volume(&mut self, volume: f32) {
        let now = self.context.current_time();
        ease(&self.volume.gain(), volume * volume, now, EASE);
    }

    fn begin(&mut self, start: &Start) -> Result<(), JsValue> {
        let now = self.context.current_time();
        let mut at = start.at.max(now);
        let (Some(slot), Some(Some(wave))) = (self.slots.get_mut(start.slot), self.waves.get(start.wave)) else {
            return Ok(());
        };
        if let Some(old) = slot.source.take()
            && slot.ends > now
        {
            at = at.max(now + GIVE_WAY);
            // The filter still holds its last samples, and they must not meet the loudness of the new one.
            slot.fade(&old, now, at - LOOK - now);
        }
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(wave));
        source.playback_rate().set_value(start.speed);
        source.set_loop(start.is_loop);
        source.connect_with_audio_node(&slot.clear)?;
        source.start_with_when_and_grain_offset(at, f64::from(start.offset))?;
        slot.source = Some(source);
        slot.is_leaving = false;
        slot.begins = at;
        slot.ends = if start.is_loop {
            f64::INFINITY
        } else {
            at + wave.duration() / f64::from(start.speed)
        };
        if start.is_loop {
            // Wind that begins at once would be a blow.
            slot.put(
                &Heard {
                    gain: 0.0,
                    echo: 0.0,
                    ..start.heard
                },
                at,
            );
            slot.steer(&start.heard, at, COME_UP);
        } else {
            slot.put(&start.heard, at);
        }
        Ok(())
    }
}

impl Output for Speaker {
    fn start(&mut self, start: Start) {
        if let Err(error) = self.begin(&start) {
            debug!("a sound is lost: {error:?}");
        }
    }

    fn steer(&mut self, slot: usize, heard: &Heard) {
        let now = self.context.current_time();
        let Some(slot) = self.slots.get_mut(slot) else { return };
        if slot.source.is_none() || slot.is_leaving {
            return;
        }
        if slot.begins > now {
            slot.put(heard, slot.begins);
        } else {
            slot.steer(heard, now, EASE);
        }
    }

    fn stop(&mut self, slot: usize, seconds: f32) {
        let now = self.context.current_time();
        if let Some(slot) = self.slots.get_mut(slot)
            && let Some(source) = &slot.source
            && slot.ends > now
        {
            // One that has not begun never does. Until then the voice before it goes on fading in the same slot.
            let seconds = if slot.begins > now {
                slot.begins - now
            } else {
                f64::from(seconds)
            };
            slot.fade(source, now, seconds);
            slot.ends = slot.ends.min(now + seconds);
            slot.is_leaving = true;
        }
    }
}

impl Slot {
    fn new(context: &AudioContext, master: &AudioNode, forest: &AudioNode) -> Result<Self, JsValue> {
        let clear = context.create_biquad_filter()?;
        let (gain, side, echo) = (
            context.create_gain()?,
            context.create_stereo_panner()?,
            context.create_gain()?,
        );
        // It is a low-pass filter by itself. This is its sharpness without a bump, in decibels.
        clear.q().set_value(-3.0);
        gain.gain().set_value(0.0);
        echo.gain().set_value(0.0);
        // Otherwise a browser calculates them anew for every single sample. Those that do not know this do it anyway.
        for slow in [clear.frequency(), side.pan()] {
            let _ = Reflect::set(&slow, &"automationRate".into(), &"k-rate".into());
        }
        clear.connect_with_audio_node(&gain)?;
        gain.connect_with_audio_node(&side)?;
        side.connect_with_audio_node(master)?;
        clear.connect_with_audio_node(&echo)?;
        echo.connect_with_audio_node(forest)?;
        Ok(Self {
            params: [gain.gain(), side.pan(), clear.frequency(), echo.gain()],
            clear,
            _behind: (gain, side, echo),
            heard: Heard::default(),
            source: None,
            begins: 0.0,
            ends: 0.0,
            is_leaving: false,
        })
    }

    /// Moves to where it is heard now. Only what makes a difference costs time in the browser.
    fn steer(&mut self, heard: &Heard, at: f64, seconds: f64) {
        let differs = heard.differs(&self.heard);
        for (index, (goal, now)) in values(heard).into_iter().zip(values_mut(&mut self.heard)).enumerate() {
            if differs[index] {
                ease(&self.params[index], goal, at, seconds);
                *now = goal;
            }
        }
    }

    /// Arrives like this from that moment on.
    fn put(&mut self, heard: &Heard, at: f64) {
        self.heard = *heard;
        // Side and filter have to be right when the browser looks at them for the first time.
        let early = (at - LOOK).max(0.0);
        for ((param, value), at) in self.params.iter().zip(values(heard)).zip([at, early, early, at]) {
            let _ = param.cancel_scheduled_values(at);
            let _ = param.set_value_at_time(value, at);
        }
    }

    /// Also for a voice that fades already: the last word counts.
    fn fade(&self, source: &AudioBufferSourceNode, now: f64, seconds: f64) {
        for param in [&self.params[0], &self.params[3]] {
            let _ = param.cancel_scheduled_values(now);
            ease(param, 0.0, now, seconds / 4.6);
        }
        let source: &AudioScheduledSourceNode = source;
        let _ = source.stop_with_when(now + seconds);
    }
}

fn values(heard: &Heard) -> [f32; 4] {
    [heard.gain, heard.pan, heard.clear, heard.echo]
}

fn values_mut(heard: &mut Heard) -> [&mut f32; 4] {
    [&mut heard.gain, &mut heard.pan, &mut heard.clear, &mut heard.echo]
}

/// Moves towards a value, most of the way within `seconds`.
fn ease(param: &AudioParam, value: f32, now: f64, seconds: f64) {
    let _ = param.set_target_at_time(value, now, seconds.max(0.001));
}

/// The echo of the forest. The browser repeats what a click leaves behind in our own.
fn echo(context: &AudioContext, mix: &Mix) -> Result<AudioNode, JsValue> {
    // `ConvolverNode` is not among the features of web-sys that the engine is built with.
    let create = Reflect::get(context, &"createConvolver".into())?.dyn_into::<Function>()?;
    let node = create.call0(context)?;
    let [mut left, mut right] = Reverb::recording(mix.echo_seconds, context.sample_rate());
    let level = decibel(mix.echo);
    left.iter_mut().chain(&mut right).for_each(|value| *value *= level);
    let buffer = context.create_buffer(2, left.len() as u32, context.sample_rate())?;
    buffer.copy_to_channel(&left, 0)?;
    buffer.copy_to_channel(&right, 1)?;
    Reflect::set(&node, &"normalize".into(), &false.into())?;
    Reflect::set(&node, &"buffer".into(), &buffer)?;
    node.dyn_into()
}

/// Lets every key and every click wake the output, and the page put it to sleep while it is hidden. The listeners stay until the page
/// closes.
fn wake_by_itself(context: &AudioContext) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    // A browser may refuse, and the next key asks again. Nobody else has to hear about it.
    let ignore = Rc::new(Closure::<dyn FnMut(JsValue)>::new(|_| ()));
    let quietly = move |promise: Result<Promise, JsValue>| {
        let _ = promise.map(|promise| promise.catch(&ignore));
    };

    let wake = {
        let (context, document, quietly) = (context.clone(), document.clone(), quietly.clone());
        move || {
            if !document.hidden() && context.state() != AudioContextState::Running {
                quietly(context.resume());
            }
        }
    };
    let options = AddEventListenerOptions::new();
    options.set_capture(true);
    options.set_passive(true);
    let listener = Closure::<dyn FnMut()>::new(wake.clone()).into_js_value();
    for gesture in ["keydown", "pointerdown", "pointerup", "touchend", "click"] {
        window.add_event_listener_with_callback_and_add_event_listener_options(
            gesture,
            listener.unchecked_ref(),
            &options,
        )?;
    }

    let context = context.clone();
    let page = document.clone();
    let sleep = Closure::<dyn FnMut()>::new(move || {
        if page.hidden() {
            quietly(context.suspend());
        } else if context.current_time() > 0.0 {
            // It has been allowed to run before.
            wake();
        }
    });
    document.add_event_listener_with_callback("visibilitychange", sleep.into_js_value().unchecked_ref())
}
