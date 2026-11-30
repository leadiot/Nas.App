/// 平台差异封装，保证绑定与系统信息采集在三大平台行为一致。

/// 与原客户端 `ScmClientTypeEnum` 对齐的客户端类型。
pub const CLIENT_TYPE_WINDOWS: i32 = 20;
pub const CLIENT_TYPE_LINUX: i32 = 30;
pub const CLIENT_TYPE_MACOS: i32 = 40;
pub const CLIENT_TYPE_ANDROID: i32 = 50;
pub const CLIENT_TYPE_OTHER: i32 = 90;

pub fn client_type() -> i32 {
    if cfg!(target_os = "windows") {
        CLIENT_TYPE_WINDOWS
    } else if cfg!(target_os = "linux") {
        CLIENT_TYPE_LINUX
    } else if cfg!(target_os = "macos") {
        CLIENT_TYPE_MACOS
    } else if cfg!(target_os = "android") {
        CLIENT_TYPE_ANDROID
    } else {
        CLIENT_TYPE_OTHER
    }
}

/// 第一块网卡 MAC 地址，取不到时返回空字符串。
///
/// 仅在设备绑定（POST /Terminal/Bind）时使用；进程内只读取一次并缓存结果，
/// 后续绑定重试直接复用，避免反复读取网卡信息触发应用市场的隐私合规检测。
pub fn mac_address() -> String {
    static MAC: std::sync::OnceLock<String> = std::sync::OnceLock::new();

    MAC.get_or_init(|| {
        mac_address::get_mac_address()
            .ok()
            .flatten()
            .map(|mac| mac.to_string())
            .unwrap_or_default()
    })
    .clone()
}

/// 设备名称，优先取系统环境变量。
pub fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Nas.App".to_string())
}

/// 操作系统描述，用于服务端展示。
pub fn os_info() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}
