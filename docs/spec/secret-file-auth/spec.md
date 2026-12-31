# 私密空间文件读取鉴权实施方案

> 状态：T1–T6 已落地（待端到端真机 / 桌面联调）。选型：**签名短票（B）+ 旧路径立即拒绝私密文件**；单文件上限 **2 GB**。
> 涉及仓库：`Nas.Net`（服务端）、`Nas.App`（Tauri 2 客户端）。
> 相关既有规范：`docs/spec/p3-remote-file-ops/spec.md`、`docs/spec/file-sharing/spec.md`、`docs/spec/file-metadata/spec.md`。

## 1. 背景与问题

当前私密空间的安全边界只覆盖列表查询：

- `NasResSecretService.GetPagesAsync`（`Nas.Server/Res/Secret/NasResSecretService.cs:66`）是全服务端唯一调用 `IsTokenValid` 的位置，校验 `request.secret` 后分页返回 `NasResFileDvo`。
- `NasFileController` 类标了 `[AllowAnonymous]`（`Nas.Net/Controllers/NasFileController.cs:34`），而全局 `app.MapControllers().RequireAuthorization()`（`ScmStartup.cs:331`）被该特性覆盖，导致 `info/{id}`、`vf/{id}`、`vt/{id}`、`face/{id}`、`df/{id}` 全部无鉴权。只要拿到文件 id，即可绕过私密口令直接读取文件内容、缩略图或物理路径。
- 客户端 `remote_media_url`、`remote_download_url`、`remote_text`、`remote_open`、`remote_download_to_cache` 均直接拼 `/Api/Nas/Df/{id}`，不带私密凭据；`secret` 令牌仅在 `remote_list` 中以 URL query 传递。

因此需要在**不破坏公共文件读取链路**的前提下，为私密文件提供独立鉴权入口，并同时封住旧入口的私密访问。

## 2. 决策与范围

| 项 | 决策 |
|---|---|
| 凭据形态 | 服务端 HMAC-SHA256 签名短票，绑定 `userId + fileId + exp + nonce`，有效期 600 秒 |
| 旧路径 | `NasFileController` 的 `info` / `vf` / `vt` / `face` / `df` 立即拒绝私密文件（HTTP 401） |
| 兼容策略 | 不做配置开关过渡，服务端与 Nas.App 同批发布 |
| 登录态 | 签票与管理端点继承 `RequireAuthorization()` 与 Terminal 认证；`Vf/Df` 凭签名短票 `[AllowAnonymous]` 放行（WebView 图片/音视频直链不带 `Authorization` 头） |
| 非目标 | 端到端加密、同步引擎禁私密、相册服务端过滤、令牌与失败计数持久化（见 §9） |

认证层次：**Terminal 登录态（框架，仅签票与管理端点）→ 私密解锁令牌 `IsTokenValid` → 签发票据 → 票据验签与 `userId/fileId` 绑定（匿名读取时 `userId` 从验签通过的 payload 解析）→ 资源归属 `IsSecretPath` 且 `user_id` 一致**。

## 3. 票据设计

### 3.1 生成与校验

新增 `Com.Scm.Nas.Res.Secret.NasSecretFileTicket`，沿用 `NasAppShareHelper.IssueTicket/VerifyTicket` 的 HMAC-SHA256 与 `CryptographicOperations.FixedTimeEquals` 口径，但**使用独立 purpose 隔离密钥**，避免与分享票据互相冒用：

```csharp
private const string Purpose = "nas-secret-file-ticket-v1";
private const string DefaultSecret = "nas-secret-file-ticket-secret";

// key = UTF8(Purpose + ":" + (JwtConfig.Security ?? DefaultSecret) + ":" + ProcessNonce)
// payload = Base64Url($"{userId}|{fileId}|{expireMs}|{version}|{nonce}")
// ticket = payload + "." + Base64Url(HmacSha256(key, payload))
```

- `expireMs = TimeUtils.GetUnixTime() + 600_000L`（与 `NasResSecretService.TOKEN_EXPIRE_SECONDS = 600` 一致，且不超过解锁令牌剩余有效期）。
- 验签失败、格式异常、过期、`userId` 不匹配或 `fileId` 不匹配一律返回 `false`，不区分具体原因。
- `nonce` 用 `Guid.NewGuid().ToString("N")`，防止同毫秒内重复票。
- 不落库、不缓存；`ProcessNonce` 为进程启动随机盐，服务端重启后旧票据验签失败立即失效（与进程内解锁令牌口径一致）。
- `Verify(ticket, fileId, out userId)` 先验签再从 payload 解析 `userId`，供匿名读取端点使用；`Verify(ticket, userId, fileId)` 保留用于显式核对用户。

