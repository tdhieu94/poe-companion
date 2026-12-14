mod commands;
mod filter;
mod ninja;
mod price;
mod settings;
mod watcher;

use plan_store::PlanStore;
use settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub store: Mutex<PlanStore>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    /// True while the overlay takes mouse clicks (toggled by the hotkey).
    pub interactive: Mutex<bool>,
    /// Character and level from the newest level-up line seen this session.
    pub last_level: Mutex<Option<(String, u32)>>,
    /// poe.ninja price lists and when they were downloaded.
    pub prices: Mutex<Option<(std::time::Instant, std::sync::Arc<market::PriceDb>)>>,
    /// Official trade site client (rate limited) for pricing rares.
    pub trade: market::trade::TradeClient,
    /// Character the poe.ninja window was opened for (its builds go to them).
    pub ninja_for: Mutex<Option<String>>,
}

fn toggle_interactive(app: &tauri::AppHandle) {
    let on = !*app.state::<AppState>().interactive.lock().unwrap();
    set_interactive(app, on);
}

/// Interactive: the overlay is shown and takes mouse clicks. Otherwise it is
/// hidden and clicks go through to the game.
pub fn set_interactive(app: &tauri::AppHandle, on: bool) {
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    *app.state::<AppState>().interactive.lock().unwrap() = on;
    let _ = overlay.set_ignore_cursor_events(!on);
    if on {
        let _ = overlay.show();
    } else {
        let _ = overlay.hide();
    }
    let _ = app.emit_to("overlay", "overlay-interactive", on);
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let settings_path = dir.join("settings.json");
            let settings = Settings::load(&settings_path);
            let store = PlanStore::open(&dir.join("plans.sqlite"))?;

            let (ox, oy) = (settings.overlay_x, settings.overlay_y);

            // The hotkey only toggles our own window; nothing is sent to the game.
            let hotkey = settings.hotkey.clone();
            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, _shortcut, event| {
                        if event.state() == ShortcutState::Pressed {
                            toggle_interactive(app);
                        }
                    })
                    .build(),
            )?;
            if let Err(e) = app.global_shortcut().register(hotkey.as_str()) {
                eprintln!("cannot register hotkey {hotkey}: {e}");
            }

            app.manage(AppState {
                store: Mutex::new(store),
                settings: Mutex::new(settings),
                settings_path,
                interactive: Mutex::new(false),
                last_level: Mutex::new(None),
                prices: Mutex::new(None),
                trade: Default::default(),
                ninja_for: Mutex::new(None),
            });
            // Windows are created only now (tauri.conf.json has "create": false):
            // their pages call commands right away, which need AppState managed.
            for cfg in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), cfg)?.build()?;
            }
            if let Some(overlay) = app.get_webview_window("overlay") {
                overlay.set_ignore_cursor_events(true)?;
                overlay.set_position(tauri::LogicalPosition::new(ox, oy))?;
            }
            watcher::spawn(app.handle().clone());
            watcher::spawn_passive_sync(app.handle().clone());
            price::spawn_clipboard_watch(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::import_build,
            commands::get_active_plan,
            commands::set_step_done,
            commands::tree_svg,
            commands::get_settings,
            commands::set_settings,
            commands::client_txt_status,
            commands::node_stats,
            commands::overlay_state,
            commands::list_catalog,
            commands::list_characters,
            commands::choose_build,
            commands::refresh_build,
            commands::get_guide,
            commands::add_build_link,
            commands::plan_for,
            commands::add_character,
            commands::sync_passives,
            commands::make_filter,
            commands::gem_colours,
            commands::overlay_guide,
            commands::close_overlay,
            commands::save_overlay_position,
            commands::price_check,
            commands::rare_search,
            commands::open_trade,
            commands::open_ninja_builds,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
