use crate::api;
use crate::config::{self, AppConfig};
use crate::error::{AppError, AppResult};
use crate::session::TerminalStatusView;
use crate::startup::AppEnvironment;
use crate::state::AppState;
use crate::sync::SyncEngine;
use serde::Serialize;
use tauri::AppHandle;
#[cfg(desktop)]
use tauri::Manager;
#[cfg(desktop)]
use tauri_plugin_autostart::ManagerExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub config_dir: String,
    pub db_path: String,
}

#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub environment: AppEnvironment,
    pub debug_build: bool,
}

/// 前后端共享的运行环境；debugBuild 单独描述构建形态，不与环境混用。
#[tauri::command]
pub fn runtime_info(state: tauri::State<'_, AppState>) -> RuntimeInfo {
    RuntimeInfo {
        environment: state.environment,
        debug_build: cfg!(debug_assertions),
    }
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: tauri::State<'_, AppState>) -> AppInfo {
    let package = app.package_info();

    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        config_dir: state.config_dir.to_string_lossy().to_string(),
        db_path: state.db_path.to_string_lossy().to_string(),
    }
}

/// 打开程序目录或应用数据目录。
#[cfg(desktop)]
#[tauri::command]
pub fn open_app_dir(state: tauri::State<'_, AppState>, kind: String) -> AppResult<()> {
    let path = match kind.as_str() {
        "exe" => std::env::current_exe()
            .map_err(|e| AppError::Api(e.to_string()))?
            .parent()
            .map(std::path::Path::to_path_buf)
            .ok_or_else(|| AppError::Api("无法获取程序目录".to_string()))?,
        "data" => state.data_dir.clone(),
        _ => return Err(AppError::Api("无效的目录类型".to_string())),
    };

    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| AppError::Api(e.to_string()))
}

/// 开发者工具开关：与调试模式联动，关闭时屏蔽 F12 / Ctrl+Shift+I。
///
/// WebView2 的开发者工具快捷键在浏览器进程里处理，页面 preventDefault 拦不住；
/// 只改 AreDevToolsEnabled 在部分版本上拦不住快捷键，因此同时在 AcceleratorKeyPressed
/// 阶段把按键标记为已处理。其它平台没有等价开关，调用视为成功。
#[cfg(desktop)]
#[tauri::command]
pub async fn set_devtools(app: AppHandle, enabled: bool) -> AppResult<()> {
    #[cfg(windows)]
    {
        devtools_guard::set_allowed(enabled);
        let windows = app.webview_windows();
        crate::logger::info(
            "devtools",
            format!("set_devtools enabled={enabled}, 目标窗口数={}", windows.len()),
        );
        if windows.is_empty() {
            return Err(AppError::Api("没有可用的窗口".to_string()));
        }

        let mut failure = None;
        for (label, window) in windows {
            if let Err(error) = apply_devtools(&window, &label, enabled) {
                failure = Some(error);
            }
        }

        return match failure {
            Some(message) => Err(AppError::Api(message)),
            None => Ok(()),
        };
    }

    #[cfg(not(windows))]
    {
        let _ = (app, enabled);
        Ok(())
    }
}

/// 关闭开发者工具并注册按键拦截；可在任意窗口创建后调用，重复调用无副作用。
#[cfg(windows)]
fn apply_devtools(window: &tauri::WebviewWindow, label: &str, enabled: bool) -> Result<(), String> {
    let label = label.to_string();
    window
        .with_webview(move |webview| {
            let controller = webview.controller();
            devtools_guard::ensure(&controller, &label);
            let result = unsafe {
                controller.CoreWebView2().map_err(|e| e.to_string()).and_then(|core| {
                    core.Settings()
                        .map_err(|e| e.to_string())
                        .and_then(|settings| {
                            settings.SetAreDevToolsEnabled(enabled).map_err(|e| e.to_string())
                        })
                })
            };
            match result {
                Ok(()) => crate::logger::info("devtools", format!("{label}: enabled={enabled}")),
                Err(message) => {
                    crate::logger::warn("devtools", format!("{label}: 设置失败 {message}"));
                }
            }
        })
        .map_err(|e| e.to_string())
}

