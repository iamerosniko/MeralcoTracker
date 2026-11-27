// The server-function macro resolves `dioxus_fullstack` through this import.
#[allow(unused_imports)]
use dioxus::prelude::*;

use crate::model::{ReadingEdit, ReadingInput, SettingsInput, Snapshot};

/// Browser builds call these through the dev server, which owns `meralco.db`.
/// Android builds run the same functions against a SQLite file on the phone.
#[cfg(any(feature = "web", feature = "server"))]
type ApiError = dioxus::prelude::ServerFnError;

#[cfg(not(any(feature = "web", feature = "server")))]
#[derive(Debug)]
struct ApiError(String);

#[cfg(not(any(feature = "web", feature = "server")))]
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub async fn load_snapshot() -> std::result::Result<Snapshot, String> {
    api_load().await.map_err(|err| friendly(&err.to_string()))
}

pub async fn save_settings(input: SettingsInput) -> std::result::Result<Snapshot, String> {
    api_save_settings(input)
        .await
        .map_err(|err| friendly(&err.to_string()))
}

pub async fn add_reading(input: ReadingInput) -> std::result::Result<Snapshot, String> {
    api_add_reading(input)
        .await
        .map_err(|err| friendly(&err.to_string()))
}

pub async fn update_reading(input: ReadingEdit) -> std::result::Result<Snapshot, String> {
    api_update_reading(input)
        .await
        .map_err(|err| friendly(&err.to_string()))
}

pub async fn delete_reading(id: i64) -> std::result::Result<Snapshot, String> {
    api_delete_reading(id)
        .await
        .map_err(|err| friendly(&err.to_string()))
}

#[cfg_attr(
    any(feature = "web", feature = "server"),
    dioxus::prelude::post("/api/snapshot")
)]
async fn api_load() -> std::result::Result<Snapshot, ApiError> {
    #[cfg(any(feature = "server", feature = "mobile"))]
    {
        return stored(crate::db::load_snapshot());
    }
    #[cfg(not(any(feature = "server", feature = "mobile")))]
    {
        stored(Err(
            "The browser keeps this log in SQLite through the local dev server.".into(),
        ))
    }
}

#[cfg_attr(
    any(feature = "web", feature = "server"),
    dioxus::prelude::post("/api/settings")
)]
async fn api_save_settings(input: SettingsInput) -> std::result::Result<Snapshot, ApiError> {
    #[cfg(any(feature = "server", feature = "mobile"))]
    {
        return stored(crate::db::save_settings(input));
    }
    #[cfg(not(any(feature = "server", feature = "mobile")))]
    {
        let _ = input;
        stored(Err(
            "The browser keeps this log in SQLite through the local dev server.".into(),
        ))
    }
}

#[cfg_attr(
    any(feature = "web", feature = "server"),
    dioxus::prelude::post("/api/readings")
)]
async fn api_add_reading(input: ReadingInput) -> std::result::Result<Snapshot, ApiError> {
    #[cfg(any(feature = "server", feature = "mobile"))]
    {
        return stored(crate::db::add_reading(input));
    }
    #[cfg(not(any(feature = "server", feature = "mobile")))]
    {
        let _ = input;
        stored(Err(
            "The browser keeps this log in SQLite through the local dev server.".into(),
        ))
    }
}

#[cfg_attr(
    any(feature = "web", feature = "server"),
    dioxus::prelude::post("/api/readings/update")
)]
async fn api_update_reading(input: ReadingEdit) -> std::result::Result<Snapshot, ApiError> {
    #[cfg(any(feature = "server", feature = "mobile"))]
    {
        return stored(crate::db::update_reading(input));
    }
    #[cfg(not(any(feature = "server", feature = "mobile")))]
    {
        let _ = input;
        stored(Err(
            "The browser keeps this log in SQLite through the local dev server.".into(),
        ))
    }
}

#[cfg_attr(
    any(feature = "web", feature = "server"),
    dioxus::prelude::post("/api/readings/delete")
)]
async fn api_delete_reading(id: i64) -> std::result::Result<Snapshot, ApiError> {
    #[cfg(any(feature = "server", feature = "mobile"))]
    {
        return stored(crate::db::delete_reading(id));
    }
    #[cfg(not(any(feature = "server", feature = "mobile")))]
    {
        let _ = id;
        stored(Err(
            "The browser keeps this log in SQLite through the local dev server.".into(),
        ))
    }
}

#[cfg(any(feature = "server", feature = "mobile"))]
fn stored(
    result: std::result::Result<Snapshot, String>,
) -> std::result::Result<Snapshot, ApiError> {
    result.map_err(api_err)
}

#[cfg(not(any(feature = "server", feature = "mobile")))]
fn stored(
    result: std::result::Result<Snapshot, String>,
) -> std::result::Result<Snapshot, ApiError> {
    let _ = result;
    Err(api_err(
        "The browser keeps this log in SQLite through the local dev server.".into(),
    ))
}

#[cfg(any(feature = "web", feature = "server"))]
fn api_err(message: String) -> ApiError {
    dioxus::prelude::ServerFnError::ServerError {
        message,
        code: 400,
        details: None,
    }
}

#[cfg(not(any(feature = "web", feature = "server")))]
fn api_err(message: String) -> ApiError {
    ApiError(message)
}

fn friendly(err: &str) -> String {
    const MARKER: &str = "error running server function: ";
    if let Some(start) = err.find(MARKER) {
        let rest = &err[start + MARKER.len()..];
        if let Some(end) = rest.find(" (details:") {
            return rest[..end].to_string();
        }
        return rest.to_string();
    }
    err.to_string()
}
