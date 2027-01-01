// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::set_repo,
            commands::start,
            commands::search,
            commands::stop_search,
            commands::undo,
            commands::pull,
            commands::create_repo,
            commands::preview,
            commands::apply,
            commands::reveal,
            commands::open_developer_settings,
            commands::packages,
            commands::install_packages,
        ])
        .run(tauri::generate_context!())
        .expect("could not start the app");
}
