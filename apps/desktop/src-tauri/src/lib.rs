//! Application Tauri de Constellation.

mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage({
            let state = commands::AppState::load(constellation_core::store::data_dir());
            // Regroupe dès le démarrage, avec les appareils déjà connus.
            state.store.lock().unwrap().regroup();
            state
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_settings,
            commands::network_info,
            commands::check_range,
            commands::known_devices,
            commands::update_device,
            commands::forget_device,
            commands::clear_devices,
            commands::set_parent,
            commands::set_icon,
            commands::inspect_device,
            commands::set_color,
            commands::group_devices,
            commands::ungroup_devices,
            commands::known_groups,
            commands::create_group,
            commands::add_to_group,
            commands::update_group,
            commands::delete_group,
            commands::open_url,
            commands::open_local_network_settings,
            commands::start_scan,
            commands::stop_scan,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Constellation");
}
