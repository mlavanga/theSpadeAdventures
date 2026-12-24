//! Source for the browser: own listeners on the page.
//!
//! The canvas needs `Window::prevent_default_event_handling = false`. Otherwise the engine blocks every shortcut of the
//! browser, F5 and Ctrl+R included; here only the keys of the game are blocked. The engine still sees all events, so its
//! own interface keeps working. Only while a key is chosen it hears of none ([`super::sorter`]).

use std::cell::{Cell, RefCell};

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use ts_contracts::KeyHeard;
use ts_core::Control;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AddEventListenerOptions, Document, Element, Event, EventTarget, HtmlElement, KeyboardEvent, PointerEvent,
    WheelEvent,
};

use super::keys::{self, ESC, Keys};
use super::mapper::Mapper;
use super::raw::{PointerButton, RawEvent, RawInput, Touch};
use super::sorter::{Owner, Sorter, Stroke};
use super::wheel::WheelUnit;

/// In full screen Escape belongs to the browser and ends it. Some browsers report the key as well: within this many
/// milliseconds it must not close the pause menu that the end of full screen has just opened.
const ESCAPE_ENDS_FULLSCREEN: f64 = 500.0;

/// Covers a page that is held upright, as `web/index.html` decides.
const UPRIGHT: &str = "#upright";

// What `web_sys` offers only with features that would compile the engine again, or only in whole pixels, which are coarse for a finger.
#[wasm_bindgen]
extern "C" {
    type MediaQuery;
    #[wasm_bindgen(js_name = matchMedia)]
    fn match_media(query: &str) -> MediaQuery;
    #[wasm_bindgen(method, getter)]
    fn matches(this: &MediaQuery) -> bool;

    type Place;
    #[wasm_bindgen(method, getter, js_name = clientX)]
    fn x(this: &Place) -> f64;
    #[wasm_bindgen(method, getter, js_name = clientY)]
    fn y(this: &Place) -> f64;

    type FingerEvent;
    #[wasm_bindgen(method, getter)]
    fn touches(this: &FingerEvent) -> FingerList;
    type FingerList;
    #[wasm_bindgen(method, getter)]
    fn length(this: &FingerList) -> u32;
}

thread_local! {
    /// What happened since the last frame. A hidden page gets no frames, so events wait here until it is visible again.
    static EVENTS: RefCell<Vec<RawEvent>> = const { RefCell::new(Vec::new()) };
    /// Keys that the engine has not heard, because something else on the page had the focus
    static MISSED: RefCell<Vec<KeyCode>> = const { RefCell::new(Vec::new()) };
    /// Keys that were pressed for the page that asks for one
    static HEARD: RefCell<Vec<KeyHeard>> = const { RefCell::new(Vec::new()) };
    /// Who gets which key, for the time between two frames
    static SORTER: RefCell<Sorter> = RefCell::new(Sorter::default());
    static FULLSCREEN_LEFT_AT: Cell<f64> = const { Cell::new(f64::NEG_INFINITY) };
    /// The player ends full screen with the key of the game, which is no reason for a pause.
    static LEAVES_FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    /// The browser has counted the fingers on the screen, and there is none.
    static IS_UNTOUCHED: Cell<bool> = const { Cell::new(false) };
}

pub fn read(mut mapper: ResMut<Mapper>) {
    lift_all();
    EVENTS.with_borrow_mut(|events| events.drain(..).for_each(|event| mapper.handle(event)));
    HEARD.with_borrow_mut(|heard| heard.drain(..).for_each(|key| mapper.hear(key)));
}

/// From now on the keys mean this.
pub fn learn(keys: Keys) {
    SORTER.with_borrow_mut(|sorter| sorter.keys = keys);
}