/// 调试模式关闭时在 WebView2 按键阶段拦掉开发者工具快捷键。
///
/// WebView2 的 AcceleratorKeyPressed 早于浏览器进程处理快捷键，标记 Handled 后
/// F12 / Ctrl+Shift+I 不会再打开 DevTools；调试模式打开时直接放行。
#[cfg(windows)]
mod devtools_guard {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use webview2_com::{
        AcceleratorKeyPressedEventHandler,
        Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};

    /// 是否放行开发者工具，由前端按调试模式同步。
    static ALLOWED: AtomicBool = AtomicBool::new(false);
    /// 已注册按键拦截的窗口 label，避免同一窗口重复注册事件处理器。
    static GUARDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn set_allowed(allowed: bool) {
        ALLOWED.store(allowed, Ordering::Relaxed);
    }

    pub fn is_allowed() -> bool {
        ALLOWED.load(Ordering::Relaxed)
    }

    pub fn ensure(controller: &ICoreWebView2Controller, label: &str) {
        let Ok(mut guarded) = GUARDED.lock() else {
            return;
        };
        if guarded.iter().any(|item| item == label) {
            return;
        }

        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_sender, args| {
            if let Some(args) = args {
                let mut virtual_key = 0u32;
                unsafe { args.VirtualKey(&mut virtual_key)? };
                if !is_allowed() && is_devtools_hotkey(virtual_key) {
                    unsafe { args.SetHandled(true)? };
                    crate::logger::info(
                        "devtools",
                        format!("拦截开发者工具快捷键 vk={virtual_key}"),
                    );
                }
            }
            Ok(())
        }));

        let mut token = 0;
        if unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }.is_ok() {
            guarded.push(label.to_string());
        }
    }

    /// F12 与 Ctrl+Shift+C / I / J 都是开发者工具入口。
    fn is_devtools_hotkey(virtual_key: u32) -> bool {
        match virtual_key {
            0x7B => true,
            0x43 | 0x49 | 0x4A => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                ctrl && shift
            }
            _ => false,
        }
    }
}

#[tauri::command]
pub fn config_get(state: tauri::State<'_, AppState>) -> AppConfig {
    config::load(&state.config_dir)
}

#[tauri::command]
pub fn config_set(
    state: tauri::State<'_, AppState>,
    config: AppConfig,
    engine: tauri::State<'_, SyncEngine>,
) -> AppResult<()> {
    config::save(&state.config_dir, &config)?;
    // 调试模式随配置持久化，切换后立即生效：关闭时退回当前环境的默认级别。
    // 显式 NAS_LOG_LEVEL 优先，运行时改配置不能把它冲掉。
    let level = if config.debug.enabled {
        "DEBUG"
    } else {
        state.environment.default_log_level()
    };
    crate::logger::configure_level(level);
    let chunk_size = (config.sync.chunk_size_mb.max(1) as u64) * 1024 * 1024;
    let concurrency = config.sync.concurrency.max(1) as usize;
    engine.apply_transfer_config(chunk_size, concurrency);
    engine.apply_backup_config(config.backup.auto_clean, config.backup.retain_days);
    engine.apply_trash_config(config.trash.auto_clean, config.trash.retain_days);
    engine.apply_network_config(config.sync.wifi_only);
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfigInfo {
    /// 发布配置中的更新源数量，为 0 表示当前构建未开启自动更新。
    pub endpoints: usize,
}

#[tauri::command]
pub fn update_config(app: AppHandle) -> UpdateConfigInfo {
    // 移动端不注册 updater，启动页据此跳过桌面更新检查。
    if cfg!(mobile) {
        return UpdateConfigInfo { endpoints: 0 };
    }

    let endpoints = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("endpoints"))
        .and_then(|value| value.as_array())
        .map(|items| items.len())
        .unwrap_or(0);

    UpdateConfigInfo { endpoints }
}

