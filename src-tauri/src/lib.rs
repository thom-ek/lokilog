mod commands;
mod error;
mod loki;
mod menu;
mod secrets;
mod store;

use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = store::Store::open(&dir.join("lokilog.db"))?;
            app.manage(commands::AppState::new(store)?);
            #[cfg(target_os = "macos")]
            app.set_menu(menu::build(app.handle(), &menu::MenuLabels::default())?)?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if [menu::SETTINGS, menu::CONNECTIONS, menu::NEW_CONNECTION].contains(&id) {
                let _ = app.emit("menu", id);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_profiles,
            commands::save_profile,
            commands::delete_profile,
            commands::grafana_datasources,
            commands::list_labels,
            commands::label_values,
            commands::query_logs,
            commands::query_volume,
            commands::list_saved_queries,
            commands::save_query,
            commands::delete_query,
            commands::list_history,
            commands::system_locale,
            commands::set_menu_labels,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