/// Tells the engine, whose keys the menus read, what it has not heard.
pub fn tell_engine(mut messages: MessageWriter<KeyboardInput>, windows: Query<Entity, With<PrimaryWindow>>) {
    MISSED.with_borrow_mut(|missed| {
        let Ok(window) = windows.single() else { return };
        for key_code in missed.drain(..) {
            messages.write(KeyboardInput {
                key_code,
                logical_key: match key_code {
                    KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
                    KeyCode::Escape => Key::Escape,
                    KeyCode::Tab => Key::Tab,
                    KeyCode::Space => Key::Space,
                    KeyCode::ArrowUp => Key::ArrowUp,
                    KeyCode::ArrowDown => Key::ArrowDown,
                    KeyCode::ArrowLeft => Key::ArrowLeft,
                    KeyCode::ArrowRight => Key::ArrowRight,
                    _ => Key::Unidentified(NativeKey::Unidentified),
                },
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
        }
    });
}

/// Starts listening. Call it once: the listeners stay until the page closes.
pub fn listen(canvas: &str) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let canvas = document.query_selector(canvas)?.ok_or("no canvas")?;

    // Keys are heard on the window, so they arrive wherever the focus is on the page
    let (page, element) = (document.clone(), canvas.clone());
    on(&window, "keydown", move |event: KeyboardEvent| {
        let code = event.code();
        let is_repeated = event.repeat();
        let ended_fullscreen = code == ESC && event.time_stamp() - FULLSCREEN_LEFT_AT.get() < ESCAPE_ENDS_FULLSCREEN;
        let owner = SORTER.with_borrow_mut(|sorter| {
            if ended_fullscreen {
                sorter.silence(&code);
                return Owner::Nobody;
            }
            sorter.key_down(Stroke {
                code: &code,
                is_repeated,
                ctrl: event.ctrl_key(),
                meta: event.meta_key(),
            })
        });
        if owner.is_kept_from_browser() {
            event.prevent_default();
        }
        if owner.is_kept_from_engine() {
            event.stop_propagation();
        }
        match owner {
            Owner::Game(key) => {
                if !is_repeated && is_fullscreen_key(key) {
                    // Right here, because Safari allows it only while it handles the key
                    toggle_fullscreen(&page);
                }
                if !take_focus(&page, &element) {
                    MISSED.with_borrow_mut(|missed| missed.push(key));
                }
                let repeat = is_repeated;
                send(&event, RawInput::KeyDown { key, repeat });
            }
            Owner::Listener => {
                take_focus(&page, &element);
                HEARD.with_borrow_mut(|heard| heard.push(keys::heard(&code, &event.key())));
            }
            Owner::Browser | Owner::BrowserAlone | Owner::Nobody => {}
        }
    })?;
    on(&window, "keyup", |event: KeyboardEvent| {
        let code = event.code();
        if SORTER.with_borrow_mut(|sorter| sorter.key_up(&code)) {
            event.prevent_default();
        }
        if let Some(key) = keys::from_dom_code(&code) {
            send(&event, RawInput::KeyUp { key });
        } else if code.starts_with("Meta") {
            // On a Mac nobody reports the keys that go up while Cmd is down
            send(&event, RawInput::KeysLost);
        }
    })?;

    for (name, does) in [
        ("pointerdown", Touch::Down),
        ("pointermove", Touch::Moved),
        ("pointerup", Touch::Up),
        ("pointercancel", Touch::Lost),
    ] {
        let (page, element) = (document.clone(), canvas.clone());
        on(&canvas, name, move |event: PointerEvent| {
            match &*event.pointer_type() {
                // A pen plays like a finger. A trackpad is a mouse.
                "touch" | "pen" => finger(&page, &element, does, &event),
                _ if does == Touch::Lost => send(&event, RawInput::PointerLost),
                _ => pointer(&element, &event),
            }
        })?;
    }
    // Otherwise a long press selects something or opens a magnifier, and a swipe from the edge goes back to the page before. What the
    // finger does still arrives as a pointer.
    on(&canvas, "touchstart", |event: Event| event.prevent_default())?;
    for name in ["touchend", "touchcancel"] {
        on(&window, name, |event: Event| {
            IS_UNTOUCHED.set(event.unchecked_ref::<FingerEvent>().touches().length() == 0);
        })?;
    }
    // Whoever turns his phone upright sees nothing of the game any more, so it waits for him.
    let notice = document.query_selector(UPRIGHT)?;
    on(&window, "resize", move |event: Event| {
        if notice.as_ref().is_some_and(|notice| notice.client_width() > 0) {
            send(&event, RawInput::FocusLost);
        }
    })?;
    on(&window, "contextmenu", |event: Event| event.prevent_default())?;
    // On the whole page, because a wheel event that nobody stops does harm: a pinch enlarges the page. A swipe to the
    // side goes back to the previous page, unless the page also has the style `overscroll-behavior: none` on `html`
    on(&window, "wheel", |event: WheelEvent| {
        event.prevent_default();
        // The mode must be read before the delta, and before the engine reads the delta. Otherwise Firefox converts the
        // lines of a mouse wheel into pixels, and how many depends on the font
        let unit = match event.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => WheelUnit::Line,
            WheelEvent::DOM_DELTA_PAGE => WheelUnit::Page,
            _ => WheelUnit::Pixel,
        };
        let delta = event.delta_y() as f32;
        // Browsers report a pinch on a trackpad as a wheel with Ctrl
        let pinch = event.ctrl_key();
        send(&event, RawInput::Wheel { delta, unit, pinch });
    })?;
    // Safari on a Mac enlarges the page through events of its own, whose wheel events it does not send.
    for name in ["gesturestart", "gesturechange", "gestureend"] {
        on(&window, name, |event: Event| event.prevent_default())?;
    }

    on(&window, "blur", |event: Event| {
        // Not when the focus only moves from one element of the page to another
        if event.target() == event.current_target() {
            send(&event, RawInput::FocusLost);
        }
    })?;
    let page = document.clone();
    on(&document, "visibilitychange", move |event: Event| {
        if page.hidden() {
            send(&event, RawInput::FocusLost);
        }
    })?;
    // The only sign that the player left full screen: in Firefox the Escape key itself does not arrive
    let page = document.clone();
    on(&document, "fullscreenchange", move |event: Event| {
        if page.fullscreen_element().is_none() && !LEAVES_FULLSCREEN.take() {
            FULLSCREEN_LEFT_AT.set(event.time_stamp());
            send(&event, RawInput::FullscreenLeft);
            if SORTER.with_borrow(|sorter| sorter.keys.is_listening) {
                // The same Escape says that the player has changed his mind about the key.
                HEARD.with_borrow_mut(|heard| heard.push(keys::heard(ESC, "")));
            }
        }
    })
}

