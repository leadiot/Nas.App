# 首页快捷入口个性化与应用目录规格（面向应用市场）

> 状态：已落地（当前仅内置应用；面向应用市场的目录与 code 契约已预留，市场 provider 未实现）
> 日期：2026-12-29
> 范围：Nas.App（Tauri 2 + Rust + Vue 3）双端本地偏好，不依赖 Nas.Net 服务端；偏好为**设备级**
> 关联规格：`docs/spec/album/spec.md`、`docs/spec/file-metadata/spec.md`（相册与文件 TAG 均通过首页快捷入口 /「全部应用」进入）

## 1. 定位与演进目标

长远规划是提供**应用市场**并支持三方应用接入；当前尚未立项，已有应用以代码方式写死在客户端清单中。因此本规格同时解决两件事：

1. **当下**：让已有内置应用在首页 12 格快捷入口中实现用户个性化（选择、使用频次、系统默认与自定义排序）。
2. **未来**：把「应用是什么」与「用户怎么用」彻底分开，使应用市场落地时只需新增目录 provider 与安装/卸载逻辑，不改动用户偏好与使用统计表。

核心分层：**应用目录（App Catalog）** 提供应用身份、元数据与启动方式；**快捷入口偏好（Quick Entry）** 按 `code` 记录显隐、置顶、顺序与启动统计。两者只通过 `code` 关联。

## 2. 已确认决策汇总

| 议题 | 结论 | 说明 |
| --- | --- | --- |
| 存储形态 | 本地专用表 `nas_cfg_quick_entry`（DB_VER=31）+ `scm_config` 排序键 | 不复用 `scm_config` 单键 JSON，便于后续扩展统计维度；无服务端同步 |
| 偏好级别 | 设备级 | 切换服务器 / 账号不变；市场账号同步留待后续，届时再设计冲突合并 |
| 统计口径 | 累计启动次数 + 最近使用时间，覆盖全部应用 | 首页快捷入口与「全部应用」点击均计入；「最近打开」文件、侧边菜单不计入 |
| 首页容量 | 固定最多 12 个应用 | 由编排器输出时截断，双端一致；过滤后不足 12 个则显示实际数量，不强行补位 |
| 默认候选池 | 仅目录 `defaultVisible = true` 的 12 项（原首页快捷入口） | 另 3 项（`photoLibrary` / `game2048` / `shares`）默认只进「全部应用」，需用户手动添加，保留原设计意图，也与三方应用逻辑统一 |
| 频次 / 最近模式 | 统计决定首页名单，勾选暂不生效，置顶仍强制占位 | 即「用户选择 > 使用统计 > 系统默认」三层优先级的具体落地；并列按目录内置顺序稳定排列 |
| 置顶超过 12 个 | 置顶组优先，按当前模式排序后统一截断至 12 | 「最多 12 个」硬上限永不突破 |
| 排序方式 | 默认 / 使用频次 / 最近使用 / 自定义顺序 | 置顶始终优先；保存布局不再强制切换到 `custom`，排序由独立开关控制 |
| 三方应用（未来） | 默认只进「全部应用」，用户手动勾选才上首页；卸载按 `code` 清除偏好与统计 | 本期只预留契约，不实现市场 |
| 命名体系 | 保留 `quickEntry` 术语；静态清单正名为 `appCatalog.js` / `BUILTIN_APPS` | 「应用」与「快捷入口」语义分离，与界面文案一致 |
| 管理入口形态 | 取消首页弹出菜单与管理弹层，收敛到「全部应用」页浏览 / 管理态 | 页面标题动态切换（浏览「全部应用」/ 管理「快捷入口管理」）；首页沿用「更多」按钮进入 |
| 布局骨架 | 标题 / 排序 / 操作栏固定，仅数据列表滚动 | 双端采用 `ScPage fill` + `ScPanel` 标准骨架 |
| 来源分组 UI | 暂缓 | 维持当前统一管理列表，不区分「我固定的」与「系统推荐的」 |
| 破坏性操作 | 「重置统计」「恢复默认」加二次确认 | 「恢复默认」只重置布局与排序，**不清空使用统计** |

## 3. 三层来源优先级

「用户选择、使用统计、系统默认」不是三种并列的排序方式，而是**入口来源的三个优先级层级**：

