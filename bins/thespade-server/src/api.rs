//! The interface of plan 6.7. Saved game and settings travel as the text of a [`Document`], and the number in `ETag` is their revision.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /api/save` | 200 with the game, or 204 if there is none. `ETag` in both cases, and [`Trouble::HEADER`] if data was damaged |
//! | `PUT /api/save` with `If-Match` | 200, or 409 with the game that somebody else has stored meanwhile (empty if there is none any more) |
//! | `DELETE /api/save`, `If-Match` if wanted | 200 or 409 |
//! | `GET /api/settings`, `PUT /api/settings` | 200. As long as nothing is stored: what the configuration says |
//! | `GET /api/config`, `GET /api/health` | 200 with JSON |
//!
//! Everything else that goes wrong is JSON with one entry `error`: a word for programs. Whoever asks for the name of a stranger does not get
//! this far: [`crate::names`].

use std::fmt::Display;
use std::sync::Arc;

use axum::extract::rejection::StringRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_MATCH};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tower_http::set_header::SetResponseHeaderLayer;
use ts_core::Settings;
use ts_save::{Backend, Document, LONGEST, Reading, SAVE, SETTINGS, Slot, Store, StoreError, Trouble, Written};

use crate::texts::{TEXTS, fill};

struct Shared {
    store: Store,
    backend: Backend,
    settings: Settings,
}

type Api = State<Arc<Shared>>;

/// `settings` are those that hold until the player changes them.
pub fn router(store: Store, backend: Backend, settings: Settings) -> Router {
    Router::new()
        .route("/save", get(read_save).put(write_save).delete(delete_save))
        .route("/settings", get(read_settings).put(write_settings))
        .route("/config", get(config))
        .route("/health", get(health))
        .fallback(|| async { Refusal::NoSuchThing })
        .method_not_allowed_fallback(|| async { Refusal::NoSuchMethod })
        .layer(DefaultBodyLimit::max(LONGEST))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(Arc::new(Shared {
            store,
            backend,
            settings,
        }))
}

#[derive(Debug)]
pub enum Refusal {
    TooLarge,
    Damaged(String),
    Unreadable(String),
    NeedsRevision,
    ForeignOrigin,
    NoSuchThing,
    NoSuchMethod,
    /// What exactly is wrong with the disk is written on the console and is nobody else's business.
    Storage,
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (status, word, detail) = match self {
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too-large", None),
            Self::Damaged(cause) => (StatusCode::BAD_REQUEST, "damaged", Some(cause)),
            Self::Unreadable(cause) => (StatusCode::UNPROCESSABLE_ENTITY, "unreadable", Some(cause)),
            Self::NeedsRevision => (StatusCode::PRECONDITION_REQUIRED, "needs-if-match", None),
            Self::ForeignOrigin => (StatusCode::FORBIDDEN, "foreign-origin", None),
            Self::NoSuchThing => (StatusCode::NOT_FOUND, "no-such-thing", None),
            Self::NoSuchMethod => (StatusCode::METHOD_NOT_ALLOWED, "no-such-method", None),
            Self::Storage => (StatusCode::INTERNAL_SERVER_ERROR, "storage", None),
        };
        (status, Json(json!({ "error": word, "detail": detail }))).into_response()
    }
}

/// A body that is too long, was cut off or is no text.
impl From<StringRejection> for Refusal {
    fn from(cause: StringRejection) -> Self {
        if cause.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self::TooLarge
        } else {
            Self::Damaged(cause.body_text())
        }
    }
}

/// Disks are slow, so the work with the store happens beside the threads that serve everybody.
async fn with_store<T: Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&Store) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, Refusal> {
    let failed = |cause: &dyn Display| {
        eprintln!("{}", fill(&TEXTS.storage_failed, &[("cause", &cause)]));
        Refusal::Storage
    };
    let result = tokio::task::spawn_blocking(move || work(&shared.store)).await;
    result.map_err(|cause| failed(&cause))?.map_err(|cause| failed(&cause))
}

/// Tells the player if data was damaged.
fn report(slot: Slot, reading: &Reading) {
    let (text, cause) = match &reading.trouble {
        Some(Trouble::Restored(cause)) => (&TEXTS.restored, cause),
        Some(Trouble::Lost(cause)) => (&TEXTS.lost, cause),
        None => return,
    };
    eprintln!("{}", fill(text, &[("slot", &slot.name()), ("cause", cause)]));
}

