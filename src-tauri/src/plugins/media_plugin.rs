//! 平台相册能力桥。
//!
//! Android 上通过 Kotlin `MediaPlugin` 访问 MediaStore；其他平台保留同样的接口，
//! 让相册扫描逻辑可以在桌面端用 Mock 后端测试，运行时则明确提示不支持。

use crate::error::{AppError, AppResult};
use crate::sync::media::{MediaBackend, MediaPage, QuerySpec};
use std::path::Path;

#[cfg(target_os = "android")]
use crate::sync::media::MediaEntry;
#[cfg(target_os = "android")]
use serde::{Deserialize, Serialize};
// AppHandle::state 来自 Manager trait，Android 分支必须显式引入。
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct MediaState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；桌面端保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-media")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                // Tauri 按 identifier + 类名拼全限定类名，必须与 Kotlin 的包名 com.scm.nas 一致。
                match api.register_android_plugin("com.scm.nas", "MediaPlugin") {
                    Ok(handle) => {
                        app.manage(MediaState { handle });
                    }
                    Err(error) => {
                        // 插件加载失败只禁用相册备份，绝不能让整个应用启动失败。
                        eprintln!("MediaPlugin 初始化失败，相册备份不可用: {error}");
                    }
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);

            Ok(())
        })
        .build()
}

/// 相册授权范围：partial 为真表示 Android 14 上只授权了用户选中的照片。
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAccess {
    pub granted: bool,
    pub partial: bool,
}

// 只能通过 new(AppHandle) 构造：Android 上持有 AppHandle，无法实现 Default。
#[derive(Clone)]
pub struct MediaBridge {    #[cfg(target_os = "android")]
    app: tauri::AppHandle,
}

impl MediaBridge {
    pub fn new(#[allow(unused_variables)] app: &tauri::AppHandle) -> Self {
        Self {
            #[cfg(target_os = "android")]
            app: app.clone(),
        }
    }

    /// 只有 Android 具备 MediaStore，桌面与 iOS 不支持相册数据源。
    pub fn supported(&self) -> bool {
        cfg!(target_os = "android")
    }

    /// 插件初始化失败时 state 不存在，这里返回错误而不是让 state() 直接 panic。
    #[cfg(target_os = "android")]
    fn plugin(&self) -> AppResult<tauri::State<'_, MediaState>> {
        self.app.try_state::<MediaState>().ok_or_else(|| {
            AppError::Api("相册插件初始化失败，相册备份不可用".to_string())
        })
    }

    // 仅非 Android 平台会走到，Android 构建下保留会产生 dead_code 警告。
    #[cfg_attr(target_os = "android", allow(dead_code))]
    fn unsupported() -> AppError {
        AppError::Api("相册备份仅支持 Android 客户端".to_string())
    }

    /// 注册相册变更监听；不支持的平台上是空操作。
    pub async fn watch(&self) -> AppResult<()> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            // run_mobile_plugin 的泛型是返回值类型，watch 没有返回体。
            let _: serde_json::Value = state
                .handle
                .run_mobile_plugin("watch", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
        }

        Ok(())
    }

    /// 读取并清除 ContentObserver 的脏标记，用于尽快触发一次增量扫描。
    pub async fn take_dirty(&self) -> AppResult<bool> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: DirtyResponse = state
                .handle
                .run_mobile_plugin("takeDirty", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response.dirty);
        }

        #[cfg(not(target_os = "android"))]
        Ok(false)
    }

    /// 当前相册授权范围；partial 为真说明 Android 14 上只授权了选中的照片。
    pub async fn access_state(&self) -> AppResult<MediaAccess> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: MediaAccess = state
                .handle
                .run_mobile_plugin("hasAccess", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response);
        }

        #[cfg(not(target_os = "android"))]
        Err(Self::unsupported())
    }

    /// 弹出系统相册授权对话框，返回授权结果。
    pub async fn request_access(&self) -> AppResult<MediaAccess> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: MediaAccess = state
                .handle
                .run_mobile_plugin("requestAccess", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response);
        }

        #[cfg(not(target_os = "android"))]
        Err(Self::unsupported())
    }
}

#[cfg(target_os = "android")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VolumeRequest<'a> {
    volume: &'a str,
}

#[cfg(target_os = "android")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QueryRequest<'a> {
    volume: &'a str,
    mode: &'a str,
    max_id: i64,
    max_modified: i64,
    after_id: i64,
    limit: u32,
}

#[cfg(target_os = "android")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportRequest<'a> {
    uri: &'a str,
    dest: String,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GenerationResponse {
    generation: i64,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DirtyResponse {
    dirty: bool,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportResponse {
    size: u64,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueryResponse {
    items: Vec<MediaItemJson>,
    #[serde(default)]
    partial_access: bool,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaItemJson {
    media_id: i64,
    uri: String,
    #[serde(default)]
    relative_path: String,
    display_name: String,
    size: i64,
    date_modified: i64,
    media_type: i32,
}

#[cfg(target_os = "android")]
impl From<MediaItemJson> for MediaEntry {
    fn from(item: MediaItemJson) -> Self {
        Self {
            media_id: item.media_id,
            uri: item.uri,
            relative_path: item.relative_path,
            display_name: item.display_name,
            size: item.size,
            date_modified: item.date_modified,
            media_type: item.media_type,
        }
    }
}

impl MediaBackend for MediaBridge {
    async fn generation(&self, volume: &str) -> AppResult<i64> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: GenerationResponse = state
                .handle
                .run_mobile_plugin("generation", VolumeRequest { volume })
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response.generation);
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = volume;
            Err(Self::unsupported())
        }
    }

    async fn query(&self, volume: &str, spec: QuerySpec) -> AppResult<MediaPage> {
        #[cfg(target_os = "android")]
        {
            let request = match spec {
                QuerySpec::Delta {
                    max_id,
                    max_modified,
                    limit,
                } => QueryRequest {
                    volume,
                    mode: "delta",
                    max_id,
                    max_modified,
                    after_id: 0,
                    limit,
                },
                QuerySpec::Reconcile { after_id, limit } => QueryRequest {
                    volume,
                    mode: "reconcile",
                    max_id: 0,
                    max_modified: 0,
                    after_id,
                    limit,
                },
            };
            let state = self.plugin()?;
            // 插件调用走 JNI 同步返回，媒体查询本身有分页上限，不会长时间占用调度线程。
            let response: QueryResponse = state
                .handle
                .run_mobile_plugin("query", request)
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(MediaPage {
                items: response.items.into_iter().map(MediaEntry::from).collect(),
                partial_access: response.partial_access,
            });
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = (volume, spec);
            Err(Self::unsupported())
        }
    }

    async fn export(&self, uri: &str, dest: &Path) -> AppResult<u64> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: ExportResponse = state
                .handle
                .run_mobile_plugin(
                    "export",
                    ExportRequest {
                        uri,
                        dest: dest.to_string_lossy().to_string(),
                    },
                )
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response.size);
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = (uri, dest);
            Err(Self::unsupported())
        }
    }
}
