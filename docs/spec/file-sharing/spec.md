# 文件分享功能规格

> 状态：已实现（双端代码落地，待服务端联调验收）
> 日期：2026-12-25
> 范围：Nas.App（Tauri 2 + Rust + Vue 3）与 Nas.Net 服务端最小增量；一期仅局域网、仅单个远端文件

## 1. 已确认决策

| 项 | 结论 |
| --- | --- |
| 技术路线 | 方案 A：服务端新增分享接口，客户端对接；不做客户端内置 HTTP 服务的过渡实现 |
| 网络范围 | 一期仅局域网可访问，外网后期通过替换服务端「分享基地址」扩展，客户端零改动 |
| 分享对象 | 仅单个远端文件（`type = 20`），不含目录、不含本地文件 |
| 管理入口 | 需要「我的分享」页，支持查看、复制、撤销 |
| 私密空间 | 不做分享，客户端无入口 + 服务端兜底拒绝 |
| 限制语义 | 可设置「可访问次数」与「有效期限」；次数按**访问链接**计，不按成功下载计 |
| 计数机制 | 打开分享链接（落地页）原子扣 1 次并签发短期访问票据；同一次打开内的图片预览、下载及 Range 分片凭票据放行，不重复扣减 |

服务端源码位于 `D:\workspace\Git\Nas.Net`（SqlSugar + `DynamicWebApiConvention`；`D:\workspace\Scm\Scm.Com` 下同名目录是旧副本，勿参照）。当前全库无 `NasShare` 业务实现，仅共享枚举 `Nas.Common/NasOptEnums.cs` 中存在 `23 分享 / 24 解除分享`（见 `docs/spec/p5-sync-log/spec.md`），本功能不依赖该枚举。

服务端是 **ASP.NET Core + Vue SPA 同端口托管**，但不影响分享链接落地，理由见 2.7。

## 2. 服务端契约（Nas.Net）

### 2.1 数据模型

新增 `NasAppShareDao` / `nas_app_share` 表（从属 App 模块：`Nas.Dao/App`、`Nas.Dto/App`、`Nas.Server/App/Share`，命名空间 `Com.Scm.Nas.App`），客户端**不新增本地表、不递增 `DB_VER`**（分享状态全在服务端）。服务端 `NasDbHelper.VER` 升至 17，`nas-upgrade.sql` 追加 Ver:15 建表与索引脚本（`IDX_nas_app_share_token` 唯一索引、`IDX_nas_app_share_user_id`）及 Ver:17 增加 `note` 列（Ver:16 已被占用且无对应 DML，故跳过），新库由 `CreateTable` + 升级脚本共用同一表结构。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | long | 雪花主键，序列化为字符串 |
| `user_id` | long | 创建人，列表按此过滤 |
| `res_id` | long | 远端文件编号（`nas_res_file.id`），按 id 引用，不做内容快照 |
| `token` | string | ≥128 bit CSPRNG 生成的 URL-safe 随机串，唯一索引 |
| `max_uses` | int | 最大访问次数，0 表示不限 |
| `visit_count` | int | 已访问次数，受 `max_uses` 约束 |
| `download_count` | int | 下载次数，仅统计不参与限制 |
| `expire_time` | long | 毫秒时间戳，0 表示永久；以服务端时钟为准 |
| `note` | string | 选填分享说明，最多 200 字，展示给被分享人 |
| `create_time` | long | 毫秒时间戳 |
| `row_status` | int | 正常 / 撤销（软删，沿用服务端现有枚举） |

响应字段沿用项目协议约定：**Long 一律字符串**、**时间一律毫秒时间戳**、**布尔用 `ScmBoolEnum`（0/1/2）**、统一信封 `{ code, message, data }` 且成功码 `200`。

### 2.2 接口清单

服务端分**两个载体**，不能全部塞进 `NasAppShareService`（理由见 2.7）：

