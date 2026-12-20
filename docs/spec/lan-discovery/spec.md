# 局域网服务发现与服务器地址切换规格说明

## 背景

客户端绑定时要求填写 `host`（服务地址）、`codes`（12 位终端代码）、`pass`（16 位终端口令），三者缺一不可（`src/views/desktop/login/BindView.vue`）。`host` 的来源目前只有手填与扫码，而扫码内容同样是 `服务地址;设备码;设备密码`（`src/views/desktop/login/BindView.vue:104`）。

两个痛点：

1. 网络波动时客户端无法拿到服务地址，用户不知道该填什么 IP。
2. 服务端重启或网络环境变化后 IP 可能改变，已绑定客户端的所有请求都从 `info.json` 的 `host` 读取（`src-tauri/src/commands/app.rs:373`），地址失效后只能重新绑定、重输 codes/pass。

本阶段新增一项**可复用的服务器地址发现/切换能力**：客户端扫描局域网、通过服务端免鉴权身份接口确认目标，既能在绑定页回填地址，也能在已登录状态下热切换服务器地址。

参考文件：

- `src-tauri/src/api.rs:401`（`api_url` 拼接：`{scheme}://{authority}/Api{path}`，未写协议默认 http）
- `src-tauri/src/api/session.rs:68`（`/Terminal/Bind` 协议）
- `src-tauri/src/commands/app.rs:369`（`terminal_status` / `terminal_bind` / `terminal_logout`）
- `src-tauri/src/session.rs:56`（`TerminalInfo`，含 `host` 字段）
- `src-tauri/src/state.rs:16`（`AppState.http` 共享客户端）

## 范围

包含：

- 服务端身份接口契约（由 Nas.Net 仓库实现，本仓只消费）。
- `if-addrs` 依赖与本地网段枚举、并发 HTTP 探测。
- `lan_scan` 命令：扫描并返回候选服务端列表。
- `server_switch_host` 命令：校验身份后热切换 `info.json.host`。
- `TerminalInfo.server_id` 字段与存量兼容策略。
- 前端 `ServerScanDialog.vue` 组件，绑定页与设置/我的页共用。
- `session.js` 的 `switchServer` 动作与错误码语义。
- 三语文案、README 中英文同步。
- 单元测试与手工回归用例。

不包含：

- 服务端身份接口的实现（在 Scm.Net 仓库）。
- UDP 广播 / mDNS / 组播发现。
- 自动切换（检测到地址失效时自动扫描并切换），一期仅用户手动触发。
- 扫码内容格式变更、codes/pass 的自动获取。
- 公网 HTTPS 服务端的扫描（扫描固定走 http；HTTPS 仍靠手填 `https://`）。
- 客户端数据库表结构变更：客户端 `server_id` 存入 `info.json`，不进客户端数据库，**不递增客户端 `DB_VER`**。（服务端 `scm_server` 表在 Scm.Net 仓库实现，不在本仓范围。）

## 已确认决策

| 项 | 决策 |
| --- | --- |
| 发现方式 | 客户端枚举本地网段，并发 HTTP 探测服务端免鉴权身份接口 |
| 发现端口 | 扫描前可指定，默认 `9999` |
| 身份接口字段 | `server_id` + `name` + `version` + `protocol`，够用，不扩展 |
| serverId 存储 | 服务端（Scm.Net）单独建表存数据库；数据库路径可独立配置，不依赖 `data` 目录 |
| serverId 下发 | Bind / Refresh 的 `TokenResult` 均带 `server_id`，每次绑定/刷新即可写入或补齐；身份接口供扫描发现与切换前校验 |
| 平台 | 桌面与移动端都做 |
| 复用 | 扫描能力下沉为独立命令与组件，绑定页与"改服务器 IP"共用 |

## 服务端契约（Scm.Net 仓库实现）

Bind / Refresh 由 `Scm.Net/Scm.Core/Terminal/TerminalService.cs` 提供（动态 WebAPI 路由 `/Api/Terminal/*`），编译进 `Scm.Core.dll` 由 Nas.Net 引用；身份接口由 `Scm.Net/Scm.Net/Controllers/ServerController.cs` 提供（路由 `/Api/Server/Info`，GET）。两者共用同一 `ISqlSugarClient`（同一数据库），serverId 存 Scm.Net 一侧的 `scm_server` 表，读写统一走 `ServerUtils`。