### 3.2 路径判定的唯一口径

全链路统一使用 `NasResSecretService.IsSecretPath(path)`（`Nas.Server/Res/Secret/NasResSecretService.cs:236`），并与 `NasAppShareHelper.IsSecretPath` 保持一致口径。建议将其中一处实现收敛为 `NasEnv.IsSecretPath`，两处转调，避免后续漂移。

**关键一致性要求**：签票与旧路径拒绝都必须以 `SyncResFileDao.path` 为准，因为 `vf/df/vt/info/face` 读取的是 `SyncResFileDao`；`NasResSecretService.GetPagesAsync` 查询的是 `NasResFileDao`。若签票只判 `NasResFileDao` 而读取判 `SyncResFileDao`，存在两表路径不同步导致绕过或误拒的风险。签票时直接查 `SyncResFileDao` 判定归属。

## 4. 服务端实施方案（Nas.Net）

### 4.1 新增 Controller：`NasResSecretFileController`

文件路径：`Nas.Net/Controllers/NasResSecretFileController.cs`。继承 `ApiController`，依赖注入 `ISqlSugarClient`、`EnvConfig`；签票与管理端点继承全局 Terminal 鉴权，仅 `Vf/{id}` / `Df/{id}` 标 `[AllowAnonymous]`。

路由（遵循项目动态 WebApi 规则，显式 `[HttpGet]` / `[HttpPost]` 标注，与 `NasShareController` 一致）：

#### `POST /Api/NasResSecretFile/Ticket` — 批量签发短票

请求体：

```json
{
  "secret": "<NasResSecret/Verify 或 Set 返回的 token>",
  "ids": [123456, 123457]
}
```

- `ids` 上限 50，去重后逐个处理；空数组返回空 map。
- 取当前登录 `userId`（`IJwtTokenHolder.GetToken()`）；`NasResSecretService.IsTokenValid(userId, secret)` 为假时返回 401（`401 私密空间未解锁，请重新输入口令！`，沿用现有业务异常文案，客户端 `isUnauthorized` 可识别）。
- 逐个查询 `SyncResFileDao`：`id in ids && row_status == Enabled && user_id == userId && NasResSecretService.IsSecretPath(path)`；命中者签票，未命中（公共文件、已删除、非本人）**静默跳过**，不签发也不报错，避免通过签票接口探测文件存在性。
- 响应：

```json
{ "code": 0, "data": { "tickets": { "123456": "<ticket>" }, "expire_in": 600 } }
```

#### `GET /Api/NasResSecretFile/Vf/{id}?ticket=<ticket>` — 私密预览

校验链（`[AllowAnonymous]`）：

1. `NasSecretFileTicket.Verify(ticket, id, out var userId)`：HMAC 验签 + `fileId` + 有效期 + 口令版本校验，从已验签 payload 解析 `userId`（不依赖 `Authorization` 头）；
2. 查 `SyncResFileDao`（`id == id && row_status == Enabled`），要求 `docDao.user_id == userId` 且 `NasResSecretService.IsSecretPath(docDao.path)`；
3. 查 `UserDao` 并 `_EnvConfig.GetNasPath(docDao.path, userDao.codes)` 得到物理路径，确认存在。

响应逻辑与 `NasFileController.ViewFileAsync`（`NasFileController.cs:109-157`）一致：文本/代码且 `<= MAX_CHUNK_SIZE` 时按 UTF-8 直接 `Content` 返回；其余按 MIME `PhysicalFile(..., enableRangeProcessing: true)` 并设 `Content-Disposition: inline`。

#### `GET /Api/NasResSecretFile/Df/{id}?ticket=<ticket>` — 私密下载

校验链同 `Vf/{id}`；响应逻辑与 `NasFileController.DownloadFileAsync`（`NasFileController.cs:443-472`）一致：`PhysicalFile(filePath, APPLICATION_OCTET_STREAM, docDao.name, enableRangeProcessing: true)`。

#### 统一响应头（三个动作全部设置）

```
Cache-Control: private, no-store
Referrer-Policy: no-referrer
X-Content-Type-Options: nosniff
```

防止浏览器、WebView 或中间代理缓存私密内容与票据。日志仅记录 `id`，**禁止记录 ticket、secret、文件名与物理路径**。

### 4.2 旧路径立即拒绝

在 `Nas.Net/Controllers/NasFileController.cs` 中抽取私有方法：

```csharp
private static bool IsSecretFile(SyncResFileDao docDao)
{
    return docDao != null && NasResSecretService.IsSecretPath(docDao.path);
}
```

