// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let thread = std::thread::current();
        let text = panic.to_string();
        // Only the main thread takes the app down with it.
        if thread.name() == Some("main") {
            if let Ok(machine) = dot_core::Machine::current() {
                dot_core::report::crashed(&machine, &text);
            }
        } else {
            commands::note("crash", &text);
        }
        usual(panic);
    }));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            commands::note("start", &format!("Dotfiles {}", app.package_info().version));
            Ok(())
        })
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
            commands::allow_links,
            commands::packages,
            commands::install_packages,
            commands::log,
            commands::last_crash,
            commands::show_log,
            commands::draft_report,
            commands::send_report,
            commands::open_report,
            commands::open_issue,
        ])
        .run(tauri::generate_context!())
        .expect("could not start the app");
}