#[tauri::command]
pub async fn setting_get(
    state: tauri::State<'_, AppState>,
    key: String,
) -> AppResult<Option<String>> {
    Ok(crate::db::get_setting(&state.db, &key).await?)
}

#[tauri::command]
pub async fn setting_set(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<()> {
    crate::db::set_setting(&state.db, &key, &value).await?;
    Ok(())
}

/// 请求 App 整体退出（桌面端走窗口正常销毁，移动端退出当前 Activity 栈）。
/// 供前端"不同意隐私政策"等强制退出场景使用。
#[tauri::command]
pub fn app_exit(app: AppHandle) {
    #[cfg(desktop)]
    {
        // 桌面端避免 app.exit(0) 强杀带 WebView 的窗口导致窗口类注销错误（Error 1412）。
        // 置闸门后主动关闭主窗口，CloseRequested 会放行，走正常销毁流程。
        use std::sync::atomic::Ordering;
        if let Some(state) = app.try_state::<AppState>() {
            state.close_decided.store(true, Ordering::SeqCst);
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.close();
            return;
        }
    }
    // 移动端，或桌面端无主窗口时兜底。
    app.exit(0);
}

/// 关闭确认对话框的决策入口（仅桌面端）。
///
/// 由前端在用户点「隐藏 / 退出 / 取消」后调用；remember 为真时把选择写入配置，
/// 下次关闭不再询问。退出走窗口正常关闭（而非 app.exit 强杀），让 WebView 正常销毁。
#[cfg(desktop)]
#[tauri::command]
pub fn close_decide(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    action: String,
    remember: bool,
) -> AppResult<()> {
    use std::sync::atomic::Ordering;

    if remember {
        let mut config = config::load(&state.config_dir);
        config.ui.close_action = action.clone();
        config::save(&state.config_dir, &config)?;
    }

    match action.as_str() {
        // 取消：窗口保持打开，不做任何动作。
        "cancel" => {}
        "hide" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        // 退出：置闸门后主动触发窗口关闭，CloseRequested 放行走正常销毁流程。
        _ => {
            state.close_decided.store(true, Ordering::SeqCst);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            } else {
                app.exit(0);
            }
        }
    }
    Ok(())
}

/// 按界面语言重建托盘菜单；移动端没有托盘，直接忽略。
#[cfg(desktop)]
#[tauri::command]
pub async fn tray_set_language(app: AppHandle, locale: String) -> AppResult<()> {
    let Some(tray) = app.tray_by_id("main") else {
        return Ok(());
    };
    let menu = crate::build_tray_menu(&app, &locale).map_err(|e| AppError::Api(e.to_string()))?;
    tray.set_menu(Some(menu))
        .map_err(|e| AppError::Api(e.to_string()))?;
    Ok(())
}

/// 读取本地会话，未绑定时返回 null。
/// 只返回展示所需字段与 bound 标志，令牌不跨 Rust↔JS 边界。
#[tauri::command]
pub fn terminal_status(state: tauri::State<'_, AppState>) -> Option<TerminalStatusView> {
    crate::session::load_cached(&state.data_dir)
        .as_ref()
        .map(TerminalStatusView::from)
}

/// 设备绑定，成功后写入 info.json。
#[tauri::command]
pub async fn terminal_bind(
    state: tauri::State<'_, AppState>,
    host: String,
    codes: String,
    pass: String,
) -> AppResult<TerminalStatusView> {
    // 协议随地址一起记入 info.json，之后所有请求按它走明文或加密。
    let host = api::bind_host(&host);
    let info = api::bind(&state.http, &host, &codes, &pass).await?;
    info.save(&state.data_dir)?;

    Ok(TerminalStatusView::from(&info))
}