并在以下 5 个动作查到 `docDao` 之后第一时间判拒绝（返回 `Unauthorized()`，401）：

| 动作 | 位置 | 备注 |
|---|---|---|
| `FileInfoAsync` (`info/{id}`) | `:57` | 阻断文件名与物理路径泄露 |
| `ViewFileAsync` (`vf/{id}`) | `:109` | 阻断预览与 Range 读取 |
| `ViewThumbAsync` (`vt/{id}`) | `:166` | **必须在生成缩略图前拒绝**，不能等回退 `ViewFileAsync` |
| `ViewFaceAsync` (`face/{id}`) | `:285` | 阻断人脸图读取 |
| `DownloadFileAsync` (`df/{id}`) | `:443` | 阻断下载与 Range 读取 |

`ViewThumbAsync` 在非图片分支转调 `ViewFileAsync(id)`，两处都判定，无副作用。`[AllowAnonymous]` 保留在 `NasFileController` 上，公共文件读取链路与分享落地页不受影响。

### 4.3 服务端测试

> 落地说明：`Nas.Net/Test` 是控制台工程、无 xunit / nunit 依赖，未引入单元测试框架；以 `dotnet build` 编译通过 + §7 / §10.5 验收清单在联调阶段逐项验证为准。以下为应覆盖的验收点：

- 同 `userId + fileId + 未过期` 的票验签通过；
- 篡改签名、篡改 payload、过期、`userId` 不匹配、`fileId` 不匹配均拒绝；
- 分享票据不能当私密票据使用（purpose 隔离）；
- `IsSecretPath` 对 `NasEnv.PathSecret` 本身、子路径、大小写差异、近似目录名（如 `Secretary`）的判定与既有 `api/photo.rs` 口径一致。

## 5. 客户端实施方案（Nas.App）

### 5.1 Rust API 层

`src-tauri/src/api/files.rs`：

- 新增 `SecretTicketReply { tickets: HashMap<String, String>, expire_in: i64 }`（`serde(default, rename_all = "camelCase")`）。
- 新增 `secret_ticket(http, info, secret: &str, ids: &[String]) -> AppResult<SecretTicketReply>`：`POST /Api/NasResSecretFile/Ticket`，body `{ secret, ids }`，带 `Authorization: Terminal ...` 头，复用 `post_json`。
- 新增 `secret_file_url(info, id: &str, ticket: &str, view: bool) -> String`：拼 `/Api/NasResSecretFile/{Vf|Df}/{id}?ticket={ticket}`（URL 编码 ticket）。
- 保留 `download_url` 供公共空间使用。

`src-tauri/src/commands/remote.rs`：

- 新增 `#[tauri::command] secret_ticket(state, secret: String, ids: Vec<String>) -> AppResult<api::SecretTicketReply>`。
- 以下命令增加可选参数 `ticket: Option<String>`；非空时把 `api::download_url(&info, id)` 替换为 `api::secret_file_url(&info, id, ticket, view)`，空时保持原行为：
  - `remote_media_url`（`view = true`）与 `remote_download_url`（`view = false`）：`:167`、`:178`
  - `remote_text`：`:188`
  - `save_remote_file`：`:256`
  - `remote_open`：`:337`
  - `remote_download_to_cache`：`:497`
- `fetch_cached_file`（`:310`）在私密场景（`ticket` 非空）**不得复用 `%TEMP%/nas-open` 中同名缓存文件**：缓存键追加票据前缀或对该场景强制重下；否则锁屏后旧明文文件仍会被命中。
- `lib.rs` 注册 `commands::secret_ticket`（`:402` 附近）。

### 5.2 JS API 层

`src/api/index.js`：

- 新增 `secretTicket(ids, secret)` → `invoke("secret_ticket", { ids, secret })`；
- `remoteMediaUrl(id, ticket = "")`、`remoteDownloadUrl(id, ticket = "")`、`remoteText(id, ticket = "")`、`remoteOpen(id, name, ticket = "")`、`remoteDownloadToCache(id, name, ticket = "")` 增加可选 `ticket` 参数并透传；
- `secretStatus` / `secretUnlock` 不变。

### 5.3 前端视图层

**桌面 `src/views/desktop/remote/SecretView.vue`**：