- `Nas.Server/App/Share` 新增 `NasAppShareService : ApiService`：遵循 `DynamicWebApiConvention` 约定，去掉 `Service` 后缀、按方法名去 `Async` 与动词前缀自动映射 `/Api/NasAppShare/...`，**三个方法均不加方法级 `[HttpGet]`/`[HttpPost]` 属性路由**（否则约定路由 `NormalizeSelectorRoutes` 会与属性模板拼接出 `/Pages/Pages` 等重复路径）。其中 `AddAsync`/`UpdateAsync` 动作名恰为动词关键字，约定路由省略动作段，统一为 `/Api/NasAppShare`，以 HTTP 方法（POST/PUT）区分。
- `Nas.Net/Controllers` 新增 `NasShareController : ApiController`：真实 Controller，承载匿名落地页与文件流，类级 `[AllowAnonymous]` + 动作级 `[NoJsonResult]`。

| 载体 | 动作 | 路由 | 鉴权 | 入参 | 返回 |
| --- | --- | --- | --- | --- | --- |
| `NasAppShareService` | `AddAsync` | `POST /Api/NasAppShare` | 终端 `Authorization` | `{ res_id, max_uses, expire_time, note }` | `{ id, token, url }` |
| `NasAppShareService` | `GetPagesAsync` | `GET /Api/NasAppShare/Pages?page&limit` | 终端 `Authorization` | 当前用户过滤 | `{ items, total_items, total_pages }`，每项含 `id, res_id, file_name, note, url, max_uses, visit_count, download_count, expire_time, create_time, row_status, state` |
| `NasAppShareService` | `RevokeAsync` | `POST /Api/NasAppShare/Revoke` | 终端 `Authorization` | `{ ids: [...] }` | `true` |

请求体与响应 `data` 字段均遵循 `docs/spec/api-snake-case-contract.md`：`NewtonJsonSetup` 未启用 camelCase ↔ 下划线映射，请求 DTO 属性名必须为 snake_case（`res_id`、`max_uses`、`expire_time`、`ids`），客户端 Rust 的 `ShareCreateBody` / `ShareRevokeBody` 原样发送下划线键；`AddAsync` 对 `res_id <= 0` 直接报错，避免字段漂移导致静默绑定为 0。
| `NasShareController` | `View` | `GET /Api/NasShare/View/{token}` | `[AllowAnonymous]` | token | 从 HTML 模板渲染轻量落地页（文件名、大小、分享说明、预览/下载按钮、失效提示），**不经过 Vue SPA** |
| `NasShareController` | `Df` | `GET /Api/NasShare/Df/{token}`（可带 `?download=true`，兼容 `1`） | `[AllowAnonymous]` | token + 票据 | `PhysicalFile(..., enableRangeProcessing: true)` 流式返回 |

`NasAppShareService` 去掉 `Service` 后缀后 ControllerName 为 `NasAppShare`（`/Api/NasAppShare`），`NasShareController` 的 ControllerName 为 `NasShare`（`/Api/NasShare`），两者前缀不同、不会撞路由；都避开 `wwwroot` 静态目录，保证 `UseStaticFiles()` 不抢先命中。落地页里的预览、下载按钮分别指向 `/Api/NasShare/Df/{token}` 与 `/Api/NasShare/Df/{token}?download=true`。

`state` 为服务端计算出的展示状态：`1 有效 / 2 已过期 / 3 次数用尽 / 4 已撤销 / 5 文件已失效`，客户端只做映射展示，不自行推算。

**DAO 不冗余 `file_name` 与 `state` 列**：`state` 依赖时间、访问次数、`row_status` 及文件当前是否存活，属派生值，落库必然需要同步任务或重算，反而产生双写来源；`file_name` 按「`res_id` 实时引用、展示当前文件名」的决策读取 `nas_res_file`，列表页按 `resIds` 一次批量查询（无 N+1），落地页本就需要解析文件路径与大小。两者只出现在响应 DTO `NasAppShareDto` 中。若后续改为「分享时文件名快照」，再单独加 `file_name` 一列即可（不改 `state`）。