### 身份接口

`GET /Api/Server/Info`（`ServerController.GetInfo`，`[AllowAnonymous]`），无需 `Authorization`，遵循统一信封 `{ code, message, data }`，成功码 `200`。`data`（即 `IdentityResult`，字段与客户端 `ServerIdentity` 一致，均为 snake_case）：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| server_id | String | 是 | 服务端稳定标识，重启后必须不变（取配置或数据库固定值，不得进程内随机生成） |
| name | String | 否 | 设备名，供扫描列表展示 |
| version | String | 否 | 服务端版本，供展示 |
| protocol | i32 | 否 | 身份协议版本，一期只接受 0（旧服务端隐式）或 1，更高版本视为不兼容并跳过 |

约束：

- 只返回标识类信息，**不得返回令牌、路径、用户数据**。
- 建议仅在内网监听网卡上开放；若服务端可配置绑定地址，避免公网暴露。
- `serverId` 是切换校验的核心凭据，稳定性优先。
- `serverId` 不是鉴权凭据，不得用于任何权限判定；令牌仍只靠 JWT。

### Bind / Refresh 响应携带 serverId

`TokenResult`（`Scm.Net/Scm.Core/Terminal/Dvo/TokenResult.cs`）新增 `server_id` 字符串字段，Bind 与 Refresh 成功时都从 `scm_server` 表读取并填入（统一走 `ServerUtils.GetServerDao`；`ServerController.GetInfo` 复用同一读取）。三处接口分工：

| 接口 | serverId 用途 |
| --- | --- |
| `GET /Api/Server/Info` | 扫描发现、切换前校验（免鉴权、落盘前判定） |
| `POST /Api/Terminal/Bind` | 绑定时直接写入 `info.json`，省一次额外身份接口调用 |
| `POST /Api/Terminal/Refresh` | 存量客户端补写 `serverId`，逐步收敛到有 serverId 状态 |

约束：

- Refresh 返回的 `serverId` 只用于**补写**，不用于切换校验；切换校验必须由身份端点在落盘前完成，避免 refresh 已覆盖令牌后再回滚。
- 读取失败时 `server_id` 留空，不阻断 Bind/Refresh 主流程（令牌业务逻辑与 serverId 解耦）。

### `serverId` 生成与存储（Scm.Net 仓库）

存**数据库单例表**，不存 data 目录下的文件。数据库的 `Sql.Text` 可独立配置，使用 MySQL/PostgreSQL 等外部数据库时数据不在 `data` 目录，因此比放在 `data` 下的文件更能抵御目录被清空或清理脚本误删；SQLite 默认路径 `data/nas.db` 仍受目录清空影响，需另行备份或改配置路径（属部署约定，非本功能范围）。

**表 `scm_server`**（单例）：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| id | INTEGER PK | `ScmEnv.DEFAULT_ID`（1000000000000000001） |
| server_id | varchar(32) | 32 位小写 hex（GUID 去横线），生成后不变 |
| row_status / create_time / create_user / update_time / update_user | INTEGER | 沿用 `ScmDataDao` 约定 |

**建表与读写**：

- `ScmServerDao`（`Scm.Dao/Adm/Server/`）不标记 `IsIgnore`，新库由 `ScmDbHelper` 的 CodeFirst 自动建表；老库在 `Scm.Net/init/sql/scm-upgrade.sql` 的 `Ver:13` 块 `CREATE TABLE`（`ScmDbHelper.VER` 12→13）。
- 表建在 Scm 侧而非 Nas 侧：Bind/Refresh 由 `Scm.Core.dll` 的 `TerminalService` 实现，身份接口 `ServerController` 也在 Scm.Net，共用同一 `ISqlSugarClient`（`ScmStartup.cs:531-538`）。
- 读写统一走 `Scm.Server/Utils/ServerUtils.GetServerDao`：按 `id = DEFAULT_ID` 查，查不到或 `server_id` 非 32 位 hex 时生成并回写，进程内缓存。Bind / Refresh / `ServerController.GetInfo` 都复用它，保证同一值。