- 组件内维护 `const tickets = ref(new Map())`（id → ticket，仅内存）。
- `onUnlocked` 后清空；`lock()`（`:195`）清空 `token`、`tickets`、目录栈与 `selectedIds`，并关闭 `viewer` / 清空 `textContent`。
- `useFilePreview` 的 `resolveUrl` 改为：先 `ensureTicket(row.id)`，再 `remoteMediaUrl(row.id, ticket)`；`loadTextContent` 同理传 ticket；`openWithSystem` 调 `remoteOpen(id, name, ticket)`；`cacheKey` 注入含 ticket 的键，锁屏 / 重新解锁时调 `clearUrls()` 清空含旧票的媒体地址缓存。
- `ensureTicket(ids)`：过滤 `tickets` 缺失项，调 `secretTicket(ids, token.value)` 合并结果；无票时抛错并触发 `error.value`。

**移动 `src/views/mobile/remote/RemoteSpaceView.vue`**：

- `props.secret` 已有（`:46`），`space === "secret"` 时 `ensureUrl(row)`（`:288`）先用 `secretTicket([row.id], props.secret)` 取票，再 `remoteDownloadUrl(row.id, ticket)`。
- `mediaCacheKey(row)`（`:284`）在私密空间改为含票据的键（如 `df:{ticket}:{row.id}`），避免与公共空间 URL 混用；`lock()`（`SecretView.vue:87`）触发时通过 props/事件让 `RemoteSpaceView` 执行 `mediaUrls.clear()`。
- 文本预览：`openFilePreview` 传 `ticket`，由 `src/views/common/filePreview.js` 的 state / `openFilePreview` / `previewRequest` 增加 `ticket` 字段透传；`src/views/mobile/viewer/TextViewerView.vue:93` 改为 `remoteText(resId, current.ticket || "")`。

**其他调用点**：公共空间、设备空间、回收站、文档库、音乐、相册、搜索均不传 `ticket`，行为完全不变。

### 5.4 锁屏与过期

- 桌面与移动 `SecretView.vue` 依据 `secretUnlock` 返回的 `expire_in` 设置一次性定时器，到期自动调 `lock()`；401 触发 `onUnauthorized → lock()` 时一并清除定时器与内存缓存。
- 票据有效期 600 秒 ≤ 解锁令牌 600 秒，锁屏后即使 URL 残留也很快过期；配合 `no-store` 响应头，避免浏览器缓存命中。
- 遵循项目约定：改动视图后 `vite build` 不会发现未定义变量，必须在 `npm run tauri dev` 双端实测。

## 6. 兼容性与发布顺序

1. 服务端与 Nas.App 同批发布：新端点先上线（含 `Vf/Df` 凭票匿名放行），旧路径立即拒绝私密文件；若客户端先于服务端更新，WebView 图片直链仍会因缺少 `Authorization` 头收到 401。
2. 公共文件、分享落地页（`NasShareController`）、相册（客户端路径剔除私密）、文件级标签备注的服务端契约均不变。
3. 存量 Nas.Android 原生客户端若仍用 `/Api/Nas/Df/{id}` 读取私密文件，本次发布后会收到 401；按决策不做开关过渡，需同步升级或后续单独适配。

## 7. 验收清单

| # | 用例 | 期望 |
|---|---|---|
| 1 | 未解锁时 `POST /Ticket` | 401，不签发任何票 |
| 2 | 解锁后 `POST /Ticket` 传私密 id + 公共 id 混合 | 仅私密 id 返回票，公共 id 被跳过 |
| 3 | **不带 `Authorization` 头**、仅用票据访问 `Vf/{id}`、`Df/{id}` | 200，支持 Range，响应头含 `no-store`；桌面/移动图片查看器可正常显示 |
| 4 | 无票 / 过期票 / 篡改签名 / 伪造 `userId` / 换 `fileId` | 401 |
| 5 | 拿 A 用户的票访问 B 用户的私密文件 | 401 |
| 6 | 拿私密票访问公共文件、拿公共文件 id 调 `/Ticket` | 401 / 不签票 |
| 7 | 旧路径 `info` / `vf` / `vt` / `face` / `df` 传私密 id | 全部 401 |
| 8 | 旧路径传公共 id | 200，行为不变 |
| 9 | 分享链接访问公共文件 | 200，行为不变 |
| 10 | 桌面私密页预览图片/音频/文本、系统打开 | 全部走新端点成功 |
| 11 | 移动私密页预览图片/音频/文本、锁屏后重新解锁 | 成功；锁屏后旧 URL 不再可用 |
| 12 | 修改口令后旧解锁令牌请求 `/Ticket` | 401（`RemoveTokens` 生效） |
| 13 | `cargo check`、`cargo test --lib`、`npm run build`、双端 `tauri dev` | 全部通过 |

## 8. 任务拆解