1. **系统默认**：`appCatalog` 的 `defaultVisible` / `index` 决定初始候选池与稳定兜底顺序。
2. **使用统计**：累计 `use_count` 与 `last_use_time`，在频次 / 最近模式下把常用应用顶到首页，甚至决定哪些应用上首页。
3. **用户选择**：显式置顶、隐藏、自定义顺序，优先级最高，不能被统计覆盖。

当前落地的 `frequency` / `recent` 模式中，用户勾选暂不生效（避免统计被静态勾选卡住），但置顶仍强制占位；切回 `default` / `custom` 时勾选与手动排序恢复生效。这是上述优先级在「统计决定名单」口径下的具体折中。

## 4. 应用 code 契约（主键规范）

`code` 同时被用户配置、启动统计与未来的市场服务端共同引用，必须稳定、不复用、不编码可变属性。

- **内置应用**：`builtin:<slug>`（如 `builtin:notes`、`builtin:photo_library`），客户端静态定义、可读稳定；`builtin:` 为客户端保留命名空间。
- **市场应用**：由市场在**发布时生成全局唯一码**（如 UUIDv7 / ULID，具体算法等市场立项再定）。客户端将其视为**不透明字符串**：不解析结构、不拼接、不推断来源、**不做大小写归一化**，原样精确匹配。
- **来源**：由目录条目的 `source` 字段表达（`builtin` / `market` / 未来 `plugin`），不从 `code` 推断。
- **校验**：非空、长度 ≤ 64、仅 ASCII 字母数字与 `:` `.` `-` `_`；市场码不含 `:` 前缀，与内置命名空间天然隔离。
- **永不复用**：`code` 不随应用名称、图标、版本、分类、发布者或下载 URL 变化；三方应用卸载后其码在市场侧永不回收，避免新应用占用旧码造成残留配置串台。
- **非应用动作不占 code**：首页「更多」（`MORE_ENTRY`）是区块级界面动作，不进 catalog、不落偏好表、不参与埋点。

### 生命周期对账

| 事件 | appCatalog | `nas_cfg_quick_entry` 用户配置 |
| --- | --- | --- |
| 内置应用新增 | 增加 `builtin:<slug>` | 无行 → 按 `defaultVisible` 进入候选池 |
| 内置应用下线 | 移除条目 | 行暂留（重新上线即恢复），UI 由目录过滤 |
| 三方应用安装 | 增加市场全局唯一码 | **不建行** → 默认只进「全部应用」 |
| 用户手动添加 | — | 按 `code` 写行，`managed = YES`、`visible = YES` |
| 应用升级 | `code` 不变，更新标题 / 图标 / 启动方式 | 完全不受影响（元数据与偏好分离的核心价值） |
| 三方应用卸载 | 移除条目 | **按 `code` 删除偏好行与统计** |
| 三方重装同 `code` | 重新加入 | 因已清除，回到「未添加」状态 |

## 5. 应用目录契约（appCatalog）

`src/views/common/appCatalog.js` 是应用目录唯一来源，`BUILTIN_APPS` 为内置 provider；`MORE_ENTRY` 与 `QUICK_CODE_BY_PAGE` 同源派生。未来接入市场时只需合并 market provider 产出的同形条目。

| 字段 | 含义 |
| --- | --- |
| `code` | 不透明稳定主键（见 §4） |
| `source` | 应用来源：`builtin` / `market` / 未来 `plugin` |
| `titleKey` / `icon` / `descKey` | i18n 标题、图标名、说明文案键；市场应用可替换为下发元数据 |
| `page` | 内置应用对应的页面 key；三方应用可为插件容器 / WebView / 独立窗口启动器 |
| `defaultVisible` | 是否默认进入首页候选池；内置默认 12 项为 `true`，另 3 项与未来三方应用为 `false` |
| `platforms` | 适用端 / 系统数组，省略表示全平台 |
| `index` | 目录内稳定序号，用于并列时稳定排序 |

### 平台可用性：硬过滤 + 软保留

有些应用只在桌面端或移动端可用，甚至只支持某个操作系统（如 `builtin:game2048` 仅 `["mobile"]`）。平台差异统一收敛到目录层，不在各视图散落 filter：

