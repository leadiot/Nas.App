//! 局域网服务发现与服务器地址切换。
//!
//! 扫描只做发现：枚举本地网段，并发请求服务端免鉴权身份接口，返回候选列表。
//! 切换只改会话里的 host：校验新地址的 server_id 与已绑定服务端一致后写回 info.json，
//! 令牌不跨主机重新申请（同一台服务端换 IP 时令牌仍有效）。

use crate::api;
use crate::error::{AppError, AppResult};
use crate::session::{self, TerminalInfo};
use crate::state::AppState;
use if_addrs::IfAddr;
use serde::Serialize;
use std::net::Ipv4Addr;
use std::time::Duration;
use tauri::State;

/// 探测超时。扫描面对大量不响应的内网 IP，必须短超时。
const PROBE_TIMEOUT: Duration = Duration::from_millis(500);
/// 并发探测上限，避免扫爆局域网。
const CONCURRENCY: usize = 64;
/// 网段掩码上限：小于该前缀（如 /8）的网段地址过多，跳过。
const MIN_PREFIX: u8 = 20;

fn subnet_scannable(prefix: u8) -> bool {
    prefix >= MIN_PREFIX
}

/// 扫描候选服务端。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredService {
    pub host: String,
    pub name: String,
    pub server_id: String,
    pub version: String,
    pub latency_ms: u64,
}

/// 本机 IPv4 网卡信息，供扫描对话框展示与排查。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIpv4 {
    pub ip: String,
    pub prefix: u8,
    /// 是否纳入本次扫描（前缀小于 MIN_PREFIX 的网段会跳过）。
    pub scanned: bool,
}

/// 切换结果。verify_warning 为存量客户端切换后未能验证令牌（地址已落盘）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSwitchResult {
    pub info: session::TerminalStatusView,
    pub verify_warning: bool,
}

/// 扫描局域网内 Nas.Net 服务端。port 为探测端口（默认 9999，由前端传入）。
#[tauri::command]
pub async fn lan_scan(port: u16) -> AppResult<Vec<DiscoveredService>> {
    let subnets = local_subnets();
    let mut targets = Vec::new();
    for (ip, prefix) in subnets {
        if !subnet_scannable(prefix) {
            continue;
        }
        for host_ip in subnet_hosts(ip, prefix) {
            let host = format!("{}:{}", host_ip, port);
            targets.push(host);
        }
    }

    let http = probe_client()?;
    let results = futures_unordered_map(targets, CONCURRENCY, |host| {
        let http = http.clone();
        async move {
            let start = std::time::Instant::now();
            let identity = api::identity(&http, &host).await?;
            if !api::protocol_supported(&identity) {
                return Err(AppError::Api("身份协议版本不兼容".to_string()));
            }
            let server_id = api::server_id_of(&identity);
            if server_id.is_empty() {
                return Err(AppError::Api("非 Nas.Net 服务端".to_string()));
            }
            let latency_ms = start.elapsed().as_millis() as u64;
            Ok::<DiscoveredService, AppError>(DiscoveredService {
                name: identity.name,
                server_id,
                version: identity.version,
                host,
                latency_ms,
            })
        }
    })
    .await;

    // 按 server_id 去重（同一服务端多网卡只保留最快），再按延迟升序。
    let mut best: std::collections::HashMap<String, DiscoveredService> = std::collections::HashMap::new();
    for item in results.into_iter().flatten() {
        match best.get(&item.server_id) {
            Some(existing) if existing.latency_ms <= item.latency_ms => {}
            _ => {
                best.insert(item.server_id.clone(), item);
            }
        }
    }
    let mut services: Vec<DiscoveredService> = best.into_values().collect();
    services.sort_by_key(|item| item.latency_ms);
    Ok(services)
}

/// 枚举本机非 loopback 的 IPv4 地址，供扫描对话框展示。
#[tauri::command]
pub fn local_ipv4_addresses() -> Vec<LocalIpv4> {
    let mut result: Vec<LocalIpv4> = local_subnets()
        .into_iter()
        .map(|(ip, prefix)| LocalIpv4 {
            ip: ip.to_string(),
            prefix,
            scanned: subnet_scannable(prefix),
        })
        .collect();
    result.sort_by(|a, b| {
        b.scanned
            .cmp(&a.scanned)
            .then_with(|| a.ip.cmp(&b.ip))
            .then_with(|| a.prefix.cmp(&b.prefix))
    });
    result.dedup_by(|a, b| a.ip == b.ip && a.prefix == b.prefix);
    result
}

/// 切换服务器地址。校验身份成功后只改 host，令牌保留。
#[tauri::command]
pub async fn server_switch_host(
    state: State<'_, AppState>,
    host: String,
) -> AppResult<ServerSwitchResult> {
    let host = api::bind_host(&host);
    let http = probe_client()?;

    // 先用新地址探测身份，校验通过才落盘。
    let identity = api::identity(&http, &host).await?;
    if !api::protocol_supported(&identity) {
        return Err(AppError::Api("目标服务端身份协议版本不兼容".to_string()));
    }
    let new_server_id = api::server_id_of(&identity);
    if new_server_id.is_empty() {
        return Err(AppError::Api("目标不是 Nas.Net 服务端".to_string()));
    }

    let current = session::load_cached(&state.data_dir)
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))?;

    let mut next = current.clone();
    let mut verify_warning = false;

    if !current.server_id.is_empty() {
        if current.server_id != new_server_id {
            return Err(AppError::ServerMismatch(
                "目标服务器与已绑定的服务端不同，请重新绑定".to_string(),
            ));
        }
        // 身份一致：只换 host，令牌保留。
        next.host = host;
    } else {
        // 存量客户端：无法比对，用新 host 尝试刷新，靠令牌验证是否同一台服务端。
        match api::refresh(&state.http, &current_with_host(&current, &host)).await {
            Ok(refreshed) => {
                next = refreshed;
                next.host = host;
            }
            Err(error) => {
                if matches!(error, AppError::Unauthorized(_)) {
                    return Err(error);
                }
                // 超时/5xx：无法验证，落盘 host 并保留令牌，前端提示。
                next.host = host;
                verify_warning = true;
            }
        }
    }

    next.save(&state.data_dir)?;
    Ok(ServerSwitchResult {
        info: session::TerminalStatusView::from(&next),
        verify_warning,
    })
}