1. **T1 服务端票据与端点**：`NasSecretFileTicket`、`NasResSecretFileController`、服务端单元测试。
2. **T2 服务端旧路径封堵**：`NasFileController` 五处 `IsSecretFile` 判定；统一 `IsSecretPath` 口径。
3. **T3 Rust 客户端**：`api/files.rs` 签票与 URL 构造、`commands/remote.rs` 六处命令透传、`lib.rs` 注册、缓存键修正。
4. **T4 前端**：`api/index.js`、桌面 `SecretView.vue`、移动 `RemoteSpaceView.vue` + `SecretView.vue`、`filePreview.js`、`TextViewerView.vue`、锁屏清理与定时锁定。
5. **T5 联调与文档**：双端真机/桌面实测、验收清单逐项打勾、同步 `CHANGELOG.md`「未发布」与 `AGENTS.md`。

## 9. 风险与后续加固

- **风险 A（进程内令牌）**：`_tokens` / `_fails` 仍为进程内静态字典，服务端重启会使解锁态失效（客户端 401 自动锁屏，安全上可接受），但多实例部署下口令失败计数不共享。**后续加固**：令牌与失败计数落库，绑定 `user_id + terminal_id`；按 `AGENTS.md` 要求同步递增 `NasDbHelper.VER` 并在 `nas-init.sql` / `nas-upgrade.sql` 各两份副本追加 `Ver:N` 块。
- **风险 B（系统应用打开）**：`remote_open` 落地 `%TEMP%/nas-open` 后交给系统应用，无法阻止系统应用自身缓存。在「私密不留本地数据」口径下，建议下一阶段禁用私密文件的系统打开与分享，或改为显式导出 + 锁屏清理。
- **风险 C（同步与相册）**：`remote_node = 6`（`/Secret/{name}`）仍可参与同步，相册与标签查询仍由客户端按路径段剔除。虽然文件读取通道已封住，但这两项属于「本地留存」与「元数据泄露」范畴，建议作为下一阶段独立任务处理。

## 10. 文件如何进入私密空间

> 落地顺序已确认：**P0 私密空间内手动上传 → P1 远端移入私密**。
> 未明确项按以下默认假设执行（如需调整请指出）：① 复用现有 `chunk/merge` 协议支持大文件断点续传；② 存量 `remote_node = 6` 私密同步节点随本批禁用，切断本地明文副本通道。

### 10.1 现状核查

| 通道 | 实际状态 |
|---|---|
| 远端移动 | `NasResFileService.MoveAsync`（`Nas.Server/Res/File/NasResFileService.cs:435`）物理移动代码全被注释（`:456-476`），`CopyAsync`（`:485`）直接 `return true`；客户端 `commands/remote.rs` 无 move 命令。**不可用** |
| 本地手动上传 | 服务端 `NasFileController` 的 `file` / `chunk` / `merge`（`:477`、`:525`、`:605`）只写 `GetTempPath` 临时区，是同步协议分块通道，无「上传到指定目录」接口；客户端无面向用户的上传入口。**不可用** |
| 同步引擎 | `SyncFolderEditor.vue:60` 新建只给设备/公共，但存量 `remote_node = 6`（`sync.rs:197` 的 `/Secret/{name}`）仍可后台自动上传本地目录到私密，**不经过私密口令且与「零本地留存」冲突** |

可复用基础：私密子目录内**新建文件夹已可用**（`useRemoteExplorer.js:128` 的 `canCreate`）；Tauri 文件选择插件 `tauri-plugin-dialog` 已在 `Cargo.toml:65` 与 `lib.rs:205` 注册；`api/transfer.rs` 已有 `upload_small` / `check_chunks` / `upload_chunk` / `merge_chunks`。

### 10.2 服务端入库一致性（落地核对结论）

`NasResFileDao`（`Nas.Dao/Res/NasResFileDao.cs:12`）与 `SyncResFileDao`（`Nas.Dao/Sync/SyncResFileDao.cs:13`）**都映射到同一张表 `nas_res_file`**，只是字段/行为封装不同：`NasResSecretService.GetPagesAsync` 用 `NasResFileDao` 查列表，`vf/df/vt/info/face` 用 `SyncResFileDao` 按 `id` 取 `path`。

因此**不存在双表不同步问题**：Commit 只需插入一条 `NasResFileDao` 记录（`PrepareCreate` 设置状态、`id` 由数据库生成），列表与新读取端点天然一致。唯一需要保证的是 `dir_id` 指向真实存在的私密目录行：私密根 `dir_id` 由 `GetRootDirId()` 按 `path == NasEnv.PathSecret` 取得，子目录的 `dir_id` 来自列表项；`Upload/Prepare` 与 `Upload/Commit` 均校验该 `dir_id` 所属行 `user_id == 当前用户 && type == Dir && IsSecretPath(path)`。