/// 刷新访问令牌。
#[tauri::command]
pub async fn terminal_refresh(
    state: tauri::State<'_, AppState>,
) -> AppResult<TerminalStatusView> {
    // 与调度器共用刷新锁，避免两处并发刷新互相覆盖令牌。
    let _refresh = crate::session::refresh_lock().await;
    let current = crate::session::load_cached(&state.data_dir)
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))?;

    let next = api::refresh(&state.http, &current).await?;
    next.save(&state.data_dir)?;

    Ok(TerminalStatusView::from(&next))
}

/// 退出登录，保留主机地址。
#[tauri::command]
pub fn terminal_logout(state: tauri::State<'_, AppState>) -> AppResult<()> {
    crate::api::file_types::clear_cache();
    if let Some(mut info) = crate::session::load_cached(&state.data_dir) {
        info.clear_token();
        info.save(&state.data_dir)?;
    }

    Ok(())
}

/// 读取开机自启状态。
#[cfg(desktop)]
#[tauri::command]
pub fn autostart_get(app: AppHandle) -> AppResult<bool> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| AppError::Api(e.to_string()))
}

/// 设置开机自启。
#[cfg(desktop)]
#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> AppResult<()> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };

    result.map_err(|e| AppError::Api(e.to_string()))
}

/// 校验浏览器地址，仅允许 http/https，缺少协议时补 https。
fn browser_url(input: &str) -> AppResult<tauri::Url> {
    let text = input.trim();
    if text.is_empty() {
        return Err(AppError::Api("请输入网址".to_string()));
    }

    let text = if text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    };

    let url = tauri::Url::parse(&text).map_err(|e| AppError::Api(format!("无效的网址: {e}")))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        _ => Err(AppError::Api("仅支持 http/https 网址".to_string())),
    }
}

/// 移动端没有内嵌浏览窗口，交给系统浏览器打开。
#[cfg(mobile)]
#[tauri::command]
pub async fn browser_open(app: AppHandle, url: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;

    let url = browser_url(&url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| AppError::Api(e.to_string()))
}

/// 在内嵌浏览窗口中打开网址，已有窗口时复用。
/// 必须是 async 命令：同步命令在主线程执行，此时创建窗口会在 Windows 上死锁（wry#583），
/// 表现为窗口空白且标题栏无响应。
#[cfg(desktop)]
#[tauri::command]
pub async fn browser_open(app: AppHandle, url: String) -> AppResult<()> {
    let url = browser_url(&url)?;

    if let Some(window) = app.get_webview_window("browser") {
        window
            .navigate(url)
            .map_err(|e| AppError::Api(e.to_string()))?;
        let _ = window.show();
        let _ = window.set_focus();

        return Ok(());
    }

    let _window = tauri::WebviewWindowBuilder::new(&app, "browser", tauri::WebviewUrl::External(url))
        .title("浏览器")
        .inner_size(1100.0, 760.0)
        .build()
        .map_err(|e| AppError::Api(e.to_string()))?;

    // 内嵌浏览窗口是后创建的，需要单独套用开发者工具开关；失败只记日志，不影响开窗
    #[cfg(windows)]
    if let Err(message) = apply_devtools(&_window, _window.label(), devtools_guard::is_allowed()) {
        crate::logger::warn("devtools", format!("browser: {message}"));
    }

    Ok(())
}

#[cfg(test)]
mod browser_tests {
    use super::browser_url;

    #[test]
    fn normalizes_browser_urls() {
        assert_eq!(
            browser_url("example.com").unwrap().as_str(),
            "https://example.com/"
        );
        assert_eq!(
            browser_url(" http://a.cn/x ").unwrap().as_str(),
            "http://a.cn/x"
        );
        assert!(browser_url("").is_err());
        assert!(browser_url("   ").is_err());
        assert!(browser_url("ftp://a.cn").is_err());
        assert!(browser_url("file:///C:/a.txt").is_err());
    }
}