**落地页 HTML 由运行时模板渲染**：模板源文件为 `Nas.Net/data/share/view.html` 与 `invalid.html`；`NasAppShareTemplate` 按系统配置的 `Env.dataDir`（`$dataDir/share/*.html`，经 `EnvConfig.GetDataPath("share")` 解析）读取并缓存（按文件修改时间自动热加载），以单次正则替换 `{{SHARE:KEY}}` 占位符注入已完成 HTML 编码的值，模板缺失时记录错误并回退到内置极简 HTML。模板作为运行数据文件而非编译资源（不动 `Nas.Net.csproj`）：发布时由 `scripts/release.ps1` 把 `Nas.Net/data` 拷贝到发布目录 `data/`（生产 `Env.dataDir = data`）；开发期 `Env.dataDir = D:/data`，需同步到 `D:/data/share/`。注意 `Env.dataUri = /data` 会把 `data/` 映射为静态目录，故模板只允许包含占位符与样式，不得写入任何凭据或敏感信息。

### 2.3 访问次数与访问票据（核心）

1. **打开落地页 `GET /Api/NasShare/View/{token}` 时扣减**：同一事务内校验 `row_status = 正常`、`expire_time = 0 或 > now`、`max_uses = 0 或 visit_count < max_uses`，并原子更新 `visit_count = visit_count + 1`（条件更新影响行数 0 即拒绝）。
2. **签发访问票据**：扣减成功时签发 `ticket = base64url(token, exp, nonce) + "." + HMAC(serverSecret, payload)`，`exp` 取「当前时间 + 15 分钟」与「分享到期时间」的较小值，通过 `Set-Cookie: nas_app_share_ticket`（`HttpOnly; SameSite=None; Secure` 仅 HTTPS；局域网 HTTP 下用 `SameSite=Lax`）返回；同时落地页中的预览/下载 URL 可附带该票据作为兜底。
3. **页面内资源请求**：校验票据签名与 `exp`，并**回查一次 `nas_app_share.row_status`**（保证撤销即时生效，代价仅一次主键查询），通过即放行预览与下载，**不再扣 `visit_count`**；下载请求完成时 `download_count + 1`。
4. **刷新或重新打开链接**：视为新的一次访问，再次扣减；若次数已用尽则返回失效页，但**已持有有效票据的页面仍可完成当前这次预览/下载**，不中途掐断。
5. **无落地页直链场景**：若把 `/Api/NasShare/Df/{token}` 直接当图片地址使用（如 `<img src>`），首次请求按一次访问扣减并下发票据 Cookie，同会话后续请求凭票据不重复扣；第三方服务端预抓取（无 Cookie）每次抓取各算一次，一期接受。

### 2.4 匿名访问与 HTTP 行为

- 校验顺序：`token 存在 → row_status → 资源存在且未删除 → expire_time → 剩余次数`。
- 资源按 `res_id` 实时读取：文件被重命名/移动后链接仍有效，落地页与 `Content-Disposition` 使用**当前文件名**；文件被软删、移入回收站或物理删除后即失效（`state = 5`）。
- 支持 `Range / 206`、`ETag`、`Last-Modified`、`Content-Length`；按扩展名返回正确 `Content-Type`；图片/音视频 `Content-Disposition: inline`，`?download=true`（兼容 `1`）时一律 `attachment`。
- 文件名含中文或特殊字符时按 RFC 5987 设置 `filename*=UTF-8''...`；下载文件名取纯文件名部分，防路径穿越。
- 失效页区分「链接不存在 / 已撤销 / 已过期 / 次数用尽 / 文件已删除」，返回对应 HTTP 状态（404 / 410 / 403），不泄露其他资源信息。
- 落地页响应头加 `Referer-Policy: no-referrer`，避免 token 通过 Referer 外泄。

### 2.5 分享基地址与局域网

- 服务端配置项 `appsettings.json` 的 `Share:BaseUrl`（如 `http://192.168.1.10:9999`，与 `KestrelConfig` 默认端口一致；留空时回退为创建请求当前的 `Scheme + Host`），创建分享时由服务端拼出完整 `url = {ShareBaseUrl}/Api/NasShare/View/{token}`；**客户端不从 `TerminalInfo.host` 自行拼接**（客户端可能经 `localhost` 或内网域名绑定，手机访问会失败）。
- 前置条件：服务端 HTTP 监听需绑定 `0.0.0.0`（非仅 `127.0.0.1`），且 `ShareBaseUrl` 主机对局域网可达；多网卡/IPv6 一期由用户手动配置基地址，不做自动探测。
- 后期外网扩展只需把 `ShareBaseUrl` 换为公网域名/HTTPS 并配套穿透，**token 与链接结构不变**。