/// 复制会话并把 host 换成新地址，用于存量客户端的 refresh 预检（不落盘）。
fn current_with_host(info: &TerminalInfo, host: &str) -> TerminalInfo {
    let mut next = info.clone();
    next.host = host.to_string();
    next
}

/// 构造短超时、不走系统代理的探测客户端。
fn probe_client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(PROBE_TIMEOUT)
        .no_proxy()
        .build()
        .map_err(|e| AppError::Http(format!("创建探测客户端失败: {e}")))
}

/// 枚举本机非 loopback 的 IPv4 网卡 (ip, 前缀长度)。
fn local_subnets() -> Vec<(Ipv4Addr, u8)> {
    let mut result = Vec::new();
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            if iface.is_loopback() {
                continue;
            }
            if let IfAddr::V4(v4) = iface.addr {
                result.push((v4.ip, netmask_prefix(v4.netmask)));
            }
        }
    }
    result
}

/// 由子网掩码算 CIDR 前缀长度。
fn netmask_prefix(mask: Ipv4Addr) -> u8 {
    u32::from(mask).count_ones() as u8
}

/// 生成一个网段内除网络号、广播号、自身之外的主机地址。
/// 仅在前缀 >= MIN_PREFIX 时调用，地址数量可控（/20 约 4094 个）。
fn subnet_hosts(network: Ipv4Addr, prefix: u8) -> Vec<Ipv4Addr> {
    let base = u32::from(network);
    let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
    let net = base & mask;
    let broadcast = net | !mask;
    (net + 1..broadcast)
        .filter(|&ip| ip != base)
        .map(Ipv4Addr::from)
        .collect()
}

/// 带并发上限的异步 map（保持输入顺序无所谓，调用方会再排序）。
async fn futures_unordered_map<T, F, Fut, R>(items: Vec<T>, limit: usize, f: F) -> Vec<R>
where
    T: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: std::future::Future<Output = R> + Send + 'static,
    R: Send + 'static,
{
    use std::sync::Arc;
    use tokio::sync::Semaphore;

    let semaphore = Arc::new(Semaphore::new(limit));
    let mut handles = Vec::new();
    for item in items {
        let permit = semaphore.clone().acquire_owned().await.expect("semaphore closed");
        let fut = f(item);
        handles.push(tokio::spawn(async move {
            let _permit = permit;
            fut.await
        }));
    }
    let mut results = Vec::new();
    for handle in handles {
        if let Ok(value) = handle.await {
            results.push(value);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ServerIdentity;

    #[test]
    fn netmask_prefix_common_values() {
        assert_eq!(netmask_prefix(Ipv4Addr::new(255, 255, 255, 0)), 24);
        assert_eq!(netmask_prefix(Ipv4Addr::new(255, 255, 0, 0)), 16);
        assert_eq!(netmask_prefix(Ipv4Addr::new(255, 255, 255, 240)), 28);
    }

    #[test]
    fn subnet_scannable_uses_min_prefix() {
        assert!(!subnet_scannable(16));
        assert!(subnet_scannable(20));
        assert!(subnet_scannable(24));
    }

    #[test]
    fn subnet_hosts_excludes_network_broadcast_and_self() {
        // /30 网络 192.168.1.8/30：可用 .9 .10（.11 是广播），去掉自身 .10 → 只剩 .9
        let hosts = subnet_hosts(Ipv4Addr::new(192, 168, 1, 10), 30);
        assert_eq!(hosts, vec![Ipv4Addr::new(192, 168, 1, 9)]);
    }

    #[test]
    fn subnet_hosts_24_excludes_network_broadcast_and_self() {
        // /24 共 254 个可用地址，去掉自身 .5 → 253
        let hosts = subnet_hosts(Ipv4Addr::new(10, 0, 0, 5), 24);
        assert_eq!(hosts.len(), 253);
        assert!(!hosts.contains(&Ipv4Addr::new(10, 0, 0, 0)));
        assert!(!hosts.contains(&Ipv4Addr::new(10, 0, 0, 5)));
        assert!(!hosts.contains(&Ipv4Addr::new(10, 0, 0, 255)));
    }

    #[test]
    fn identity_requires_server_id() {
        // server_id 为空的响应在命令层被丢弃；这里验证判空逻辑。
        let empty = ServerIdentity { server_id: "  ".into(), name: String::new(), version: String::new(), protocol: 0 };
        assert_eq!(api::server_id_of(&empty), "");
        let ok = ServerIdentity { server_id: "abc".into(), name: String::new(), version: String::new(), protocol: 1 };
        assert_eq!(api::server_id_of(&ok), "abc");
    }

    #[test]
    fn identity_accepts_snake_case_server_id() {
        // 服务端 IdentityResult 序列化为 snake_case。
        let raw = r#"{"server_id":"abc","name":"Nas.Net","version":"1","protocol":1}"#;
        let identity: ServerIdentity = serde_json::from_str(raw).unwrap();
        assert_eq!(api::server_id_of(&identity), "abc");
    }
}