fn is_fullscreen_key(key: KeyCode) -> bool {
    SORTER.with_borrow(|sorter| sorter.keys.control_of(key) == Some(Control::Schermo))
}

/// Brings the focus back to the canvas, where the engine hears the keys. Says whether it was there.
fn take_focus(page: &Document, canvas: &Element) -> bool {
    let is_there = page.active_element().as_ref() == Some(canvas);
    if !is_there && let Some(canvas) = canvas.dyn_ref::<HtmlElement>() {
        let _ = canvas.focus();
    }
    is_there
}

/// A browser that forgets to say that a finger has lifted would leave the hero running for ever. So it is believed when it says that
/// there is none left. Some may do so before they report the last one: this waits for the next finger or the next frame.
fn lift_all() {
    if IS_UNTOUCHED.take() {
        let (at, input) = (0.0, RawInput::FingersLost);
        EVENTS.with_borrow_mut(|events| events.push(RawEvent { at, input }));
    }
}

fn finger(page: &Document, canvas: &Element, does: Touch, event: &PointerEvent) {
    match does {
        Touch::Down => {
            lift_all();
            take_focus(page, canvas);
            // Browsers do this by themselves, if not for every pen
            let _ = canvas.set_pointer_capture(event.pointer_id());
        }
        // A pen that only hovers
        Touch::Moved if event.buttons() == 0 && event.pointer_type() == "pen" => return,
        _ => {}
    }
    let place: &Place = event.unchecked_ref();
    let input = RawInput::Finger {
        id: event.pointer_id() as u64,
        does,
        position: Vec2::new(place.x() as f32, place.y() as f32),
    };
    send(event, input);
}

/// Presses, releases and movement of a mouse in one: while a button is down, the browser reports a change of another button as a
/// movement.
fn pointer(canvas: &Element, event: &PointerEvent) {
    // The canvas fills the page, so this is also the position on the canvas
    let position = Vec2::new(event.client_x() as f32, event.client_y() as f32);
    send(event, RawInput::PointerMoved { position });
    let (button, mask) = match event.button() {
        0 => (PointerButton::Primary, 1),
        2 => (PointerButton::Secondary, 2),
        _ => return,
    };
    if event.buttons() & mask == 0 {
        send(event, RawInput::PointerUp { button, position });
    } else {
        // Keeps a drag alive that leaves the canvas. It fails only for a pointer that is already gone.
        let _ = canvas.set_pointer_capture(event.pointer_id());
        let input = RawInput::PointerDown {
            button,
            position,
            alt: event.alt_key(),
            ctrl: event.ctrl_key(),
        };
        send(event, input);
    }
}

/// The page and not the canvas fills the screen, so that everything on the page stays visible.
fn toggle_fullscreen(document: &Document) {
    if document.fullscreen_element().is_some() {
        LEAVES_FULLSCREEN.set(true);
        document.exit_fullscreen();
    } else if let Some(page) = document.document_element() {
        // A browser that refuses says so in its console
        let _ = page.request_fullscreen();
    }
}

/// Whether the page runs on a Mac, where Ctrl turns a click into a right click.
pub fn is_mac() -> bool {
    let Some(navigator) = web_sys::window().map(|window| window.navigator()) else {
        return false;
    };
    let is_mac = |name: Result<String, JsValue>| name.is_ok_and(|name| name.contains("Mac"));
    is_mac(navigator.platform()) || is_mac(navigator.user_agent())
}

/// Whether the player will most likely play with his fingers. What he uses first settles it.
pub fn is_for_fingers() -> bool {
    match_media("(pointer: coarse)").matches()
}

/// Size of the area in which pointer positions are counted.
pub fn area() -> Option<Vec2> {
    let window = web_sys::window()?;
    let size = |value: Result<JsValue, JsValue>| Some(value.ok()?.as_f64()? as f32);
    Some(Vec2::new(size(window.inner_width())?, size(window.inner_height())?))
}

fn send(event: &Event, input: RawInput) {
    let at = event.time_stamp();
    EVENTS.with_borrow_mut(|events| events.push(RawEvent { at, input }));
}

/// Listens ahead of everybody else on the page, the engine included.
fn on<E: FromWasmAbi + 'static>(
    target: &EventTarget,
    name: &str,
    listener: impl FnMut(E) + 'static,
) -> Result<(), JsValue> {
    let options = AddEventListenerOptions::new();
    options.set_capture(true);
    // A passive listener could not keep the wheel from the browser
    options.set_passive(false);
    let listener = Closure::<dyn FnMut(E)>::new(listener).into_js_value();
    target.add_event_listener_with_callback_and_add_event_listener_options(name, listener.unchecked_ref(), &options)
}