**UUID 生成时机**：`ServerUtils.GetServerDao` 懒生成——首次调用时若行不存在或 `server_id` 非法，用 `Guid.NewGuid().ToByteArray()` 转 32 位 hex 写入。不放 SQL 是为跨数据库方言兼容（SQLite/MySQL/SQL Server 的 UUID 函数各异）。

**语义边界**：`serverId` 与数据库绑定，不与机器绑定。备份恢复 / 迁移数据库到新机器 → `serverId` 不变，客户端令牌仍有效；全新安装（新数据库）→ `serverId` 不同，客户端切换时识别为另一台服务端并提示重新绑定；存量服务端升级后首次调用生成 `serverId`，此时已绑定客户端的 `info.json` 中 `serverId` 为空，走本规格定义的"refresh 二次验证"存量分支。

## 客户端数据模型

### `ServerIdentity`（`src-tauri/src/api/discovery.rs`）

```rust
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerIdentity {
    pub server_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub protocol: i32,
}
```

`server_id` 为空即视为"不是 Nas.Net 服务端"，该候选丢弃。

### `DiscoveredService`（命令返回值）

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredService {
    pub host: String,       // ip:port
    pub name: String,
    pub server_id: String,
    pub version: String,
    pub latency_ms: u64,    // 探测延迟，用于排序
}
```

### `TerminalInfo.server_id`（`src-tauri/src/session.rs`）

- 新增 `pub server_id: String`，带 `#[serde(default)]`，旧 `info.json` 缺字段时为空串。
- `BindResult`（`src-tauri/src/api/session.rs`）新增 `server_id` 字段（带 `#[serde(default)]`，兼容旧服务端）；`from_bind` 直接用它填写 `info.server_id`，不再额外调身份端点。
- `api::refresh` 解析同一 `BindResult` 的 `server_id`：刷新成功后若 `info.server_id` 为空则补写并 `save()`，让存量客户端收敛到有 serverId 状态；非空时不覆盖（以绑定/切换时的为准）。
- `TerminalStatusView` 是否需要下发 `server_id` 由 UI 决定；一期不下发（非展示必需）。

## 扫描算法（`src-tauri/src/commands/discovery.rs`）

1. `if-addrs` 枚举网卡，收集非 loopback 的 IPv4 `(ip, netmask)`，按网段去重。
2. 掩码 `< /20` 的网段跳过（避免扫 B 类网段），并在结果中给出"网段过大已跳过"提示信息（复用前端 toast 或扫描结果备注，不新增错误码）。
3. 每个网段生成主机地址列表：排除网络号、广播号、本机 IP。
4. 每个候选构造 `host = "ip:{port}"`，GET 请求 `{scheme}://{host}/Api/Server/Info`（scheme 默认 http，复用 `api_url`）。
5. 使用**独立的短超时 client**（不复用 `state.http`）：`timeout = 500ms`、`.no_proxy()`（避免环境变量代理把内网请求带走）。
6. 并发上限 `64`（`buffer_unordered`），记录每个候选的 `latency_ms`。
7. 解析信封 + `ServerIdentity`，`server_id` 非空即命中；按 `server_id` 去重（同一服务端多网卡只保留最快），按 `latency_ms` 升序排序。
8. 返回 `Vec<DiscoveredService>`；一个都没命中时返回空列表（不是错误）。

命令签名：

```rust
#[tauri::command]
pub async fn lan_scan(port: u16) -> AppResult<Vec<DiscoveredService>>;
```

## 切换流程（`server_switch_host`）

```rust
/// 切换结果：info 为更新后的会话视图；verify_warning 表示存量客户端切换后
/// 因网络错误未能用 refresh 验证令牌（地址已落盘，令牌保留）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSwitchResult {
    pub info: TerminalStatusView,
    pub verify_warning: bool,
}

#[tauri::command]
pub async fn server_switch_host(
    state: tauri::State<'_, AppState>,
    host: String,
) -> AppResult<ServerSwitchResult>;
```

步骤：

1. `api::bind_host(&host)` 规范化地址。
2. 探测新 host 的身份端点，取 `server_id`；请求失败或为空 → 返回错误，**不落盘**。
3. 读取当前 `info`；未绑定 → 返回错误。
4. 按 `info.server_id` 分支：

