use easiercommit_core::error::AppError;
use easiercommit_core::github;

/// Fetch the authenticated user's contribution calendar (Heatmap data). `year` = None → rolling last year; Some(y) → that calendar year.
#[tauri::command]
pub async fn contribution_calendar(
    year: Option<i32>,
) -> Result<github::ContributionCalendar, AppError> {
    tauri::async_runtime::spawn_blocking(move || github::contribution_calendar(year))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}
