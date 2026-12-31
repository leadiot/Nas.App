// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

mod api;
mod commands;
mod config;
mod db;
mod error;
mod local_fs;
mod logger;
mod platform;
mod plugins;
mod secret;
mod session;
mod sql_log;
mod startup;
mod state;
mod sync;

use state::AppState;
use tauri::Manager;
#[cfg(desktop)]
use tauri::menu::{Menu, MenuItem};
#[cfg(desktop)]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

/// 显示并聚焦主窗口，供托盘复用。
#[cfg(desktop)]
fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 托盘菜单文案：按界面语言选择，可选 zh-CN / zh-TW / en，其余按简体中文处理。
#[cfg(desktop)]
fn tray_labels(locale: &str) -> (&'static str, &'static str) {
    match locale {
        "zh-TW" => ("顯示主介面", "退出"),
        "en" => ("Show Window", "Quit"),
        _ => ("显示主界面", "退出"),
    }
}

/// 按界面语言构建托盘菜单，供启动与切换语言时复用。
#[cfg(desktop)]
pub(crate) fn build_tray_menu(
    app: &tauri::AppHandle,
    locale: &str,
) -> tauri::Result<Menu<tauri::Wry>> {
    let (show_label, quit_label) = tray_labels(locale);
    let show = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    Menu::with_items(app, &[&show, &quit])
}