### 10.3 P0：私密空间内手动上传

#### 接口契约（均位于 `NasResSecretFileController`，继承 Terminal 鉴权）

**① `POST /Api/NasResSecretFile/Upload/Prepare`** — 校验与断点查询

```json
{ "secret": "<解锁令牌>", "dir_id": "12345", "name": "photo.jpg", "size": 1048576, "hash": "<64位sha256>" }
```

- 校验 `IsTokenValid(userId, secret)`；`dir_id` 查 `NasResFileDao` 要求 `user_id == userId && type == Dir && IsSecretPath(dir.path)`；
- 校验 `name`（去路径、非法字符、长度）、`size`、`hash`；同名活行冲突按 `overwrite` 决定；
- 复用 `check/{hash}` 的已传分片查询口径，返回 `{ "uploaded": ["000000.chunk", ...], "merged": false, "chunk_size": 4194304, "hash": "<hash>" }`；分片接口走私密专用入口（见下方「大文件处理细则」）。

**② 分片上传**：走 `NasResSecretFileController` 下的 `Upload/Check`、`Upload/Chunk`、`Upload/Merge`（要求 Terminal 鉴权 + `IsTokenValid`，临时区按 `{userId}/{hash}` 隔离），协议与现有 `NasFile/Chunk`、`Merge/{hash}` 一致，不复用匿名入口。

**③ `POST /Api/NasResSecretFile/Upload/Commit`** — 落盘与入库

```json
{ "secret": "<解锁令牌>", "dir_id": "12345", "name": "photo.jpg", "hash": "<64位sha256>", "size": 1048576, "overwrite": false }
```

服务端步骤：

1. Terminal 鉴权 + `IsTokenValid` + `dir_id` 私密归属校验（同 Prepare）；
2. `targetPath = NasUtils.CombinePath(dir.path, name)`，再次断言 `IsSecretPath(targetPath)`；
3. 从 `_EnvConfig.GetTempPath($"nas-secret-{userId}-{hash}.nas")` 移动到 `_EnvConfig.GetNasPath(targetPath, user.codes)`，目标已存在按 `overwrite` 处理；
4. 事务内写一条 `NasResFileDao`（`type = Doc`、`name`、`label`、`path`、`dir_id`、`kind`、`hash`、`size`、`user_id`，`PrepareCreate`；与 `SyncResFileDao` 同表），冲突时回滚事务并把物理文件移回临时区；
5. 返回 `{ "id": "<新文件id>", "name": "...", "path": "..." }`。

大文件直接走 Prepare → 分片 → Merge → Commit；小文件（≤ `MAX_CHUNK_SIZE`）可复用同一链路，避免维护两套入库逻辑。

#### 客户端改动

- `src-tauri/src/api/files.rs`：新增 `secret_upload_prepare` / `secret_upload_check` / `secret_upload_chunk` / `secret_upload_merge` / `secret_upload_commit`（POST JSON 或分片 multipart，带 Terminal 头与 `secret`）；复用 `sync/transfer.rs` 的 `sha256_file` 与 `Transfer` 并发许可模型，以及 `api/transfer.rs` 的 `read_segment` / 分片协议，但端点全部走私密专用入口。
- `src-tauri/src/commands/remote.rs`：新增 `secret_upload_files(state, secret, dir_id, paths: Vec<String>)`，逐文件计算 SHA256、准备、上传缺失分片、合并、提交；通过 Tauri channel 回传进度；**不落任何本地临时副本，不写 `%TEMP%/nas-open` 或 `cache_dir/share`**；`lib.rs` 注册。
- 前端 `src/api/index.js`：新增 `secretUploadFiles(secret, dirId, paths)`；桌面 `SecretView.vue` 与移动 `RemoteSpaceView.vue` 在 `space === "secret" && stack.length > 1` 时显示「上传」按钮，用 `@tauri-apps/plugin-dialog` 的 `open({ multiple: true })` 选文件后调用，完成后 `load()` 刷新。
- 同步侧：`SyncFolderEditor.vue` 移除存量私密节点兜底分支（`:313-316`），`commands/sync.rs` 对 `remote_node == 6` 拒绝执行同步；已有私密同步目录在设置页提示用户手动清理本地副本。

#### 大文件处理细则（T6 必须）

大文件统一走**整文件 SHA-256 → 分片并发上传 → 服务端合并校验 → Commit 入库**，客户端不落任何本地临时副本，支持断点续传与秒传。

**固定参数与约束**