| 存量 server_id | 与新 server_id 关系 | 处理 |
| --- | --- | --- |
| 非空 | 相同 | 只改 `host`，令牌保留，不额外 refresh（serverId 即为身份凭据）。补写 `server_id` 后 `save()` |
| 非空 | 不同 | 返回语义错误 `serverMismatch`，**不落盘**；前端提示并转绑定页、预填新 host |
| 空（存量客户端） | 无法比对 | 以新 host 副本调用 `refresh` 验证令牌：成功 → `save()` 并补写 `server_id`、`verify_warning=false`；`401` → 不落盘、返回 `unauthorized`，前端转绑定页；超时/5xx → 落盘 host、保留令牌、`verify_warning=true`，前端提示"地址已更新但未能验证，若凭证失效请重新绑定" |

5. 返回 `ServerSwitchResult`，前端同步 `session.info = result.info`。

其他约束：

- 所有请求都从 `load_cached` 即时读 host，切换后下一拍即走新地址；切换窗口内可能有在途请求打到旧地址，由现有重试机制兜底，**一期不主动暂停同步调度**。
- 不重新拉取 folder config：同一台服务端 IP 变化不改变目录配置。
- 错误码 `serverMismatch` 沿用 `src-tauri/src/error.rs` 现有约定新增语义；前端 `errorCode()` 据此分支。

## 前端

### API 封装（`src/api/index.js`）

```js
export function lanScan(port = 9999) {
  return invoke("lan_scan", { port });
}

export function serverSwitchHost(host) {
  return invoke("server_switch_host", { host });
}
```

### `ServerScanDialog.vue`（`src/components/`）

统一扫描交互组件，三个场景复用：

- 端口输入（默认 `9999`）+ "扫描"按钮 + 候选列表（设备名 / 地址 / 版本）+ 空态与扫描中态。
- `v-model:open` 控制显隐，`@select` 抛出选中的 `host`。
- 遵守项目约定：`ScDialog` 承载弹层、按钮用 `ScButton`、图标用 `ScIcon`、文案走 `$t`、关闭语义由 `ScDialog` 内聚（页面不重复注册 `useBackHandler`）。
- 不自动绑定/切换，必须用户点选。

扫描入口：

1. 桌面与移动 `BindView.vue`：扫描按钮 → 选中后写 `form.host`。
2. 移动 `ProfilesView.vue`：终端分组列表项 → 打开扫描 → 选中后调 `session.switchServer(host)`。
3. 桌面 `ServerAddressDialog.vue` 内嵌的扫描按钮（见下）。

### `ServerAddressDialog.vue`（`src/components/`，桌面专用）

桌面设置页的"修改服务器地址"对话框，两种录入方式：

- 直接填写地址（含端口）；
- 点扫描按钮内嵌 `ServerScanDialog`，选中结果回填输入框。

`v-model:open` + `host` prop（当前地址）+ `@confirm(host)` 抛出地址；校验非空后由调用方执行 `session.switchServer`。与 `ServerScanDialog` 嵌套时返回键由 `useBackHandler` 栈管理，最上层扫描先关。

桌面 `SettingsView.vue`：服务地址行的内容后加一个 Icon button（`ScButton icon` + `ScIcon name="edit"`，`title`/`aria-label` 为"修改服务器地址"），点击打开 `ServerAddressDialog`；不再单独占一行。移动 `ProfilesView.vue` 保持扫描列表入口不变。

### `session.js`

新增 `switchServer(host)`，与 `bind` / `logout` 并列：调用 `serverSwitchHost`，成功后 `session.info = result.info`，`result.verifyWarning` 为真时用 `toast` 提示"地址已更新但未能验证"；失败由调用方按 `errorCode` 分支（`serverMismatch` / `unauthorized` 转绑定页并预填 host）。

## 平台与权限

- Android：`INTERNET` 权限已具备（`src-tauri/gen/android/app/src/main/AndroidManifest.xml:3`），无需新增权限；扫描走 Rust 原生 socket 的明文 HTTP，不受 WebView cleartext 限制；TCP 单播探测不需要组播锁。
- 需确认 Tauri capabilities 是否约束出站网络：扫描与切换均为 Rust 命令内的原生请求，不经过 WebView 插件，无需新增 capability。

