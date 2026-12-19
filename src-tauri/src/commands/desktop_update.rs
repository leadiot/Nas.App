//! 桌面端 portable 免安装版自更新（仅桌面端）。
//!
//! 安装版在打包时由 `tauri.release.conf.json` 的 `bundle.resources` 把 `nsis/install.info`
//! 静态打进 NSIS 安装器（目标路径 `install.info`，与主程序同目录），继续走 tauri-plugin-updater；
//! portable 解压目录不带该标记，走这里的自研流程：
//! 读取 latest.json 的 portable 段，下载 zip 并校验 SHA256，
//! 解压后拉起独立 helper 覆盖 exe 并重启。
//! 判断只看这一个标记文件，不依赖卸载器名称、安装路径等平台差异。
//! 与移动端的 APK 更新共用同一份 latest.json，只是读取不同的段。

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::{ipc::Channel, AppHandle, Manager};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopUpdateInfo {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub file_name: String,
}

/// 更新源地址复用桌面 updater 配置，避免维护第二份 URL。
fn endpoints(app: &AppHandle) -> Vec<String> {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("endpoints"))
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// 安装版标记文件：打包时由 release 配置的 `bundle.resources` 映射到主程序同目录，
/// portable 包不含此文件。名称需与 `nsis/install.info` 及配置里的目标路径保持一致。
const INSTALL_MARKER: &str = "install.info";

/// 纯判断：给定目录里有 `install.info` 即视为安装版，否则 portable。
fn is_portable_in(dir: &Path) -> bool {
    !dir.join(INSTALL_MARKER).exists()
}

/// 判断当前运行是否为 portable 免安装版：主程序同目录有 `install.info` 即为安装版。
/// 统一按标记文件判断，不区分平台、不检查卸载器或安装路径；
/// 取不到 current_exe 时保守视为安装版（走 Tauri updater，不触发自覆盖）。
#[tauri::command]
pub fn desktop_is_portable() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    is_portable_in(exe.parent().unwrap_or(Path::new(".")))
}

fn version_parts(text: &str) -> Vec<u64> {
    text.trim()
        .trim_start_matches('v')
        .split(|c: char| c == '.' || c == '-' || c == '+')
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

fn version_gt(left: &str, right: &str) -> bool {
    let mut a = version_parts(left);
    let mut b = version_parts(right);
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// 当前平台的 portable 包键，与 gen-latest-json.mjs 的命名保持一致。
fn portable_key() -> &'static str {
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };
    if cfg!(target_os = "windows") {
        if arch == "aarch64" {
            "windows-aarch64"
        } else {
            "windows-x86_64"
        }
    } else {
        "linux-x86_64"
    }
}

/// 检查是否有适用于当前平台的 portable 更新。非 portable 或已是最新时返回 null。
#[tauri::command]
pub async fn desktop_update_check(app: AppHandle) -> AppResult<Option<DesktopUpdateInfo>> {
    if !desktop_is_portable() {
        return Ok(None);
    }

    let urls = endpoints(&app);
    if urls.is_empty() {
        return Ok(None);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(AppError::from_reqwest)?;

    let mut manifest = None;
    for url in urls {
        let response = match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => response,
            _ => continue,
        };
        if let Ok(value) = response.json::<Value>().await {
            manifest = Some(value);
            break;
        }
    }
    let manifest = match manifest {
        Some(value) => value,
        None => return Ok(None),
    };

    let portable = match manifest.get("portable") {
        Some(value) => value,
        None => return Ok(None),
    };
    let version = match portable.get("version").and_then(Value::as_str) {
        Some(value) => value.to_string(),
        None => return Ok(None),
    };
    let current = app.package_info().version.to_string();
    if !version_gt(&version, &current) {
        return Ok(None);
    }

    let packages = match portable.get("packages").and_then(Value::as_object) {
        Some(value) => value,
        None => return Ok(None),
    };
    let entry = packages
        .get(portable_key())
        .ok_or_else(|| AppError::Api("更新源没有当前平台的 portable 包".to_string()))?;
    let url = entry
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Api("更新源缺少 portable 包地址".to_string()))?
        .to_string();
    let sha256 = entry
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Api("更新源缺少 portable 包校验值".to_string()))?
        .to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::Api("portable 包地址不是 HTTP(S) 链接".to_string()));
    }

    let raw_name = url.rsplit('/').next().unwrap_or("update.zip");
    let file_name = Path::new(raw_name.split('?').next().unwrap_or("update.zip"))
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("update.zip")
        .to_string();
    let notes = portable
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    Ok(Some(DesktopUpdateInfo {
        version,
        notes,
        url,
        sha256,
        file_name,
    }))
}

