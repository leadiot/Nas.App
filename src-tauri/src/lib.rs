// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

mod api;
mod commands;
mod config;
mod db;
mod error;
mod local_fs;
mod platform;
mod secret;
mod session;
mod state;
mod sync;

use state::AppState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

/// 显示并聚焦主窗口，供托盘与单实例复用。
fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 创建系统托盘图标与菜单。
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    TrayIconBuilder::new()
        .icon(
            app.default_window_icon()
                .cloned()
                .expect("missing default window icon"),
        )
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Nas.Net")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // 单实例插件必须最先注册，第二个实例会聚焦已有窗口后退出。
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // 自动更新与更新后重启；更新源由配置页提供，未配置时不发起检查。
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .expect("Failed to resolve app local data dir");
            let config_dir = app
                .path()
                .app_config_dir()
                .expect("Failed to resolve app config dir");

            std::fs::create_dir_all(&data_dir).expect("Failed to create app data dir");
            std::fs::create_dir_all(&config_dir).expect("Failed to create app config dir");

            // 数据库放在应用数据目录，避免 tauri dev 监听 src-tauri 时写库触发重启。
            // 数据库不存在时由 db::init 直接创建表结构，结构升级失败会整体回滚。
            let db_path = data_dir.join("nas.db");
            let db = tauri::async_runtime::block_on(db::init(&db_path)).unwrap_or_else(|error| {
                // 迁移失败已在数据库日志里写明回滚与备份位置，这里只保证不带着半迁移的库继续跑。
                panic!("本地数据库初始化失败：{error}（库文件 {}）", db_path.display())
            });

            let http = reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .expect("Failed to create HTTP client");

            app.manage(AppState {
                data_dir: data_dir.clone(),
                config_dir,
                db_path,
                db: db.clone(),
                http: http.clone(),
            });

            // 同步引擎在后台常驻，未被手动停止的启用目录会自动进入调度。
            let engine = sync::SyncEngine::new(
                db,
                http,
                data_dir,
                app.handle().clone(),
                5 * 1024 * 1024,
                4,
            );
            engine.bootstrap();
            app.manage(engine);

            setup_tray(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::app_info,
            commands::open_app_dir,
            commands::config_get,
            commands::config_set,
            commands::update_config,
            commands::setting_get,
            commands::setting_set,
            commands::terminal_status,
            commands::terminal_bind,
            commands::terminal_refresh,
            commands::terminal_logout,
            commands::folder_config_list,
            commands::folder_config_sync,
            commands::remote_list,
            commands::remote_create_folder,
            commands::remote_rename,
            commands::remote_delete,
            commands::remote_media_url,
            commands::remote_text,
            commands::remote_open,
            commands::secret_status,
            commands::secret_unlock,
            commands::trash_restore,
            commands::trash_clear,
            commands::sync_folder_list,
            commands::sync_folder_save,
            commands::sync_folder_set_enabled,
            commands::sync_folder_delete,
            commands::sync_log_list,
            commands::sync_log_delete,
            commands::sync_log_clear,
            commands::sync_log_retry,
            commands::local_roots,
            commands::local_home,
            commands::local_list,
            commands::sync_status,
            commands::sync_start,
            commands::sync_stop,
            commands::sync_scan,
            commands::note_list,
            commands::note_get,
            commands::note_save,
            commands::note_delete,
            commands::note_sync,
            commands::text_read,
            commands::text_write,
            commands::gtd_task_list,
            commands::gtd_task_save,
            commands::gtd_task_delete,
            commands::gtd_task_toggle,
            commands::gtd_task_sync,
            commands::gtd_detail_list,
            commands::gtd_detail_save,
            commands::gtd_detail_delete,
            commands::autostart_get,
            commands::autostart_set,
            commands::browser_open,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