## 安全

- 身份接口免鉴权，只返回标识，不含敏感数据。
- 扫描结果必须用户确认，不自动应用。
- 并发上限 + 短超时，避免打爆局域网。
- `serverId` 比对防钓鱼；存量客户端用 `refresh` 二次验证，`401` 明确拒绝。
- 不解析/执行身份接口返回的 URL 或脚本，仅按字段取值。

## 文案（三语）

在 `src/i18n/messages/common/{zh-CN,zh-TW,en}.js` 的扁平 key 中新增 `server.*` 命名空间，至少覆盖：

`server.scan`、`server.scanTitle`、`server.scanHint`、`server.port`、`server.portPlaceholder`、`server.scanning`、`server.scanEmpty`、`server.scanningHint`、`server.select`、`server.switch`、`server.switching`、`server.switchSuccess`、`server.switchDifferent`、`server.switchInvalid`、`server.switchVerifyFailed`、`server.currentServer`、`server.scanError`、`server.switchError`、`server.skipLargeSubnet`。

新增 key 必须同时补齐三份，不得遗漏。

## 文档

`README.md` 与 `README.en.md` 同步：绑定说明补"局域网扫描发现服务地址"，功能列表补"已登录状态下修改服务器地址（桌面与移动端）"。两份内容一一对应。

## 测试

### 单元测试（`cargo test --lib`）

- CIDR 枚举：给定 IP + 掩码生成正确主机列表，排除网络号/广播号/自身 IP。
- 掩码过滤：`/24` 正常，`/8` 跳过。
- `server_id` 比对决策：一致 / 不一致 / 空 三条分支。
- host 规范化：端口、scheme、结尾斜杠。
- `ServerIdentity` 解析：合法 `server_id` / 缺字段 / 非法 JSON。
- 扫描结果去重与排序：同 `serverId` 保留最快、按 `latency_ms` 升序。

### 手工回归（`npm run tauri dev`，桌面与 Android 各一轮）

- 绑定页扫描 → 回填 host → 正常绑定。
- 设置/我的页扫描 → 切换 → 同一服务端换 IP，令牌保留、无需重输 codes/pass。
- 切到另一台服务端 → 拒绝并转绑定页、预填新 host。
- 存量客户端（无 `serverId`）切换 → `refresh` 成功保留 / `401` 回滚转绑定 / 超时落盘并提示。
- 无服务端在线时扫描 → 空列表 + 提示。
- 扫描端口非默认值、`https://` 手填、结尾斜杠等边界输入。

## 实施步骤

1. 服务端（Scm.Net 仓库）实现 `scm_server` 表（新库 CodeFirst / 老库 Ver:13 迁移）、`ServerUtils.GetServerDao` 懒生成 serverId、`GET /Api/Server/Info` 身份接口（`ServerController`）、`TokenResult.server_id` 字段与 Bind/Refresh 填充，重新编译替换 `Nas.Net/Libs/net11.0/` 下的 `Scm.Core.dll` 与 `Scm.Dao.dll`（DAO 与 DbHelper 在 Scm.Dao 项目），并确认 Nas.Net 能编译。
2. `Cargo.toml` 加 `if-addrs`；新增 `api/discovery.rs` 与 `commands/discovery.rs`；`lib.rs` 注册命令。
3. `BindResult` 加 `server_id`（`#[serde(default)]`）；`TerminalInfo.server_id` 由 `from_bind` 写入、`api::refresh` 补写；`error.rs` 加 `serverMismatch`。
4. `api/index.js` 封装；`session.js` 加 `switchServer`。
5. `ServerScanDialog.vue` + `ServerAddressDialog.vue` + 两个 `BindView` + 桌面设置页（服务地址行 Icon button）+ 移动我的页。
6. 三语文案 + README 中英文。
7. 按上节测试清单验证。

## 提交前检查

1. `npm run build` 通过。
2. `cd src-tauri && cargo check` 无新增告警。
3. `cargo test --lib` 通过（新增用例）。
4. `npm run tauri dev` 桌面与 Android 各做一次手工回归（涉及 Rust 命令，必须重启 dev）。