### 2.6 安全约束

- token 仅由服务端 CSPRNG 生成，不可预测、不可枚举；匿名端点**只按 token 定位单个 res_id**，不接受客户端传入的文件 id，防止越权改 id。
- 管理接口按 `user_id` 过滤，仅创建者可查看/撤销自己的分享。
- 禁止为私密空间（`NasResSecret`）、回收站及目录创建分享，服务端二次兜底拒绝。
- 服务端访问日志与客户端请求日志均不得记录完整 token：客户端 `api.rs` 的 `safe_url` 已剔除查询串、`PRIVATE_KEY_PARTS` 已覆盖 `token`；新增分享 API 的日志若需记录 path，须将 token 段替换为 `***`。
- 一期不加提取码：链接即凭据，仅限局域网，且提供即时撤销与「我的分享」管理。

### 2.7 与 Vue SPA、动态 WebAPI 的关系（已核实托管方式）

`Nas.Net/Configure/Startup/ScmStartup.cs` 的实际中间件顺序为：

```
UseDefaultFiles(index.html) → UseStaticFiles(wwwroot) → UseRouting()
→ UseAuthentication / UseAuthorization → MapControllers().RequireAuthorization()
```

关键事实：

1. 静态站点根目录是 `release/Nas.Web/wwwroot`，**没有 `MapFallbackToFile("index.html")`、也没有 `UseSpa`**；SPA 路由由前端自行处理，服务端对未知路径直接 404。
2. `MapControllers().RequireAuthorization()` 使所有控制器默认需要登录，匿名访问必须显式 `[AllowAnonymous]`。
3. `AopActionFilter.SkipAudit` 以 `AllowAnonymousAttribute` 判定，因此 `[AllowAnonymous]` 同时跳过 `CheckSignature` 的 appkey/timestamp/signature 校验，被分享人无需任何客户端凭据。
4. `AopActionFilter.SkipJsonResult` 以 `NoJsonResultAttribute` 判定，返回 HTML 或 `IActionResult` 的动作**必须标 `[NoJsonResult]`**，否则会被统一 JSON 信封包装。
5. 动态 WebAPI（`DefaultSelectController` / `DynamicWebApiConvention`）只把实现 `IDynamicWebApi` 且带 `[DynamicWebApi]` 的 `*Service` 识别为控制器，去掉 `Service` 后缀映射为 `/Api/{名称}/{动作}`；现有 `Nas.*Service` 均返回 DTO/基础类型，而文件流端点集中在真实 Controller `Nas.Net/Controllers/NasFileController.cs`（`: ApiController`，`[AllowAnonymous]` + `[NoJsonResult]` + `PhysicalFile(..., enableRangeProcessing: true)`）。

因此分两处落代码：

- **管理接口走 `NasAppShareService`**（动态 Service）：沿用项目统一信封、AOP、事务过滤器。
- **匿名落地页与文件流另建真实 Controller `NasShareController : ApiController`**（参照 `NasFileController`）：`/Api/NasShare/View/{token}` 返回几 KB 内联 HTML、`/Api/NasShare/Df/{token}` 返回 `PhysicalFile`。不改 `Nas.Web`、不重新构建 wwwroot、不影响现有 404 行为、被分享人打开更快。
- **公共逻辑抽 helper**（放 `Nas.Server`，如 `NasAppShareHelper`）：token 校验、原子扣减、票据签发/验签，供创建与访问共用。
- **命名分工**：`NasAppShareService` 从属 App 模块，动态映射 `/Api/NasAppShare`；匿名 Controller 命名 `NasShareController`，前缀 `/Api/NasShare`，两者不撞路由。

