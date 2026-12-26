//! 平台能力桥插件：按需调用系统能力，非 Android 平台退化为接口形态。
//!
//! 各插件通过 Tauri plugin 机制注册，Android 端由对应的 Kotlin 插件提供实现，
//! 桌面端仅保留统一接口，便于上层以一致方式调用。

pub mod contacts_plugin;
pub mod display_plugin;
pub mod media_plugin;
pub mod network_plugin;
pub mod share_plugin;
pub mod sms_plugin;
pub mod storage_plugin;
pub mod updater_plugin;
