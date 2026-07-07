mod auth;
mod commands;
mod error;
mod git;
mod github;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      commands::git::git_available,
      commands::git::scan_repo,
      commands::git::stage_change,
      commands::git::unstage_change,
      commands::git::backdated_commit,
      commands::git::push,
      commands::git::git_log,
      commands::git::commit_details,
      commands::auth::auth_status,
      commands::auth::start_device_flow,
      commands::auth::poll_device_flow,
      commands::auth::sign_out,
      commands::github::contribution_calendar,
    ])
    .run(tauri::generate_context!())
    .expect("Error while running tauri application");
}