**后期若希望落地页复用 SPA 视觉风格**，可另立变更：在 `ScmStartup.cs` 增加限定前缀的回退（如 `app.MapFallbackToFile("/share/{**path}", "index.html")`），在 `Nas.Web` 加免登录路由 `/share/:token` 并在请求拦截器中放行，同时新增匿名 `GET /Api/NasShare/Info/{token}` 提供文件元信息。该方案需联动构建发布 SPA，不作为一期依赖。

## 3. 客户端实现

### 3.1 分层改动清单

| 层 | 文件 | 改动 |
| --- | --- | --- |
| Rust API | 新增 `src-tauri/src/api/share.rs`；`api.rs` 加 `mod` / `pub use` | `share_create` / `share_list` / `share_revoke`；`url` 由服务端返回，不自行拼 |
| Rust 命令 | `commands/remote.rs`；`lib.rs` 的 `invoke_handler` | `remote_share_create` / `remote_share_list` / `remote_share_revoke`，id 一律字符串 + `parse_i64`，`note` 选填且 ≤200 字 |
| 前端 API | `src/api/index.js` | 导出 `remoteShareCreate` / `remoteShareList` / `remoteShareRevoke` |
| 页面注册 | `pageKeys.js`（`shares`）、`views/common/quickEntries.js`（`ALL_APP_ENTRIES`）、`desktopNav.js`（`desktopPages`）、`mobileNav.js`（`home` 分区 `extras`） | 双端统一从「全部应用」列表进入「我的分享」，首页网格、桌面侧边菜单与移动端「我的」均不单独放入口 |
| 通用逻辑 | 新增 `composables/useFileShare.js` | 有效期预设、状态文案映射、复制链接（含 fallback）、系统浏览器打开 |
| 创建弹窗 | 新增 `views/common/FileShareDialog.vue` | `ScDialog` + `ScInput` + `ScSelect` + 自定义到期时间 + 选填分享说明（含可见性提示），成功后切结果态 |
| 管理页 | 新增 `views/common/SharesView.vue` | `ScPage` + 桌面 `ScTable` / 移动 `ScList` + `ScSwipeRow`，展示分享说明，共用 composable |
| 入口 | `views/desktop/remote/{Public,Device}View.vue`、`composables/useRemoteExplorer.js`、`views/mobile/remote/RemoteSpaceView.vue` | 桌面端行尾 `actions` 列提供单文件「分享」按钮（通过 `extraColumns` 仅给公共/设备空间启用，私密空间无此列）；移动端左滑动作提供「分享」 |
| 文案 | 新增 `i18n/messages/share/{zh-CN,zh-TW,en}.js`，聚合进三个 `locales/*.js` | zh-CN / zh-TW / en |

服务端实际落地文件（`D:\workspace\Git\Nas.Net`）：

| 文件 | 内容 |
| --- | --- |
| `Nas.Dao/App/NasAppShareDao.cs` | `nas_app_share` 实体，继承 `ScmUserDataDao` |
| `Nas.Dto/App/NasAppShareDto.cs` | 我的分享列表项 DTO |
| `Nas.Server/App/Share/NasAppShareHelper.cs` | token 生成、票据签发/验签、原子扣减、状态计算、私密空间与文件路径校验、`ShareConfig` |
| `Nas.Server/App/Share/NasAppShareService.cs` | `AddAsync` / `GetPagesAsync` / `RevokeAsync` |
| `Nas.Server/App/Share/Dvo/NasAppShareDvo.cs` | 创建请求/响应与撤销请求 DTO |
| `Nas.Net/Controllers/NasShareController.cs` | `[AllowAnonymous]` + `[NoJsonResult]` 的 `View` / `Df` |
| `Nas.Server/App/Share/NasAppShareTemplate.cs` | 模板加载、修改时间热重载与 `{{SHARE:KEY}}` 单次占位符渲染 |
| `Nas.Net/data/share/view.html`、`invalid.html` | 落地页与失效页 HTML 模板，运行时数据文件，不编译为资源、不复制到 bin；发布时随 `Nas.Net/data` 拷贝，运行时按 `Env.dataDir/share` 读取 |
| `Nas.Dao/Helper/NasDbHelper.cs`、`Nas.Net/init/sql/nas-upgrade.sql`（及两处 release 副本） | `VER` 14→17，建表、索引与 `note` 列迁移 |
| `Nas.Net/appsettings.json` | `Share:BaseUrl` 配置项 |

