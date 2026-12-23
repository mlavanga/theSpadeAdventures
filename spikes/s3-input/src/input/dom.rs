//! Source for the browser: own listeners on the page.
//!
//! The canvas needs `Window::prevent_default_event_handling = false`. Otherwise the engine blocks every shortcut of the
//! browser, F5 and Ctrl+R included; here only the keys of the game are blocked. The engine still sees all events, so its
//! own interface keeps working.

use std::cell::RefCell;

use bevy::prelude::{Res, ResMut, Vec2};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AddEventListenerOptions, Element, Event, EventTarget, KeyboardEvent, PointerEvent, WheelEvent};

use super::{FrameInput, Mapper, PointerButton, RawEvent, RawInput, WheelUnit, keys};

thread_local! {
    /// What happened since the last frame. A hidden page gets no frames, so events wait here until it is visible again.
    static EVENTS: RefCell<Vec<RawEvent>> = const { RefCell::new(Vec::new()) };
}

pub fn read(mut mapper: ResMut<Mapper>) {
    EVENTS.with_borrow_mut(|events| events.drain(..).for_each(|event| mapper.handle(event)));
}

/// Starts listening. Call it once: the listeners stay until the page closes.
pub fn listen(canvas: &str) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let canvas = document.query_selector(canvas)?.ok_or("no canvas")?;

    // Keys are heard on the window, so they arrive wherever the focus is on the page
    on(&window, "keydown", |event: KeyboardEvent| {
        let taken = keys::taken_from_browser(&event.code(), event.ctrl_key(), event.meta_key());
        if let Some(key) = taken {
            event.prevent_default();
            let repeat = event.repeat();
            send(&event, RawInput::KeyDown { key, repeat });
        }
    })?;
    // Whatever modifiers are down by now: a release that gets lost leaves the key held
    on(&window, "keyup", |event: KeyboardEvent| {
        if let Some(key) = keys::from_dom_code(&event.code()) {
            event.prevent_default();
            send(&event, RawInput::KeyUp { key });
        }
    })?;

    for name in ["pointerdown", "pointermove", "pointerup"] {
        let element = canvas.clone();
        on(&canvas, name, move |event: PointerEvent| pointer(&element, &event))?;
    }
    on(&canvas, "pointercancel", |event: Event| {
        send(&event, RawInput::PointerLost)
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

    for (name, input) in [("blur", RawInput::FocusLost), ("focus", RawInput::FocusGained)] {
        on(&window, name, move |event: Event| {
            // Not when the focus only moves from one element of the page to another
            if event.target() == event.current_target() {
                send(&event, input);
            }
        })?;
    }
    let page = document.clone();
    on(&document, "visibilitychange", move |event: Event| {
        if page.hidden() {
            send(&event, RawInput::FocusLost);
        } else if page.has_focus().unwrap_or(false) {
            // Hidden and shown again without `blur` and `focus`
            send(&event, RawInput::FocusGained);
        }
    })?;
    // The only sign that the player left full screen: in Firefox the Escape key itself does not arrive
    let page = document.clone();
    on(&document, "fullscreenchange", move |event: Event| {
        let input = match page.fullscreen_element() {
            Some(_) => RawInput::FullscreenEntered,
            None => RawInput::FullscreenLeft,
        };
        send(&event, input);
    })?;

    // Opened in the background: no event will ever say that the focus is missing
    if !document.has_focus()? {
        push(super::now(), RawInput::FocusLost);
    }
    Ok(())
}

/// Presses, releases and movement in one: while a button is down, the browser reports a change of another button as a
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
        let alt = event.alt_key();
        send(event, RawInput::PointerDown { button, position, alt });
    }
}

/// Browsers allow this for a few seconds after a key press or a click, so it may wait for the frame. The page and not the
/// canvas fills the screen, so that everything on the page stays visible.
pub fn toggle_fullscreen(frame: Res<FrameInput>) {
    if !frame.toggle_fullscreen {
        return;
    }
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    } else if let Some(page) = document.document_element() {
        // A browser that refuses says so in its console
        let _ = page.request_fullscreen();
    }
}

fn send(event: &Event, input: RawInput) {
    push(event.time_stamp(), input);
}

fn push(at: f64, input: RawInput) {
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
