//! The browser: the server that delivered the page keeps everything (`bins/thespade-server`, plan 6.7).

use js_sys::{Object, Reflect};
use ts_save::{Document, Reading, Trouble, Written};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortSignal, EventTarget, Headers, RequestCache, RequestInit, Response};

use crate::desk::{Answer, Errand};
use crate::line::{Line, Reply};

/// A server that has not answered by then does not answer any more. The first questions wait longer, because the browser cannot listen while
/// the forest is built.
const WRITE_LIMIT_MS: u32 = 8000;
const READ_LIMIT_MS: u32 = 60_000;

#[derive(Clone)]
pub struct Carrier;

impl Carrier {
    pub fn carry(&self, errand: Errand, reply: Reply) {
        spawn_local(async move {
            let answer = ask(&errand).await;
            reply(answer.unwrap_or_else(|cause| Answer::Nothing(describe(&cause))));
        });
    }
}

async fn ask(errand: &Errand) -> Result<Answer, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let request = RequestInit::new();
    request.set_cache(RequestCache::NoStore);
    let (slot, limit) = match errand {
        Errand::Read(slot) => (slot, READ_LIMIT_MS),
        Errand::Write {
            slot,
            based_on,
            document,
        } => {
            let headers = Headers::new()?;
            headers.set("content-type", "application/json")?;
            if let Some(revision) = based_on {
                headers.set("if-match", &format!("\"{revision}\""))?;
            }
            request.set_method("PUT");
            request.set_headers(&headers);
            request.set_body(&JsValue::from_str(&document.to_text()));
            // It arrives even if the page is closed meanwhile. web-sys does not know this switch, nor does Firefox before version 133.
            Reflect::set(&request, &"keepalive".into(), &true.into())?;
            (slot, WRITE_LIMIT_MS)
        }
    };
    // Browsers before 2022 do not know it and wait as long as they like.
    if Reflect::has(&Reflect::get(&window, &"AbortSignal".into())?, &"timeout".into())? {
        request.set_signal(Some(&AbortSignal::timeout_with_u32(limit)));
    }
    // Relative to the page, wherever it lies.
    let address = format!("api/{}", slot.name());
    let response: Response = JsFuture::from(window.fetch_with_str_and_init(&address, &request))
        .await?
        .dyn_into()?;
    let revision = response.headers().get("etag")?;
    let revision = revision.and_then(|tag| tag.trim_start_matches("W/").trim_matches('"').parse().ok());
    let trouble = response.headers().get(Trouble::HEADER)?;
    let trouble = trouble.and_then(|word| Trouble::from_word(&word));
    let text = JsFuture::from(response.text()?).await?.as_string().unwrap_or_default();
    let status = response.status();
    let is_write = matches!(errand, Errand::Write { .. });
    match (is_write, status, revision) {
        (false, 200 | 204, Some(revision)) => Ok(Answer::Read(reading(&text, revision, trouble)?)),
        (true, 200, Some(revision)) => Ok(Answer::Written(Written::Stored { revision })),
        (true, 409, Some(revision)) => Ok(Answer::Written(Written::Stale(reading(&text, revision, trouble)?))),
        _ => Err(format!("the server says {status} {text}").into()),
    }
}

/// An empty answer stands for an empty slot.
fn reading(text: &str, revision: u64, trouble: Option<Trouble>) -> Result<Reading, JsValue> {
    let document = (!text.is_empty()).then(|| Document::from_text(text)).transpose();
    Ok(Reading {
        document: document.map_err(|damage| damage.to_string())?,
        revision,
        trouble,
    })
}

fn describe(cause: &JsValue) -> String {
    let error = || Some(cause.dyn_ref::<Object>()?.to_string().into());
    cause.as_string().or_else(error).unwrap_or_default()
}

/// A page that is hidden may never come back: the tab is closed, the lid is shut, the browser ends. Safari says that a page is closed only with
/// `pagehide`. And whoever comes back may have played on another device meanwhile.
pub fn listen(line: &Line) {
    let Some((window, document)) = web_sys::window().and_then(|window| Some((window.clone(), window.document()?)))
    else {
        return;
    };
    let (page, hidden, closed, chosen) = (document.clone(), line.clone(), line.clone(), line.clone());
    on(&document, "visibilitychange", move || {
        if page.hidden() {
            hidden.hurry();
        }
    });
    on(&window, "pagehide", move || closed.hurry());
    on(&window, "focus", move || chosen.look_again());
}

fn on(target: &EventTarget, name: &str, listener: impl FnMut() + 'static) {
    let listener = Closure::<dyn FnMut()>::new(listener).into_js_value();
    if let Err(cause) = target.add_event_listener_with_callback(name, listener.unchecked_ref()) {
        bevy::log::error!("nobody hears {name}: {}", describe(&cause));
    }
}