### 3.2 入口与权限矩阵

| 页面 | 分享入口 | 说明 |
| --- | --- | --- |
| 公共空间 / 设备空间 | 有 | 仅选中 1 个文件时可用；目录不可选 |
| 私密空间 | **无** | 桌面 `SecretView.vue` 不加；移动 `RemoteSpaceView` 按 `space` 隐藏左滑「分享」 |
| 回收站 | **无** | 资源已删除 |
| 文档库 / 搜索 / 查看器 | 一期无 | 后期需要时复用 `FileShareDialog` 即可 |

### 3.3 创建弹窗

- 输入项：
  - **可访问次数**：`ScInput` 数字，空或 `0` = 不限，正整数上限 `999999`；提示「每打开一次分享链接计一次，同一次打开内的预览与下载不重复计数」。
  - **有效期限**：`ScSelect`（`:items="presetItems"`，`labelKey` 走 i18n）下拉预设「1 天 / 7 天 / 30 天 / 永久 / 自定义」，自定义用日期时间选择器，提交时转为毫秒时间戳；`0` = 永久。
- 提交中锁定按钮防重复提交；失败保留弹窗与已填值并 toast 错误。
- 成功后切换结果态：只读链接输入框 +「复制链接」+「打开预览」+「完成」；显著提示「仅局域网内可访问」。
- 复制链接沿用 `ScExampleBlock.vue` 的 `navigator.clipboard.writeText` + `fallbackCopy`（textarea + `execCommand`）策略，避免 http 非安全上下文下剪贴板 API 不可用。

### 3.4 「我的分享」页

- 列/行：文件名、分享说明、可访问次数（已用 / 上限）、下载次数、到期时间、状态（有效/已过期/次数用尽/已撤销/文件已失效）、创建时间。
- 操作：复制链接、打开链接、撤销（二次确认，成功后刷新列表）；可选「仅看有效」筛选与分页。
- 桌面端按项目表格约定：一次只操作一条记录的「复制链接 / 打开预览」放行尾 `actions` 列（`common.field.actions` + `.row-actions`），用 `ScButton icon` + `ScIcon`（`content_copy` / `open_in_new`）并配 `:title`、`:aria-label` 悬停与无障碍提示；顶部工具栏只放「刷新」与批量「撤销」（支持批量，不放行尾）；移动端对应左滑动作（复制 / 打开 / 撤销）。
- 远端空间桌面端同理：单文件的「分享」放行尾 `actions` 列（`share` 图标按钮），目录不显示该按钮；顶部工具栏不保留单选分享入口。
- 列表数据来自服务端 `GET /Api/NasAppShare/Pages`，不落地本地库。

## 4. 遗漏问题审查（防返工清单）