```js
platforms: ["desktop"]                       // 仅桌面端（所有桌面 OS）
platforms: ["mobile"]                        // 仅移动端
platforms: ["mobile:android"]                // 仅安卓
platforms: ["desktop:windows", "desktop:linux"] // 指定桌面系统
// 不声明 = 全平台
```

- **匹配规则**：命中端级（`desktop` / `mobile`）、具体 OS（`desktop:windows` 等）或 `*` 任一即出现；预览态 `preview` 命中全部，方便浏览器预览查看所有入口。
- **平台标识**：Rust `app_platform()` 命令按 `std::env::consts::OS` 返回稳定标识，`api.appPlatform()` 与 `platform.js::resolveAppPlatform()` 提供前端入口；浏览器预览态无 Tauri 运行时时兜底 `preview`。
- **目录层硬过滤**：`availableApps(current)` 统一过滤，首页、「全部应用」、管理态、埋点、偏好保存全部只认过滤后的目录。
- **偏好层软保留**：当前平台不可用的应用不在 UI 出现、也不埋点，但**偏好行与历史统计不删除**——用户换设备或另一平台装上同一应用后，原有置顶、顺序、次数仍在。
- **实现陷阱**：管理态保存只 upsert 当前目录内的 `code`，**不能删除目录外的偏好行**，否则桌面保存一次会抹掉手机上的配置；Rust `save_quick_entries` 与前端 `collect()` 均保持 upsert 语义。

## 6. 本地持久化与 Rust 契约

### 6.1 数据表（`DB_VER = 31`）

`nas_cfg_quick_entry`（本地表，不参与远端同步）：

| 列 | 说明 |
| --- | --- |
| `code` | 主键，VARCHAR(64)，不透明主键（见 §4） |
| `managed` | ScmBoolEnum（1 否 / 2 是），区分「用户在管理面板显式保存过的偏好行」与「仅由启动统计产生的行」；Ver:31 迁移时存量行按 `YES` 处理 |
| `visible` / `pinned` | ScmBoolEnum（1 否 / 2 是） |
| `sort_order` | INT，自定义排序值（升序） |
| `use_count` | BIGINT，累计启动次数 |
| `last_use_time` | BIGINT，最近启动毫秒时间戳，0 表示从未打开 |
| `create_time` / `update_time` | BIGINT |

`managed` 的作用：让「系统默认」与「用户显式选择」可区分——未管理过的项走目录 `defaultVisible`，管理过的项依用户勾选；频次 / 最近模式则需要 `managed && visible` 来识别用户显式添加的非默认项。

全局排序方式存于 `scm_config` 键 `quickEntries.sort`（`default` / `frequency` / `recent` / `custom`），沿用项目既有键值偏好范式。

### 6.2 命令清单

`src-tauri/src/commands/home.rs` 定义并在 `src-tauri/src/lib.rs` 注册，`src/api/index.js` 统一导出：

| 命令 / API | 职责 |
| --- | --- |
| `app_platform` / `appPlatform()` | 返回当前端 / 系统标识 |
| `quick_entries_list` / `quickEntriesList()` | 读取全部偏好与统计行 |
| `quick_entry_use` / `quickEntryUse(code)` | 事务内原子读改写递增 `use_count`、更新 `last_use_time`；首次触发时按不透明主键插入行 |
| `quick_entries_save` / `quickEntriesSave(items)` | 批量 upsert `visible` / `pinned` / `sort_order` 并标记 `managed = YES`，**不覆盖**统计、不删除目录外行 |
| `quick_entries_usage_reset` / `quickEntriesUsageReset()` | 清零 `use_count` 与 `last_use_time`，保留布局与 `managed` |

浏览器预览态（`PREVIEW_MODE`）由 `useQuickEntries.js` 回退到 `localStorage`（键 `quickEntries.prefs`），沿用 `useColumnSettings` 的串行持久化范式。

## 7. 首页编排与排序规则

`src/composables/useQuickEntries.js` 是双端共享的编排器，输出首页与「全部应用」展示列表。

### 7.1 候选池

