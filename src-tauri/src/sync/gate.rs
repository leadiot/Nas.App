//! 同步闸门：统一判定「当前能不能发请求」。
//!
//! 两个输入：网络可用性（移动端后续由原生插件写入，桌面端恒为可用）、
//! 连续网络失败后的退避窗口。退避计数全局共享：断网时所有目录共用一条
//! 退避曲线，不会各退各的导致状态闪烁与重复请求。

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::time::{Duration, Instant};
use serde::Serialize;
use tokio::sync::Notify;

/// 连续网络失败的基础退避与上限。
const BACKOFF_BASE_SECS: u64 = 2;
const BACKOFF_MAX_SECS: u64 = 120;
/// 闸门关闭时单次最长等待：原生状态回调丢失时也能按切片自行醒来重判。
const WAIT_SLICE: Duration = Duration::from_secs(5);

/// 网络状态；`Metered` 与 `wifi_only` 配合，供后续「仅 WiFi 同步」使用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetState {
    Offline = 0,
    Metered = 1,
    Unmetered = 2,
}

impl NetState {
    fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Offline,
            1 => Self::Metered,
            _ => Self::Unmetered,
        }
    }
}

/// 闸门快照，供前端展示「同步为何暂停」。`reason` 取值：
/// `offline`（断网）/ `metered`（仅 WiFi 下走计费网络）/ `degraded`（连续失败退避）/ 空串（正常）。
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GateSnapshot {
    pub online: bool,
    pub metered: bool,
    pub wifi_only: bool,
    pub blocked: bool,
    pub reason: &'static str,
}

/// 同步闸门，进程内单例，挂在同步引擎的 `Inner` 上。
pub struct SyncGate {
    start: Instant,
    net: AtomicU8,
    wifi_only: AtomicBool,
    /// 连续网络失败次数，成功一次归零。
    failures: AtomicU32,
    /// 退避到期时刻（相对 `start` 的毫秒），0 表示立即可用。
    resume_at: AtomicU64,
    /// 闸门状态变化时唤醒等待中的目录循环。
    notify: Notify,
}

impl Default for SyncGate {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncGate {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            net: AtomicU8::new(NetState::Unmetered as u8),
            wifi_only: AtomicBool::new(false),
            failures: AtomicU32::new(0),
            resume_at: AtomicU64::new(0),
            notify: Notify::new(),
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// 距离退避到期还剩多久。
    fn remaining(&self) -> Duration {
        Duration::from_millis(self.resume_at.load(Ordering::Relaxed).saturating_sub(self.elapsed_ms()))
    }

    /// 更新网络状态；变化时唤醒所有等待中的目录循环。
    /// 移动端接入原生网络状态（后续「仅 WiFi 同步」）后由插件回调调用。
    #[allow(dead_code)]
    pub fn set_net(&self, state: NetState) {
        if self.net.swap(state as u8, Ordering::Relaxed) != state as u8 {
            self.notify.notify_waiters();
        }
    }

    pub fn net(&self) -> NetState {
        NetState::from_u8(self.net.load(Ordering::Relaxed))
    }

    /// 开关「仅 WiFi 同步」，改完立即生效；第 3 步由配置项驱动。
    #[allow(dead_code)]
    pub fn set_wifi_only(&self, enabled: bool) {
        if self.wifi_only.swap(enabled, Ordering::Relaxed) != enabled {
            self.notify.notify_waiters();
        }
    }

    pub fn wifi_only(&self) -> bool {
        self.wifi_only.load(Ordering::Relaxed)
    }

    /// 网络本身是否允许同步：离线，或「仅 WiFi」下走的是计费网络时为否。
    fn network_ready(&self) -> bool {
        match self.net() {
            NetState::Offline => false,
            NetState::Metered => !self.wifi_only(),
            NetState::Unmetered => true,
        }
    }

    /// 是否允许发请求：网络可用且不在失败退避窗口内。
    pub fn should_run(&self) -> bool {
        self.network_ready() && self.remaining().is_zero()
    }

    /// 生成供前端展示的快照；断网优先于退避，避免退避文案掩盖真正的网络原因。
    pub fn snapshot(&self) -> GateSnapshot {
        let net = self.net();
        let online = matches!(net, NetState::Metered | NetState::Unmetered);
        let metered = matches!(net, NetState::Metered);
        let wifi_only = self.wifi_only();
        let (blocked, reason) = if matches!(net, NetState::Offline) {
            (true, "offline")
        } else if metered && wifi_only {
            (true, "metered")
        } else if !self.remaining().is_zero() {
            (true, "degraded")
        } else {
            (false, "")
        };
        GateSnapshot { online, metered, wifi_only, blocked, reason }
    }

    /// 记录一次网络类失败：推进全局退避，返回本次应等待的时长。
    pub fn record_failure(&self) -> Duration {
        let failures = self.failures.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        let delay = backoff_duration(failures);
        self.resume_at
            .store(self.elapsed_ms() + delay.as_millis() as u64, Ordering::Relaxed);
        delay
    }

    /// 记录一次成功；返回是否从网络故障中恢复（用于触发判死日志重新排队）。
    pub fn record_success(&self) -> bool {
        // 退避窗口内完成的成功多半来自并发目录的旧请求，不急着清零。
        if !self.remaining().is_zero() {
            return false;
        }
        self.failures.swap(0, Ordering::Relaxed) > 0
    }

    /// 闸门关闭期间的等待：状态变化立即唤醒，否则最多等一个切片后重新判定。
    pub async fn wait_ready(&self) {
        let wait = match self.remaining() {
            remaining if remaining.is_zero() => WAIT_SLICE,
            remaining => remaining.min(WAIT_SLICE),
        };
        tokio::select! {
            _ = self.notify.notified() => {}
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

/// 退避曲线：2s、4s、8s、16s、32s、64s，封顶 120s。
fn backoff_duration(failures: u32) -> Duration {
    let step = failures.saturating_sub(1).min(6);
    Duration::from_secs((BACKOFF_BASE_SECS << step).min(BACKOFF_MAX_SECS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff_duration(1), Duration::from_secs(2));
        assert_eq!(backoff_duration(3), Duration::from_secs(8));
        assert_eq!(backoff_duration(99), Duration::from_secs(120));
    }

    #[test]
    fn wifi_only_blocks_metered_network() {
        let gate = SyncGate::new();
        gate.set_net(NetState::Metered);
        assert!(gate.should_run());

        gate.set_wifi_only(true);
        assert!(!gate.should_run());

        gate.set_net(NetState::Offline);
        assert!(!gate.should_run());

        gate.set_net(NetState::Unmetered);
        assert!(gate.should_run());
    }

    #[test]
    fn failure_opens_backoff_and_success_resets() {
        let gate = SyncGate::new();
        assert!(!gate.record_success());

        assert_eq!(gate.record_failure(), Duration::from_secs(2));
        assert!(!gate.should_run());
        // 退避窗口内的成功不清零，避免并发目录的旧请求把退避打散。
        assert!(!gate.record_success());
        // 连续失败按曲线放大。
        assert_eq!(gate.record_failure(), Duration::from_secs(4));
    }
}