| # | 问题 | 决策 | 影响层 |
| --- | --- | --- | --- |
| 1 | 目录/本地文件能否分享 | 一期禁止，服务端按 `type=20` 兜底拒绝；入口对目录禁用 | 双端 |
| 2 | 回收站文件能否分享 | 禁止，服务端校验资源未删除 | 双端 |
| 3 | 设备空间能否分享 | 允许，与公共空间一致 | 双端 |
| 4 | 文件被重命名/移动后链接是否有效 | **仍有效**，按 `res_id` 引用，展示当前文件名 | 服务端 |
| 5 | 文件被修改内容后链接是否有效 | **仍有效**，读取当前内容，不做快照 | 服务端 |
| 6 | 文件被删除/清空回收站后 | 链接立即可失效（`state=5`）；管理页仍可看到记录并撤销 | 服务端 + 管理页 |
| 7 | 撤销后已打开的页面是否还能下载 | 票据校验回查 `row_status`，撤销即时生效 | 服务端 |
| 8 | 次数用尽瞬间正在进行的下载 | 已持有效票据者允许完成当前这次，不中途掐断 | 服务端 |
| 9 | Range 分片 / 预取 / 浏览器重试是否重复扣次数 | 不重复，仅落地页打开（或首次无票据资源请求）扣 1 次 | 服务端 |
| 10 | 刷新页面是否算新访问 | 算，符合「链接被打开过几次」的直觉 | 服务端 |
| 11 | 客户端篡改本机时间能否绕过有效期 | 不能，一切以服务端时钟为准 | 服务端 |
| 12 | 并发打开能否超额扣减 | 条件更新 + `visit_count < max_uses` 原子校验，影响行数 0 即拒绝 | 服务端 |
| 13 | 票据有效期与分享有效期的关系 | 票据 `exp = min(now + 15min, expire_time)`，永不过期分享取 15 分钟 | 服务端 |
| 14 | 服务端仅绑定 `127.0.0.1` 导致局域网不可达 | 上线前置检查：监听 `0.0.0.0` 且 `ShareBaseUrl` 可达 | 部署 |
| 15 | 客户端用 `localhost` 绑定导致手机打不开链接 | `url` 只由服务端按 `ShareBaseUrl` 生成，客户端不拼接 | 服务端 + 客户端 |
| 16 | 用哪个浏览器打开分享链接 | 用系统浏览器 / `openUrl`（`@tauri-apps/plugin-opener`），**不用 `browser_open` 内嵌窗口**（Android WebView 混合内容与能力限制） | 客户端 |
| 17 | 中文/特殊字符文件名下载乱码或路径穿越 | RFC 5987 `filename*`，取纯文件名部分 | 服务端 |
| 18 | 图片预览与文件下载的响应形态 | 图片/音视频 `inline`，`?download=true`（兼容 `1`） 强制 `attachment` | 服务端 |
| 19 | token 是否出现在日志 / Referer | 日志脱敏 token 段，落地页 `Referer-Policy: no-referrer` | 双端 |
| 20 | 微信等渠道服务端预抓取缩略图消耗次数 | 一期接受（无 Cookie 的抓取视为一次访问）；如后续需精确统计再加提取码或 UA 过滤 | 服务端 |
| 21 | 服务端尚无分享接口时入口是否暴露 | 入口随服务端上线一起开放；联调阶段可用 `GET /Api/NasAppShare/Status` 能力探测或先隐藏入口，避免用户点击报 404 | 客户端 |
| 22 | 401/403 鉴权失效 | 管理接口沿用 `api.rs` 的 `auth_error` → `AppError::Unauthorized`，由后台刷新令牌 | 客户端 |
| 23 | 分页与 Long 精度 | 管理页沿用 `PageResult` 与 `de::text` / `i64_or_string`，id 与时间戳均字符串 | 双端 |
| 24 | 前端无 lint / 单测 | 改动后跑 `npm run build`、`cargo check`、`cargo test --lib`，并在 `npm run tauri dev` 实测弹窗与管理页（尤其漏导入 `ref` 类问题） | 验证 |
| 25 | 服务端是 Vue SPA，分享链接被 SPA 路由接管 | 落地页与文件端点走 `/Api/NasShare/...` 真实 Controller 直出，不经 SPA；无需 `MapFallbackToFile` 或重构 `Nas.Web`（详见 2.7） | 服务端 |
| 26 | `MapControllers().RequireAuthorization()` 与 `CheckSignature` 拦截匿名访问 | `NasShareController` 类级 `[AllowAnonymous]`，同时跳过授权与签名校验；管理动作仍走终端鉴权 | 服务端 |
| 27 | `UseStaticFiles()` 早于 `UseRouting()` | 分享路由避开 `wwwroot` 已有路径，管理接口 `/Api/NasAppShare`、匿名访问 `/Api/NasShare` | 服务端 |
| 28 | HTML / 文件流被统一 JSON 信封包装 | `View` / `Df` 动作标 `[NoJsonResult]`，仿照 `NasFileController` | 服务端 |
| 29 | Service 与 Controller 路由冲突 | `NasAppShareService` 映射 `/Api/NasAppShare`、`NasShareController` 映射 `/Api/NasShare`，前缀不同不冲突 | 服务端 |
| 30 | `nas_app_share` 是否冗余 `file_name` / `state` | **不加**：`state` 是派生值、`file_name` 按 `res_id` 实时读取；两者仅在 `NasAppShareDto` 输出 | 服务端 |
| 31 | 落地页 HTML 内联在 C# 中难以维护 | 抽为 `data/share/*.html` 运行时模板（不编译为资源），单次占位符替换 + 编码值注入，修改时间热重载；不含敏感信息（`Env.dataUri=/data` 可静态访问） | 服务端 |
| 32 | `download=1` 被 ASP.NET Core `bool` 绑定判为 400 | `DfAsync` 参数改 `string`，`ParseBool` 兼容 `true/1/yes/on`，落地页生成 `?download=true` | 服务端 |
| 33 | HTTP 明文下载触发浏览器安全提示；HTTPS 反向代理后 `Request.IsHttps` 为 false | `ScmStartup.ConfigureMiddleware` 在 `UseHttpsRedirection` 之前启用 `UseForwardedHeaders`（`XForwardedFor/Proto/Host`），默认信任本机回环代理，其它机器通过 `ForwardedHeaders:TrustedProxies` 配置 IP/CIDR；`Share:BaseUrl` 配 `https://...` 即可生效 | 服务端 |
| 34 | 分享说明对匿名访问者可见，可能被误填敏感信息或构造 XSS | 选填单行 ≤200 字（前后端双重校验），弹窗明示「所有拿到链接的人可见」；落地页经 `Html()` 编码后注入 `{{SHARE:NOTE}}`，模板单次替换不二次扫描；不默认展示分享人姓名 | 双端 |
| 35 | `VER=16` 已可能被占用且无对应脚本，新增列会被版本判定跳过 | 递增至 `VER=17`，`note` 列写入 Ver:17 迁移块，保证数据库处于 14/15/16 时均能执行 | 服务端 |