/// 安装主窗口关闭拦截器：按 ui.close_action 决定退出 / 隐藏 / 询问。
///
/// Tauri 的 CloseRequested 回调是同步的，无法等待前端异步对话框，
/// 因此 ask 模式下先 prevent_close 阻止关闭，再 emit 事件交给前端决策；
/// 对话框会一直等待用户选择，不设超时，避免无人操作时被强制退出。
/// 用户确认退出时由前端置闸门并触发窗口正常关闭，让 WebView 正常销毁，
/// 避免 app.exit(0) 强杀导致窗口类注销失败（Chrome_WidgetWin_0 / Error 1412）。
#[cfg(desktop)]
fn setup_close_handler(app: &tauri::AppHandle, config_dir: &std::path::Path, decided: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::sync::atomic::Ordering;
    use tauri::Emitter;

    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let config_dir = config_dir.to_path_buf();
    let app_for_event = app.clone();

    window.on_window_event(move |event| {
        let tauri::WindowEvent::CloseRequested { api, .. } = event else {
            return;
        };
        // 闸门为 true：这是程序主动触发的关闭（前端确认退出 / 托盘菜单退出），
        // 一律放行、走窗口正常销毁流程，不受 close_action 配置影响（含 hide 模式）。
        // 这样 WebView 会被正常销毁，而不是被 app.exit(0) 强杀触发窗口类注销错误。
        if decided.swap(false, Ordering::SeqCst) {
            return;
        }
        // 以下处理用户点窗口关闭按钮的关闭请求（非主动退出）。
        let action = config::load(&config_dir).ui.close_action;
        match action.as_str() {
            // 隐藏到托盘：阻止关闭并把窗口藏起来，同步引擎继续在后台运行。
            "hide" => {
                api.prevent_close();
                if let Some(window) = app_for_event.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            // 询问：阻止关闭并通知前端弹确认框，等前端决策。
            "ask" => {
                // 阻止关闭、弹确认框，并一直等待用户选择（不设超时）。
                api.prevent_close();
                let _ = app_for_event.emit("close-requested", ());
            }
            // quit 及其它未知值：不拦截，走默认关闭（唯一窗口关闭即进程退出）。
            _ => {}
        }
    });
}

/// 创建系统托盘图标与菜单。
#[cfg(desktop)]
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = build_tray_menu(app.app_handle(), "zh-CN")?;

    TrayIconBuilder::with_id("main")
        .icon(
            app.default_window_icon()
                .cloned()
                .expect("missing default window icon"),
        )
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("松果（Nas.Net）")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            // 托盘退出是明确的用户意图，不弹确认框：置闸门放行关闭拦截，
            // 再走窗口正常销毁流程，避免 app.exit(0) 强杀导致窗口类注销错误。
            "quit" => {
                use std::sync::atomic::Ordering;
                if let Some(state) = app.try_state::<AppState>() {
                    state.close_decided.store(true, Ordering::SeqCst);
                }
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.close();
                } else {
                    app.exit(0);
                }
            }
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
    let environment = match startup::detect_environment() {
        Ok(environment) => environment,
        Err(error) => {
            startup::report(&error);
            return;
        }
    };
    // 识别环境后立即应用日志级别：数据库迁移等早期日志也遵循有效环境，
    // 而不是只用构建形态的初值；显式 NAS_LOG_LEVEL 由 configure_level 覆盖。
    logger::configure_level(environment.default_log_level());

    // 桌面端沿用启动目录规则；移动端没有可靠的工作目录，在 setup 中改用应用沙箱。
    // 桌面占用句柄留在 run 作用域，移动端实例则由 Tauri 状态持有到进程结束。
    #[cfg(desktop)]
    let (data_dir, _instance) = match startup::claim() {
        Ok(claimed) => claimed,
        Err(error) => {
            startup::report(&error);
            return;
        }
    };

    // 桌面端用内嵌浏览窗口，移动端交给系统浏览器，都依赖 opener 插件。
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // 相册备份桥：Android 注册 MediaStore 插件，其他平台仅保留接口。
        .plugin(plugins::media_plugin::init())
        // 系统通讯录桥：导入与写回均在用户授权后执行。
        .plugin(plugins::contacts_plugin::init())
        // 系统短信桥：读取与写回系统短信库。
        .plugin(plugins::sms_plugin::init())
        // 文件访问权限桥：添加映射 / 恢复目录前预检 Android 存储权限。
        .plugin(plugins::storage_plugin::init())
        // 网络可用性桥：驱动「仅 WiFi 同步」闸门。
        .plugin(plugins::network_plugin::init())
        // 屏幕方向桥：移动端视频播放器切换横竖屏。
        .plugin(plugins::display_plugin::init())
        // 系统分享桥：移动端拉起系统分享面板发送链接或缓存文件。
        .plugin(plugins::share_plugin::init())
        // Android 安装器桥：应用内更新下载完成后调起系统安装器。
        .plugin(plugins::updater_plugin::init());
    #[cfg(desktop)]
    let builder = builder
        // 开机自启由系统拉起，工作目录不可预期，因此把本次的数据目录写进启动参数。
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(startup::autostart_arg(&data_dir))
                .build(),
        )
        // 自动更新与更新后重启；更新源由配置页提供，未配置时不发起检查。
        .plugin(tauri_plugin_updater::Builder::new().build())
        // 系统文件选择器：桌面端本地路径上传与规则导入；移动端用 WebView input[type=file]。
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init());

    builder
        .setup(move |app| {
            #[cfg(mobile)]
            let data_dir = {
                let root = app.path().app_data_dir()?;
                let (root, instance) = startup::claim_at(&root).map_err(|error| {
                    startup::report(&error);
                    error
                })?;
                app.manage(instance);
                root
            };

            // 配置与数据同目录，一个目录就是一整套独立状态。
            // 数据库不存在时由 db::init 直接创建表结构，结构升级失败会整体回滚。
            let config_dir = data_dir.clone();
            let db_path = data_dir.join("nas.db");
            // SQL 语句日志默认关闭，NAS_LOG_SQL=1 时才接管 sqlx 的语句事件。
            sql_log::init();
            let db = tauri::async_runtime::block_on(db::init(&db_path)).unwrap_or_else(|error| {
                // 迁移失败已在数据库日志里写明回滚与备份位置，这里只保证不带着半迁移的库继续跑。
                panic!(
                    "本地数据库初始化失败：{error}（库文件 {}）",
                    db_path.display()
                )
            });

            let http = reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(300))
                .build()
                .expect("Failed to create HTTP client");

            // 后缀规则离线快照与 info.json 同目录，供同步引擎与离线启动共用。
            api::file_types::set_snapshot_dir(data_dir.clone());

            // 同步引擎使用用户配置的分片大小与并发数，不再写死 5 MB / 4。
            let app_config = config::load(&config_dir);
            let chunk_size = (app_config.sync.chunk_size_mb.max(1) as u64) * 1024 * 1024;
            let concurrency = app_config.sync.concurrency.max(1) as usize;
            let backup = app_config.backup;
            let trash = app_config.trash;

            #[cfg(desktop)]
            let close_decided = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

            app.manage(AppState {
                environment,
                data_dir: data_dir.clone(),
                config_dir: config_dir.clone(),
                db_path: db_path.clone(),
                db: db.clone(),
                http: http.clone(),
                upload_cancels: std::sync::Mutex::new(std::collections::HashMap::new()),
                #[cfg(desktop)]
                close_decided: close_decided.clone(),
            });

            // 同步引擎在后台常驻，未被手动停止的启用目录会自动进入调度。
            let engine = sync::SyncEngine::new(
                db,
                http,
                data_dir,
                app.handle().clone(),
                chunk_size,
                concurrency,
                backup.clone(),
                trash,
                environment,
            );
            engine.apply_network_config(app_config.sync.wifi_only);
            engine.bootstrap();
            app.manage(engine);

            // 数据库迁移备份按同一套保留天数清理；引擎已初始化日志，此处可安全记录。
            if backup.auto_clean {
                let removed = db::clean_backup_files(&db_path, backup.retain_days);
                if removed > 0 {
                    logger::info(
                        "备份",
                        format!("已清理 {removed} 个过期数据库备份（保留 {} 天）", backup.retain_days),
                    );
                }
            }

            #[cfg(desktop)]
            setup_tray(app)?;

            // portable 更新残留（下载的 zip、.part、pending/ 暂存）在启动时清掉，
            // 只保留随包常驻的 upgrade/upgrade.exe。
            #[cfg(desktop)]
            commands::cleanup_upgrade_dir(app.app_handle());

            // 关闭行为拦截放在最后：此时 AppState 与配置目录都已就绪。
            #[cfg(desktop)]
            setup_close_handler(app.app_handle(), &config_dir, close_decided);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::runtime_info,
            commands::app_info,
            commands::lan_scan,
            commands::local_ipv4_addresses,
            commands::server_switch_host,
            commands::res_ext_rules,
            commands::res_ext_rules_clear,
            commands::photo_groups,
            commands::photo_group_images,
            commands::photo_all_images,
            commands::photo_search,
            commands::photo_album_create,
            commands::photo_album_rename,
            commands::photo_album_delete,
            commands::photo_album_add,
            commands::photo_album_remove,
            commands::photo_album_remove_res,
            commands::photo_album_details,
            commands::photo_face_group_rename,
            commands::photo_auto_tags,
            commands::file_meta_capabilities,
            commands::file_tag_dict,
            commands::file_tag_create,
            commands::file_tag_rename,
            commands::file_tag_delete,
            commands::file_tag_list,
            commands::file_tagged_files,
            commands::file_tag_add,
            commands::file_tag_add_by_name,
            commands::file_tag_remove,
            commands::file_remark_get,
            commands::file_remark_set,
            commands::home_ticker,
            commands::local_search,
            commands::access_history_add,
            commands::access_history_list,
            commands::access_history_clear,
            commands::search_history_add,
            commands::search_history_list,
            commands::search_history_clear,
            commands::app_platform,
            commands::quick_entries_list,
            commands::quick_entry_use,
            commands::quick_entries_save,
            commands::quick_entries_usage_reset,
            #[cfg(desktop)]
            commands::open_app_dir,
            #[cfg(desktop)]
            commands::set_devtools,
            #[cfg(desktop)]
            commands::tray_set_language,
            commands::config_get,
            commands::config_set,
            commands::update_config,
            #[cfg(desktop)]
            commands::desktop_is_portable,
            #[cfg(desktop)]
            commands::desktop_update_check,
            #[cfg(desktop)]
            commands::desktop_update_download,
            #[cfg(desktop)]
            commands::desktop_update_install,
            commands::mobile_update_check,
            commands::mobile_download_apk,
            commands::mobile_can_install,
            commands::mobile_open_install_settings,
            commands::mobile_verify_apk,
            commands::mobile_install_apk,
            commands::setting_get,
            commands::setting_set,
            commands::app_exit,
            #[cfg(desktop)]
            commands::close_decide,
            commands::terminal_status,
            commands::terminal_bind,
            commands::terminal_refresh,
            commands::terminal_logout,
            commands::folder_config_list,
            commands::folder_config_sync,
            commands::remote_list,
            commands::doc_list,
            commands::remote_create_folder,
            commands::remote_rename,
            commands::remote_delete,
            commands::remote_move_in_secret,
            commands::remote_move,
            commands::remote_move_check,
            commands::remote_dir_children,
            commands::remote_media_url,
            commands::remote_download_url,
            commands::remote_download_to_cache,
            commands::remote_text,
            #[cfg(desktop)]
            commands::remote_open,
            #[cfg(desktop)]
            commands::set_wallpaper,
            commands::secret_status,
            commands::secret_unlock,
            commands::secret_ticket,
            commands::secret_clear_open_cache,
            commands::remote_upload_stat,
            commands::remote_upload_cancel,
            commands::remote_upload_files,
            commands::remote_upload_bytes,
            commands::trash_restore,
            commands::trash_clear,
            commands::remote_share_create,
            commands::remote_share_list,
            commands::remote_share_revoke,
            commands::sync_folder_list,
            commands::sync_file_list,
            commands::sync_folder_save,
            commands::sync_rule_list,
            commands::sync_rule_save,
            commands::sync_rule_import,
            commands::sync_rule_delete_file,
            commands::sync_rule_delete_preview,
            commands::sync_rule_delete_matching,
            commands::sync_common_folder_candidates,
            commands::sync_folder_restore,
            commands::sync_folder_set_enabled,
            commands::sync_folder_delete,
            commands::sync_log_list,
            commands::sync_log_delete,
            commands::sync_log_clear,
            commands::sync_log_retry,
            commands::local_roots,
            commands::local_home,
            commands::local_list,
            commands::local_delete,
            commands::sync_status,
            commands::sync_net_state,
            commands::media_access_status,
            commands::media_request_access,
            commands::storage_permission_check,
            commands::storage_permission_request,
            commands::sync_start,
            commands::sync_stop,
            commands::sync_scan,
            commands::sync_run,
            commands::note_list,
            commands::note_get,
            commands::note_save,
            commands::note_delete,
            commands::note_cat_list,
            commands::note_cat_save,
            commands::note_cat_delete,
            commands::note_sync,
            commands::contact_list,
            commands::contact_get,
            commands::contact_save,
            commands::contact_delete,
            commands::contact_import,
            commands::contact_sync,
            commands::contact_system_import,
            commands::contact_system_export,
            commands::sms_list,
            commands::sms_get,
            commands::sms_save,
            commands::sms_delete,
            commands::sms_import,
            commands::sms_sync,
            commands::sms_system_import,
            commands::sms_system_export,
            commands::otp_list,
            commands::otp_get,
            commands::otp_save,
            commands::otp_delete,
            commands::otp_import,
            commands::otp_sync,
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
            commands::music_list,
            commands::music_create,
            commands::music_rename,
            commands::music_delete,
            commands::music_items,
            commands::music_add,
            commands::music_remove,
            commands::music_favorites,
            commands::music_favorite_toggle,
            commands::music_sync,
            #[cfg(desktop)]
            commands::autostart_get,
            #[cfg(desktop)]
            commands::autostart_set,
            commands::browser_open,
            commands::set_screen_orientation,
            commands::system_share_text,
            commands::system_share_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