- **首页（`all = false`）**：先按当前平台过滤目录，再按模式筛候选池，排序后 `slice(0, 12)`（`HOME_GRID_LIMIT`）。
- **默认 / 自定义模式**：`managed ? visible : defaultVisible`——用户显式管理过的项依勾选，未管理过的项依目录默认。
- **频次 / 最近模式**：`defaultVisible || (managed && visible)`——即「系统默认 12 项 + 用户显式添加项」，勾选与隐藏暂不生效，统计决定名单。

### 7.2 排序优先级

1. `pinned` 降序（置顶强制占位，参与所有模式）。
2. 按所选模式：`frequency` 依 `use_count` 降序；`recent` 依 `last_use_time` 降序；`custom` 依 `sort_order` 升序；`default` 不额外排序。
3. 并列时按目录 `index` 升序稳定排列，避免图标跳动。
4. 统一截断至 12 格（置顶超过 12 个时按上述顺序取前 12）。

「全部应用」页传 `{ all: true }` 取平台过滤后的全量目录，不截断；管理态列表按 `{ all: true, sort: "custom" }` 稳定排列，便于上下移操作，与首页呈现策略分开。

### 7.3 保存与重置

- `saveLayout` 设置 `managed = YES`，前端串行写入；保存成功后重新加载数据库校准。
- `setSort` 独立即时生效，保存布局**不再**强制切到 `custom`，否则会覆盖用户在管理态选择的排序策略。
- `resetUsage` 仅清零统计；`resetDefaults` 恢复 `defaultVisible` / `pinned = false` / 目录序号并把排序切回 `default`，**不清空统计**。

## 8. 界面与交互

### 8.1 首页

双端首页移除排序弹出菜单、排序选择对话框与管理弹层，仅沿用原有「更多」按钮进入「全部应用」；首页 4×3 网格渲染 `resolveEntries()` 的结果（最多 12 项），不叠加频次数字，避免视觉噪音。

### 8.2 「全部应用」页（浏览 / 管理态）

同一页面承载两种状态，避免「点一行是启动还是管理」的交互冲突：

- **浏览态**：标题「全部应用」，右上角「管理快捷入口…」按钮；每行点击启动应用并按 `code` 埋点，右侧显示启动次数。
- **管理态**：标题动态切换为「快捷入口管理」，每行变为「首页显示勾选 + 图标 + 名称 + 启动次数 + 置顶 + 上移 / 下移」，主点击不再启动应用。
- **标题动态切换**：桌面由 `ScPage :title` 在两种态间切换；移动端 `ScPage` 不传写死 `:title`，借 `setPageTitleOverride` / `resetPageTitleOverride` 由宿主 appbar 动态展示，离开页面由 `mobileNav` 清空覆盖值。
- **固定标题、仅列表滚动**：双端页面采用 `ScPage fill` + `ScPanel` 标准骨架——页头标题与操作按钮固定，管理态的排序控件、12 格上限提示、当前策略提示固定在 `#header`，重置统计 / 恢复默认 / 取消 / 保存固定在 `#footer`，**只有数据列表在 `ScPanel` 的默认槽滚动**。排序控件按平台差异化：桌面用 `ScSegmented` 四项常驻展开，移动端改为单行「快捷入口排序　当前策略 ›」，点开 `ScChoiceDialog` 单选并即时生效（与「我的」页主题 / 语言等设置项一致，省去两行分段控件占位）。共用的 `QuickEntriesManagerBody.vue` 是纯列表内容组件，通过 `defineExpose({ init, collect })` 与 `update:selected` 向页面暴露草稿和已选数量，自身不再持有滚动容器或提示条。
- **12 格上限反馈**：固定头部实时显示「已选 N / 12，首页最多显示 12 个」；频次 / 最近模式额外提示「显隐勾选暂不生效；置顶仍优先」。
- **二次确认**：「重置统计」「恢复默认」走 `ScDialog` 二次确认并说明影响范围。

## 9. 埋点契约