/// 下载 portable.zip 到缓存目录并校验 SHA256，返回本地文件路径。
#[tauri::command]
pub async fn desktop_update_download(
    app: AppHandle,
    url: String,
    sha256: String,
    file_name: String,
    on_event: Channel<Value>,
) -> AppResult<String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::Api("portable 包地址不是 HTTP(S) 链接".to_string()));
    }
    let safe_name = Path::new(&file_name)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::Api("无效的 portable 包文件名".to_string()))?;

    let dir = app
        .path()
        .cache_dir()
        .map_err(|error| AppError::Io(error.to_string()))?
        .join("updates");
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(safe_name);
    let partial = dir.join(format!("{safe_name}.part"));

    // 已存在且校验通过则直接复用（断点续传的落盘结果）。
    if target.exists() {
        let bytes = tokio::fs::read(&target).await?;
        let digest = hex::encode(Sha256::digest(&bytes));
        if digest.eq_ignore_ascii_case(&sha256) {
            on_event
                .send(json!({ "event": "Finished", "downloaded": bytes.len(), "total": bytes.len() }))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(target.to_string_lossy().to_string());
        }
        let _ = tokio::fs::remove_file(&target).await;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(AppError::from_reqwest)?;
    let mut response = client
        .get(&url)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;
    if !response.status().is_success() {
        return Err(AppError::Http(format!(
            "下载 portable 包失败：HTTP {}",
            response.status()
        )));
    }

    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    on_event
        .send(json!({ "event": "Started", "total": total }))
        .map_err(|error| AppError::Api(error.to_string()))?;

    while let Some(chunk) = response.chunk().await.map_err(AppError::from_reqwest)? {
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        on_event
            .send(json!({ "event": "Progress", "downloaded": downloaded, "total": total }))
            .map_err(|error| AppError::Api(error.to_string()))?;
    }
    file.flush().await?;
    drop(file);

    let digest = hex::encode(hasher.finalize());
    if !digest.eq_ignore_ascii_case(&sha256) {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(AppError::Api("portable 包校验失败，请重新下载".to_string()));
    }
    tokio::fs::rename(&partial, &target).await?;
    on_event
        .send(json!({ "event": "Finished", "downloaded": downloaded, "total": total }))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(target.to_string_lossy().to_string())
}

/// 解压 portable.zip、拉起 helper、退出当前进程。
/// 真正的文件覆盖在 helper 进程里完成（主程序退出后 exe 才可写）。
#[tauri::command]
pub async fn desktop_update_install(app: AppHandle, zip_path: String) -> AppResult<()> {
    if !desktop_is_portable() {
        return Err(AppError::Api("安装版请通过系统更新器安装".to_string()));
    }

    let zip_path = PathBuf::from(zip_path);
    if !zip_path.is_file() {
        return Err(AppError::Api("更新包不存在，请重新下载".to_string()));
    }

    let cache = app
        .path()
        .cache_dir()
        .map_err(|error| AppError::Io(error.to_string()))?
        .join("updates");
    let extract_dir = cache.join("pending");
    if extract_dir.exists() {
        tokio::fs::remove_dir_all(&extract_dir).await?;
    }
    tokio::fs::create_dir_all(&extract_dir).await?;

    // 解压并防路径穿越（zip slip）。
    {
        let file = std::fs::File::open(&zip_path).map_err(|e| AppError::Io(e.to_string()))?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| AppError::Api(format!("更新包损坏: {e}")))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| AppError::Api(format!("读取更新包失败: {e}")))?;
            let name = entry
                .name()
                .map_err(|e| AppError::Api(format!("读取更新包文件名失败: {e}")))?
                .into_owned();
            let relative = Path::new(&name);
            if relative.is_absolute() || name.contains("..") {
                return Err(AppError::Api("更新包包含非法路径".to_string()));
            }
            let out = extract_dir.join(relative);
            if entry.is_dir() {
                tokio::fs::create_dir_all(&out).await?;
            } else {
                if let Some(parent) = out.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                let mut target = std::fs::File::create(&out)
                    .map_err(|e| AppError::Io(e.to_string()))?;
                std::io::copy(&mut entry, &mut target)
                    .map_err(|e| AppError::Io(e.to_string()))?;
            }
        }
    }

    // zip 顶层为 Nas.App/，新版主程序与 helper 都在其中。
    let payload = extract_dir.join("Nas.App");
    let new_exe = if cfg!(windows) {
        payload.join("Nas.Net.exe")
    } else {
        payload.join("Nas.Net")
    };
    let helper = if cfg!(windows) {
        payload.join("nas-update-helper.exe")
    } else {
        payload.join("nas-update-helper")
    };
    if !new_exe.is_file() {
        return Err(AppError::Api("更新包缺少主程序".to_string()));
    }
    if !helper.is_file() {
        return Err(AppError::Api("更新包缺少替换器".to_string()));
    }

    let current_exe = std::env::current_exe().map_err(|e| AppError::Io(e.to_string()))?;
    let work_dir = std::env::current_dir().map_err(|e| AppError::Io(e.to_string()))?;

    // 独立进程拉起 helper：它会在主程序退出后完成覆盖与重启。
    std::process::Command::new(&helper)
        .args([&new_exe, &current_exe, &work_dir])
        .spawn()
        .map_err(|e| AppError::Io(format!("启动更新替换器失败: {e}")))?;

    // 主程序退出，释放对 exe 的占用；helper 接管后续覆盖。
    // 置关闭闸门 + window.close() 走正常销毁流程，避免 app.exit(0) 强杀触发
    // Chrome_WidgetWin_0 注销错误；CloseRequested 见闸门为 true 会放行。
    {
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_portable_in, version_gt, INSTALL_MARKER};
    use std::path::PathBuf;

    fn temp_case(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nas-update-marker-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn compares_release_versions() {
        assert!(version_gt("2.0.20", "2.0.19"));
        assert!(version_gt("v2.1.0", "2.0.99"));
        assert!(!version_gt("2.0.19", "2.0.19"));
        assert!(!version_gt("2.0.9", "2.0.20"));
    }

    #[test]
    fn detects_install_marker() {
        let dir = temp_case("marker");
        assert!(is_portable_in(&dir), "无标记应判为 portable");
        std::fs::write(dir.join(INSTALL_MARKER), "installed").unwrap();
        assert!(!is_portable_in(&dir), "有 install.info 应判为安装版");
        std::fs::remove_file(dir.join(INSTALL_MARKER)).unwrap();
        assert!(is_portable_in(&dir), "标记删除后重新判为 portable");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