| 项 | 取值 | 依据 |
|---|---|---|
| 单片上限 | `NasEnv.MAX_CHUNK_SIZE = 5 MB`（`Nas.Common/NasEnv.cs:59`） | `NasFileController.UploadChunkAsync:535` 与 `UploadSmallAsync:487` 硬校验 |
| 客户端分片大小 | `min(同步设置 chunk_size_mb × 1MB, 5MB)`，下限 256 KB | 默认 4 MB（`sync/model.rs:10`），但不能直接复用用户可调值（可能 > 5 MB） |
| 并发 | 复用 `Transfer` 信号量，默认 4，上限 16（`sync/transfer.rs:15`） | 峰值内存 = 单片 × 并发 ≈ 16–20 MB（默认），最坏 80 MB |
| 摘要计算 | `sha256_file` 64 KB buffer 流式（`sync/transfer.rs:92`） | 不整文件入内存；计算阶段 UI 显示「校验中」 |
| 请求超时 | 现有 HTTP client 300 s（`lib.rs:239`） | 单片 ≤ 5 MB 足够；单分片失败可按 3 次指数退避重试，不整文件重来 |
| 服务端磁盘峰值 | ≈ 2 × 文件大小（`{hash}/` 分片 + `{hash}.nas`） | Merge 成功后删分片目录，Commit 移走 `{hash}.nas` |

**完整流程**

1. `secret_upload_files` 先记录本地文件 `size + mtime`，流式算 SHA-256；期间可被取消。
2. `Upload/Prepare` 提交 `{ secret, dir_id, name, size, hash, chunk_size }`：校验令牌与目录归属，检查目标目录可用空间，返回 `uploaded` 分片列表、`merged: bool`（`{hash}.nas` 是否已存在）与 `chunk_size`（服务端确认值，客户端以返回值为准）。
3. 若 `merged == true` 且 `{hash}.nas` 摘要校验通过 → 跳过上传与合并直接 `Commit`（秒传 / 断点已合并）；否则按 `chunk_size` 切分 `0..total-1`，跳过 `uploaded` 中已有分片，用 `JoinSet` + `Transfer` 并发读取指定区间并上传，Tauri channel 回传「已传片数 / 总片数 / 字节数 / 速度」。
4. 全部成功后调用私密版 `Merge`，服务端按**数字序号**排序分片、检查 `0..total-1` 连续、逐片核对长度、合并后重算 SHA-256 必须等于 `hash`；不通过则清理并返回错误，不入库。
5. `Commit` 前复核本地文件 `size + mtime` 未变（防止读取期间被编辑导致 hash 与内容不符），再移入 `/Secret/...` 并事务双表写入。
6. 任一分片失败即 `abort_all()` 熔断，**保留服务端已传分片**以便下次续传；取消/锁屏同样立即中止任务并清空内存中的分片缓冲，但不清服务端分片（不含私密元数据，且按用户隔离）。

**必须同步修复的三个既有缺陷（否则大文件不可靠）**

1. **合并顺序错乱（阻断级）**：`NasFileController.UploadMergeAsync:622` 用 `Directory.GetFiles(...).OrderBy(a => a)` 按字符串字典序拼接，分片 ≥ 10 时 `10.chunk` 会排在 `2.chunk` 前，4 MB 分片下超过 40 MB 的文件必然损坏（同步上传同样受影响）。改为按文件名数字部分升序排序，并校验分片序号连续、长度正确、合并后 SHA-256 匹配；同时把分片命名统一补零（如 `000000.chunk`）以兼容旧逻辑。
2. **分片接口匿名且跨用户共用临时区**：`Check/Chunk/Merge` 在 `[AllowAnonymous]` 的 `NasFileController` 上，临时区仅以 `hash` 命名，任何知道 hash 的人都能枚举或污染上传分片。私密上传新增 `NasResSecretFileController` 下的 `Upload/Check`、`Upload/Chunk`、`Upload/Merge`，要求 Terminal 鉴权 + `IsTokenValid`，临时区按 `{userId}/{hash}` 隔离，并校验分片大小 ≤ 5 MB。
3. **合并后临时区状态未被续传感知**：Merge 删除分片目录后，再调 Check 会返回空导致整文件重传。Prepare 须同时检查 `{hash}.nas` 是否已合并完成，命中则直接 Commit。

**建议上限**：单文件默认限制 2 GB（可在设置页配置），Prepare 阶段校验服务端目标盘剩余空间 ≥ 2 × 文件大小；超限直接提示，避免传到末尾才失败。

### 10.4 P1：远端移入私密（后续阶段）

待 P0 Stable 后实施：