## 5. 一期不做 / 后续扩展

- 落地页复用 Vue SPA 视觉风格：需加限定前缀回退 + `Nas.Web` 免登录路由 + 匿名 `Info` 接口，二期评估（详见 2.7）。

- 外网分享：替换 `ShareBaseUrl` 为公网域名/HTTPS，配内网穿透；客户端零改动。
- 提取码 / 访问口令、目录打包分享、本地文件分享、文档库与查看器入口、分享续期、分享访问明细日志。
- 分享日志 `opt = 23 / 24`：如需同步日志体现，由服务端在管理接口写入，客户端已具备文案映射，无需改动。

## 6. 上线前置条件与验收清单

前置：服务端部署含本次改动的构建（`VER=17` 自动建 `nas_app_share` 表、索引及 `note` 列、`NasAppShareService` 3 个管理接口、`NasShareController` 的 `View` / `Df`），配置 `appsettings.json` 的 `Share:BaseUrl`（含服务端端口，如 `http://192.168.1.10:9999` 或 HTTPS 域名）并确认监听 `0.0.0.0`；公网部署建议前置 HTTPS 反向代理，代理在其它机器时配置 `ForwardedHeaders:TrustedProxies`。

1. 公共/设备空间选中 1 个文件 → 创建分享（设次数 2、有效期 1 天）→ 返回链接。
2. 局域网另一台设备打开链接：图片可预览、文件可下载；链接内重复刷新预览与下载不额外扣次数；刷新落地页扣 1 次；第 3 次打开显示「次数用尽」。
3. 设置 1 分钟有效期，等待过期后打开显示「已过期」；永久 + 不限次数组合可用。
4. 「我的分享」页可见状态、访问/下载次数，复制与撤销可用；撤销后已打开页面再点下载被拒绝。
5. 删除已分享文件后，打开链接显示「文件已失效」；重命名/移动后链接仍有效且文件名更新。
6. 私密空间、回收站、目录均无分享入口，直接调服务端创建接口亦被拒绝。
7. 客户端构建与检查：`npm run build`、`cargo check`、`cargo test --lib`；`npm run tauri dev` 手工回归桌面与移动端。
