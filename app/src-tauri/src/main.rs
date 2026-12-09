#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod docs;
mod legacy;
mod mail;
mod model;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| commands::setup(app))
        .invoke_handler(tauri::generate_handler![
            commands::init,
            commands::choose_workspace,
            commands::get_db,
            commands::save_prefs,
            commands::save_mail,
            commands::pe_add,
            commands::pe_edit,
            commands::pe_delete,
            commands::pe_set_notes,
            commands::visite_add,
            commands::visite_edit,
            commands::visite_delete,
            commands::visite_file,
            commands::mark_cr_sent,
            commands::prepare_mail,
            commands::open_path,
            commands::import_csv,
            commands::reimport_legacy,
            commands::pick_file
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