- **唯一入口**：`navigate.js::trackAppUse(code)`，数据库命令为 `quick_entry_use`。未来三方应用的启动器（插件容器 / WebView / 独立窗口）直接复用该契约，不依赖页面路由。
- **内置调用方**：`goTo(key)` 通过 `QUICK_CODE_BY_PAGE` 反查 `code` 并调用 `trackAppUse(code)`，首页与「全部应用」点击口径统一。
- **统计范围**：仅统计快捷入口体系内的应用启动；「最近打开」点文件、桌面侧边菜单等不计入，避免频次口径漂移。
- **失败与竞态**：fire-and-forget，不阻塞切页；内存乐观计数仅在 `ready` 后执行；命令失败时从数据库 `load(true)` 重载校准；`load()` 未完成时只发命令不预改内存。

## 10. 面向应用市场的演进路径

### 本期已预留（不额外增加成本）

- `appCatalog.js` 作为唯一目录来源，条目含 `source` / `defaultVisible` / `platforms`，合并 market provider 即可扩展；
- `code` 不透明主键契约 + `normalize_code` 校验（无大小写归一化、来源不编码进主键）；
- `trackAppUse(code)` 按 `code` 的统一埋点入口；
- 偏好表不含应用元数据，应用升级 / 改名 / 换图标无需迁移用户配置。

### 市场立项时新增

1. `appCatalog` 增加 market provider（下发 `code`、`source: "market"`、元数据、`platforms`、安装状态与启动器）。
2. 安装 / 卸载流程：安装不建偏好行；卸载按 `code` 删除 `nas_cfg_quick_entry` 行。
3. 管理界面按需扩展搜索、分类、安装卸载与权限说明（可把 `QuickEntriesManagerBody.vue` 从当前页面抽出到桌面页签 + 移动二级页，草稿与排序逻辑可复用）。
4. 若需跨设备一致，再增加账号维度与冲突合并策略（当前设备级偏好可作为基线数据迁移）。

### 现阶段刻意不做

服务端同步、应用安装卸载状态管理、点击流水表、近 7 天滚动热度、动态插件加载、来源分组 UI、账号级偏好合并——均为过度设计，等市场立项按需引入（热度统计若需要，一次 `DB_VER` 迁移即可）。

## 11. 已落地文件与验证

| 层 | 文件 |
| --- | --- |
| Rust 数据层 | `src-tauri/src/db/entities.rs`（`nas_cfg_quick_entry`）、`src-tauri/src/db/schema.rs`（DB_VER=31 迁移与建表）、`src-tauri/src/db/quick_entries.rs`（原子计数、批量 upsert、清零与单测）、`src-tauri/src/db.rs` |
| Rust 命令 | `src-tauri/src/commands/home.rs`、`src-tauri/src/lib.rs` |
| 前端目录与编排 | `src/views/common/appCatalog.js`、`src/composables/useQuickEntries.js`、`src/platform.js`、`src/navigate.js`、`src/api/index.js` |
| 界面 | `src/views/common/QuickEntriesManagerBody.vue`、`src/views/{desktop,mobile}/home/HomeView.vue`、`src/views/{desktop,mobile}/app/AppListView.vue` |
| 文案与文档 | `src/i18n/messages/common/{zh-CN,zh-TW,en}.js`（433 键一致）、`AGENTS.md`、`CHANGELOG.md`「未发布」 |

验证结果：`cargo test --lib` 256/256 通过；`npx vite build --emptyOutDir=false` 通过；三语键 433/433/433 一致。新增 Rust 命令与 DB Ver:31 迁移需重启 `npm run tauri dev` 生效（首次升级自动在 `data/backup/` 备份旧库）。

## 12. 待定与暂缓事项

| 事项 | 状态 | 备注 |
| --- | --- | --- |
| 「全部应用 / 快捷入口管理」标题最终命名 | 暂用动态方案 | 浏览态「全部应用」、管理态「快捷入口管理」；市场立项时可统一改为「应用」或「应用中心」 |
| 来源分组 UI（「我固定的」/「系统推荐的」） | 暂缓 | 维持统一列表 |
| 市场全局唯一码的具体算法 | 未定 | UUIDv7 / ULID / 自定义短码均可，不影响当前客户端 |
| 偏好设备级 → 账号级同步 | 未定 | 市场绑定账号后再设计冲突合并 |
| 时间窗热度（近 7 天 / 30 天） | 未定 | 需点击流水或时间戳窗口，当前仅累计计数 |
| 首页「管理」直达管理态的轻量按钮 | 可选 | 目前仅通过「更多」进入 |
