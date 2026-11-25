use easiercommit_core::error::AppError;
use easiercommit_core::{auth, github};

/// Current auth state. Prefers `gh`, falls back to a stored token.
#[tauri::command]
pub async fn auth_status() -> Result<github::AuthStatus, AppError> {
    tauri::async_runtime::spawn_blocking(github::status)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Begin Device Flow (Fallback path): returns the user code + verification URL.
#[tauri::command]
pub async fn start_device_flow() -> Result<auth::flow::DeviceStart, AppError> {
    tauri::async_runtime::spawn_blocking(auth::flow::start)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Poll until the user authorizes; stores the token and returns auth status.
#[tauri::command]
pub async fn poll_device_flow(args: auth::flow::PollArgs) -> Result<github::AuthStatus, AppError> {
    tauri::async_runtime::spawn_blocking(move || auth::flow::poll(args))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Delete the stored token (No-op for the gh-backed session).
#[tauri::command]
pub async fn sign_out() -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(auth::sign_out)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}