1. 先做实服务端 `NasResFileService.MoveAsync`：同盘物理移动 + 事务内同步更新 `NasResFileDao` 与 `SyncResFileDao` 的 `path` / `dir_id` / `label` / `modify_time`，目录移动级联重写子孙路径，并清理或迁移相册与缩略图索引中旧路径；完成后 `CopyAsync` 可按需补齐。
2. 新增 `POST /Api/NasResSecretFile/MoveIn`：入参 `{ secret, ids, dir_id }`，要求 Terminal 鉴权 + `IsTokenValid`；源 `ids` 的 `user_id` 必须一致且 `!IsSecretPath(src.path)`，目标 `dir_id` 必须 `IsSecretPath`；逐项校验通过后调用 `MoveAsync`，任一失败整批回滚。
3. 客户端公共/设备空间选中文件 →「移入私密」→ 弹出私密口令面板（复用 `SecretLockCard` / 移动 `SecretView` 的口令输入）→ 调 `MoveIn`；口令有效区间内可记住令牌，锁屏即清。
4. 与分享的冲突处理：被移入文件若已有分享记录，需在 `NasAppShareHelper.IsSecretPath` 校验下自动失效（现有 `ResolveFileAsync` 已拒绝私密路径，无需额外改动）。

### 10.5 新增验收用例

| # | 用例 | 期望 |
|---|---|---|
| 14 | 未解锁上传 / 目标 `dir_id` 非私密 / 非本人目录 | 401 或拒绝，不落盘 |
| 15 | 解密后上传小文件与大文件（分片） | 私密列表可见，新端点 `Vf/Df` 200，旧路径 401 |
| 16 | 上传同名文件（`overwrite=false` / `true`） | 分别报冲突 / 覆盖成功，不产生双活记录 |
| 17 | 上传中途失败或 Commit 异常 | 事务回滚，无孤儿数据库记录，临时文件可重试 |
| 18 | 上传后刷新相册与标签查询 | 不出现私密新文件 |
| 19 | 存量 `remote_node = 6` 同步任务 | 不再上传或下载私密文件，本地副本提示清理 |
| 20 | （P1）公共文件移入私密 | 物理文件与两表路径同步更新，旧 `vf/df` 401，新端点 200 |
| 21 | 上传 > 40 MB 文件（4 MB 分片、≥ 11 片） | 合并后 SHA-256 与源文件一致，新端点下载内容逐字节一致 |
| 22 | 上传中途断网 / 取消 / 锁屏后重新解锁续传 | 已传分片可复用，不整文件重传；锁屏立即中止且内存无残留 |
| 23 | 跨用户用同一 hash 探测私密分片接口 | 401；不同用户临时区隔离，无法枚举或污染他人分片 |
| 24 | 锁屏后重新解锁并打开同一张图片；服务端重启后携带重启前旧票请求 `Vf/Df` | 前者用新票 200；后者 401（`ProcessNonce` 变化） |

### 10.6 任务编号追加

- **T6（P0，已落地）**：服务端 `Upload/Prepare` + `Upload/Check` + `Upload/Chunk` + `Upload/Merge/{hash}` + `Upload/Commit`（2 GB 上限、`{userId}/{hash}` 隔离临时区、数字序合并 + 连续性/长度/SHA-256 校验、单表入库）+ 禁用 `remote_node = 6`；客户端 `secret_upload_files` 与双端上传入口。
- **T7（P1，待做）**：服务端 `MoveAsync` 做实 + `MoveIn` 接口；客户端「移入私密」入口与口令面板。

### 10.7 落地核对补充

- `NasResSecretFileController` 继承的 `ApiController` 已由框架 `DynamicWebApiConvention` 统一加 `/Api/[controller]` 前缀，动作特性只需写短路径（如 `[HttpPost("Ticket")]`、`[HttpPost("Upload/Prepare")]`），**不要重复写控制器名**。
- 路由前缀实际对应：`/Api/NasResSecretFile/{Ticket,Vf/{id},Df/{id},Upload/*}`；客户端 `api_url(&host, path)` 会自动补 `/Api`。
- 旧路径 `info/{id}` 返回 `Task<ScmFileDto>`，无法直接 `return Unauthorized()`，改为抛 `BusinessException("401 私密空间未解锁，请重新输入口令！")`；其余四处 `IActionResult` 返回真 HTTP 401。
- 已修复 `NasFileMergeHelper.MergeAsync` 的字典序拼接缺陷（公共 `NasFile/Merge/{hash}` 与私密 `Upload/Merge/{hash}` 共用），并增加分片连续性、单片 ≤ 5 MB、总大小与合并后 SHA-256 校验。