fn tag(revision: u64) -> [(axum::http::HeaderName, String); 1] {
    [(ETAG, format!("\"{revision}\""))]
}

fn answer(status: StatusCode, reading: &Reading) -> Response {
    let headers = tag(reading.revision);
    let mut response = match &reading.document {
        Some(document) => {
            let kind = [(CONTENT_TYPE, "application/json")];
            (status, headers, kind, document.to_text()).into_response()
        }
        None => (status, headers).into_response(),
    };
    if let Some(trouble) = &reading.trouble {
        let word = HeaderValue::from_static(trouble.word());
        response.headers_mut().insert(Trouble::HEADER, word);
    }
    response
}

/// The revision that the sender has seen last.
fn seen(headers: &HeaderMap) -> Result<Option<u64>, Refusal> {
    let Some(value) = headers.get(IF_MATCH) else {
        return Ok(None);
    };
    let number = value
        .to_str()
        .ok()
        .and_then(|value| value.trim_matches('"').parse().ok());
    number.map(Some).ok_or(Refusal::NeedsRevision)
}

fn outcome(slot: Slot, written: &Written) -> Response {
    match written {
        Written::Stored { revision } => (tag(*revision), Json(json!({ "revision": revision }))).into_response(),
        Written::Stale(reading) => {
            report(slot, reading);
            answer(StatusCode::CONFLICT, reading)
        }
    }
}

async fn read_save(State(shared): Api) -> Result<Response, Refusal> {
    let reading = with_store(shared, |store| store.read(Slot::Save)).await?;
    report(Slot::Save, &reading);
    let status = if reading.document.is_some() {
        StatusCode::OK
    } else {
        StatusCode::NO_CONTENT
    };
    Ok(answer(status, &reading))
}

async fn write_save(
    State(shared): Api,
    headers: HeaderMap,
    body: Result<String, StringRejection>,
) -> Result<Response, Refusal> {
    let document = document(body?)?;
    // Whoever stores a game has to be able to load it again.
    SAVE.read(&document)
        .map_err(|cause| Refusal::Unreadable(cause.to_string()))?;
    let based_on = seen(&headers)?.ok_or(Refusal::NeedsRevision)?;
    let written = with_store(shared, move |store| {
        store.replace(Slot::Save, Some(based_on), &document)
    });
    Ok(outcome(Slot::Save, &written.await?))
}

async fn delete_save(State(shared): Api, headers: HeaderMap) -> Result<Response, Refusal> {
    let based_on = seen(&headers)?;
    let written = with_store(shared, move |store| store.clear(Slot::Save, based_on)).await?;
    Ok(outcome(Slot::Save, &written))
}

async fn read_settings(State(shared): Api) -> Result<Response, Refusal> {
    let usual = SETTINGS.write(&shared.settings);
    let mut reading = with_store(shared, |store| store.read(Slot::Settings)).await?;
    report(Slot::Settings, &reading);
    reading.document.get_or_insert(usual);
    Ok(answer(StatusCode::OK, &reading))
}

/// The last one to change an option is right.
async fn write_settings(State(shared): Api, body: Result<String, StringRejection>) -> Result<Response, Refusal> {
    let document = document(body?)?;
    SETTINGS
        .read(&document)
        .map_err(|cause| Refusal::Unreadable(cause.to_string()))?;
    let written = with_store(shared, move |store| store.replace(Slot::Settings, None, &document)).await?;
    Ok(outcome(Slot::Settings, &written))
}

fn document(body: String) -> Result<Document, Refusal> {
    Document::from_text(&body).map_err(|damage| Refusal::Damaged(damage.to_string()))
}

async fn config(State(shared): Api) -> Response {
    Json(json!({ "settings": shared.settings })).into_response()
}

async fn health(State(shared): Api) -> Response {
    Json(json!({
        "game": "TheSpade Adventures",
        "version": env!("CARGO_PKG_VERSION"),
        "save_version": SAVE.version(),
        "settings_version": SETTINGS.version(),
        "storage": shared.backend,
    }))
    .into_response()
}
