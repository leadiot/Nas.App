# 音频播放器多端方案与 Android Bridge 契约

桌面端与移动端共用一套前端 audio store，播放引擎按平台分派：

- 桌面 / 浏览器：store 直接持有单例 `<audio>`，三态形态（顶部极简 / 底部迷你 / 完整浮层）只是同一引擎的视图壳。
- Android：播放引擎落在原生前台服务（`AudioPlaybackService` + MediaSession + ExoPlayer），WebView 里的播放器页退化成纯 UI 控制器，通过 JS Bridge 收发命令与状态。

本文第一节定义两端共用决策，第二节起定义 Android Bridge 契约。Bridge 沿用现有 `__nasSync` / `__nasTheme` 的模式：`@JavascriptInterface` 只收基础类型，参数一律 JSON 字符串；回传走 `webView.evaluateJavascript(...)`，与 `__nasHandleBack` / `applyInsets` 同一路径。

**配套视觉稿**：同目录 `player-modes-preview.html` 是当前权威视觉稿（三态切换 + 顶栏左对齐搜索 + 深浅主题）。`mini-player-preview.html` 是早期「仅底部迷你」方案的历史稿，已被三态方案取代，仅供参考，实现以 `player-modes-preview.html` 为准。

## 一、两端共用决策

### 播放模式

多端统一为 4 种，与移动端现有 `PLAY_MODES` 对齐，桌面端补齐 `repeatAll`：

| 枚举 | 文案 key | 说明 |
|---|---|---|
| `sequential` | `app.audioPlayer.mode.sequential` | 顺序播放 |
| `repeatAll` | `app.audioPlayer.mode.repeatAll` | 列表循环 |
| `repeatOne` | `app.audioPlayer.mode.repeatOne` | 单曲循环 |
| `shuffle` | `app.audioPlayer.mode.shuffle` | 随机播放 |

桌面端当前的 `order` / `repeat-one` / `shuffle` 三态（`viewer.playMode*`）废弃，统一走 `app.audioPlayer.mode.*`。切歌边界（顺序末尾停止、单曲重播、随机不重复、列表循环回首位）由播放引擎按此枚举实现，两端一致。

### 入口与形态

- **桌面端**：三态形态（顶部极简 / 底部迷你 / 完整浮层），形态选择存 localStorage，默认顶部极简。切换路径：顶部极简的展开箭头 / 底部迷你的展开键 → 完整浮层；完整浮层顶部并排提供「收起为顶部极简」与「收起为底部迷你」两个入口，分别切换两种迷你形态，形成闭环。同一时刻只显示一种形态：完整浮层打开时隐藏顶部极简与底部迷你，收起后只显示对应形态。底部迷你不提供关闭/收起按钮，只保留展开进完整浮层的入口；要切回顶部极简需先进完整浮层再选。完整浮层的关闭按钮是「退出播放」语义：调 `stop()` 清空队列并停掉引擎，不只是收起浮层；点遮罩仍只收起不停止。顶栏搜索框左对齐并缩短为 `flex:0 1 280px`，播放器 `margin-left:auto` 靠右，窄窗口优先收缩搜索框。视觉排布见 `player-modes-preview.html`。
- **完整浮层操作**：底部控制条含播放模式 / 上一首 / 播放暂停 / 下一首 / 收藏；**歌曲信息区另有一个「删除当前歌曲」按钮**（危险色，确认弹窗），走 `remoteDelete` / `localDelete` + `remove` 同步移除，并向父页抛删除事件刷新列表。顶部极简与底部迷你两个形态不提供删除入口，避免误触。
- **三态组件归属**：`views/desktop/viewer/AudioPlayerView.vue` **保留**，但退化为「完整浮层」形态的视图壳（移除内部 `<audio>` 与播放状态，只读 store）；顶部极简、底部迷你是两个**新增组件**，挂在 `DesktopLayout`。不要误以为三个形态都在改 `AudioPlayerView.vue`。
- **桌面端页签移除**：`PAGE_KEYS.audioPlayer` 现在是注册页签（`desktopNav.js:103`），属迁移遗漏。搜索结果 / 最近更新点击音频改为弹**完整浮层**，不再开页签；同步移除 `desktopNav.js` 的该条注册与 `goTo(audioPlayer)` 调用。
- **移动端**：前台全屏播放页 + 后台通知栏/锁屏控制，没有三态切换（形态切换是桌面端概念）。
- **prev 行为**：统一为播放超过 5 秒按「重播当前」处理，否则切上一首（取移动端现有值，桌面端原为 3 秒）。

### 两端功能差异（统一 store 的能力边界）

统一 store 提供完整能力，但两端 UI 取舍不同，实现时不可假设两端都有入口：

| 能力 | 桌面 | 移动端 | 说明 |
|---|---|---|---|
| 播放 / 切歌 / 进度 / 模式 | 有 | 有 | 两端一致 |
| 删除源文件 | 有 | 有 | 走 `remoteDelete` / `localDelete` + `remove` |
| 移出播放列表（不删源文件） | 有 | 有 | 只调 `remove` 同步原生队列，不动文件 |
| App 内音量滑块 / 静音 | 有 | 无 | 移动端用系统音量，bridge 无音量命令，勿在移动端 UI 加音量控件 |
| 收藏 | 有 | 无 | 桌面端 `nas.audioFavorites`，移动端无收藏入口 |
| 定时关闭 | 无 | 有 | 移动端原生计时；桌面端当前无入口，若将来加则用前端 `setInterval`（桌面窗口失焦不节流） |
| 三态形态切换 | 有 | 无 | 形态切换是桌面端概念 |

### 持久化

两端都要恢复「上次队列与进度」，但**不自动播放**——冷启动直接出声体验差，且会被 WebView 自动播放策略拦截。用户点播放后从恢复的进度继续。

- **桌面端**：localStorage 存 `{ queueId, tracks, index, position, mode, form, volume, muted }`。收藏沿用现有 `nas.audioFavorites`。启动时恢复队列与进度到 store，`playing` 恒为 false。
- **移动端**：原生侧用 SharedPreferences 存 `{ queueId, tracks, index, position, mode }`。在 `pause` / `stop` / `next` / `prev` / 服务销毁时写入当前 position（不做每秒写盘）。冷启动原生先恢复队列到内存（不启动服务、不显示通知），前端 attach 拿到 `queueId` 一致则不重新 load；用户点播放再启动服务与通知。
- **URL 持久化安全性**：远端 Df 直链无鉴权、不过期，可安全持久化；本地路径恢复时校验文件仍存在，已删除的跳过或降级为下一首。
- **定时关闭不持久化**：进程被杀即取消，冷启动不恢复定时状态。

### 文案与快捷键

- **命名规范**：统一按「模块 + 应用 + 资源」三段式，与 `app.notes.title`（`app/zh-CN.js:14`）一致。音频播放器为应用，所有文案走 `app.audioPlayer.*`，归入 `app` 命名空间，不再分散在 `files.audioPlayer.*` 与 `viewer.*`。
- 把现有 `files.audioPlayer.*`（移动端）与 `viewer.audioTitle/audioCount/playMode*/favorite*/volume/nowPlaying/paused/deleteTrack*` 等音频文案合并到 `app.audioPlayer.*`，三语（zh-CN / zh-TW / en）一次性补齐，删除旧 key，两端视图与 store 同步改引用。
- 桌面端 `Ctrl+K` 全局搜索已占用（`DesktopLayout.vue:51`），播放器不新增全局快捷键，避免与输入框冲突。
- 浏览器预览（`npm run dev`）无 Tauri API，统一 store 保留无桥接时的本地 `<audio>` 分支，路径判断沿用现有 `!("__TAURI_INTERNALS__" in window)` 逻辑。

## 二、三条铁律

1. **单一引擎**：原生是播放状态的唯一真相源。切到原生后必须卸载 WebView 的 `<audio>`，禁止两份音频同时播。
2. **队列只 load 一次**：`load` 只在换歌单时调用。切页面 / WebView 重建只做 attach（`queryState`），不重新 load，否则会重建 ExoPlayer + 重新缓冲导致卡顿。
3. **相对指令**：控制命令一律发相对动作（`next` / `prev` / `toggle`），避免 WebView 重建后 index 快照过期导致跳错。唯一例外是用户显式点歌列表项，此时用 `select` 指定序号，且发送前后端状态立即由原生回推覆盖。

## 三、通道

| 方向 | 对象 | 形式 |
|---|---|---|
| 前端 → 原生 | `window.__nasAudio` | 注入的 JS Interface，每个方法收 0~1 个 JSON 字符串参数 |
| 原生 → 前端 | `window.__nasAudioState(json)` | 前端挂载的全局回调，原生用 `evaluateJavascript` 调用 |

前端侧对上层 store 屏蔽 bridge 细节：桌面端无 `__nasAudio` 时走本地 `<audio>` 分支，Android 有则走 bridge 分支。

## 四、命令集（前端 → 原生）

| 命令 | 参数 | 时机与说明 |
|---|---|---|
| `load` | `{ queueId, tracks, index, mode }` | 换歌单时调用**一次**。`queueId` 由前端生成并持久化，用于 attach 时比对。`tracks` 见数据结构。 |
| `play` | — | 显式播放；同时启动前台服务与通知。 |
| `pause` | — | 显式暂停；写入 position 快照。 |
| `toggle` | — | 播放/暂停切换，UI 按钮统一走此命令。 |
| `next` | — | 下一首（相对）。顺序末尾 / 单曲重播 / 随机不重复 / 列表循环回首位由原生按统一枚举实现。 |
| `prev` | — | 上一首（相对）。播放超过 5 秒回到开头，否则切上一首。 |
| `select` | `{ index }` | 用户显式点击歌单项时切换到指定序号；这是唯一允许绝对定位的命令，不用于普通播放控制。 |
| `seek` | `{ position }` | 跳转到指定毫秒。 |
| `setMode` | `{ mode }` | 播放模式，见枚举。 |
| `remove` | `{ index }` | 从播放队列移除指定项（**删除源文件**与**仅移出列表**两种操作都要调），原生就地摘除并刷新通知元数据，不重建播放引擎。 |
| `setTimer` | `{ mode, seconds }` | 移动端命令：定时关闭放原生计时，避免 App 退到后台 JS 定时器被节流。`mode` 为 `""`/`current`/`minutes`，`seconds` 仅分钟模式有效。桌面端当前无定时 UI，不调用此命令。 |
| `queryState` | — | 请求原生回推当前状态，用于 attach 与进度拉取。 |
| `stop` | — | 停止播放、移除通知、关闭前台服务、abandon 音频焦点、清除 position 快照。 |

删除曲目采用**同步移除**：前端 `remoteDelete` / `localDelete` 成功后立即调 `remove`，原生就地摘除队列项并刷新通知，不重新 `load`（避免重建引擎与进度丢失）。

命令都由前端 `api/index.js` 内的薄封装调用，包 try/catch：桥接失败不应阻断 UI（桌面端无此对象属正常）。

## 五、状态回传（原生 → 前端）

### 推送时机

- 状态变化即时推：`play` / `pause` / `next` / `prev` / `select` / `seek` / `setMode` / `remove` / `setTimer` / `ended` / 播放出错。
- 进度不高频推：前端用 1 秒定时器调 `queryState` 拉取，UI 刷新节奏由前端掌控，避免每秒 `evaluateJavascript`。

### 状态字段

| 字段 | 类型 | 说明 |
|---|---|---|
| `queueId` | string | 当前队列标识；为空表示原生无播放。attach 时比对。 |
| `index` | number | 当前曲目序号。 |
| `position` | number | 当前进度，毫秒；前端 store 换算为秒。 |
| `duration` | number | 时长，毫秒；未知为 0，前端 store 换算为秒。 |
| `playing` | boolean | 是否播放中。 |
| `mode` | string | 播放模式枚举。 |
| `timerMode` | string | 定时模式，空串 / `current` / `minutes`。 |
| `timerRemaining` | number | 定时剩余秒数，仅分钟模式有效。 |
| `error` | string | 播放出错码（如网络中断、源不可达），空串表示正常。Df 直链无鉴权、不过期，不存在签名失效场景。 |

**单位约定**：原生 ExoPlayer 的 `position` / `duration` / `seek.position` 都是毫秒，`window.__nasAudioState` 原样回推毫秒；前端统一 store 的 `position` / `duration` 与 `formatTime()` 使用秒。因此 `applyRemoteState()` 收到状态后除以 1000，`seek()` 经 bridge 下发前乘以 1000。桌面端 localStorage 快照按秒保存，原生 SharedPreferences 快照按毫秒保存，二者不要混用单位。

通知栏 / 锁屏先使用默认音乐图标，不传封面。歌名由原生从 `load` 的 `tracks` 自行持有，不回推给前端。

## 六、数据结构

### Track（`load.tracks[]`）

| 字段 | 类型 | 说明 |
|---|---|---|
| `name` | string | 曲名，通知栏 / 锁屏展示。 |
| `url` | string | 播放地址。远端由前端 `remoteDownloadUrl(id)` 解析成完整直链（Df，无需鉴权）；本地为真实路径。 |
| `local` | boolean | 是否本地文件。本地由原生持 `MANAGE_EXTERNAL_STORAGE` 直接读。 |

> 删除凭证（`resId` / `deletePath`）不进 bridge——删除仍在前端页面侧调用 `remoteDelete` / `localDelete`，原生不参与。
> 封面字段暂不定义——通知栏先用默认图标，后续若做封面再扩展 `Track.cover`（传 URL 或路径，不传 base64）。

### 播放模式枚举

见「一、两端共用决策」。四端（桌面 store / 桌面浮层 / 移动 store / 原生）统一使用同一组枚举值。

## 七、attach / queryState 流程

播放器页激活或 WebView 重建后，前端按此流程恢复 UI，全程不重建播放引擎：

1. 前端挂载 `window.__nasAudioState`，把回推状态写入 store。
2. 调 `queryState()`。
3. 原生回推状态（含 `queueId`）。
4. 前端比对 `queueId`：
   - 与本地一致 → 只更新状态字段，不 load。
   - 不一致或为空 → 用当前预览请求调 `load(newQueue)` 开始新播放。
5. 之后状态变化由原生即时推，进度由前端每秒 `queryState` 拉取。
6. 冷启动场景（持久化恢复）：原生已从 SharedPreferences 恢复队列但服务未启动，`queryState` 回推的 `queueId` 与前端 localStorage 恢复值一致 → 只 attach 不 load；用户点播放时再走 `play` 启动服务。

## 八、边界与错误处理

- **WebView 重建**：Activity 被回收后前端 store 丢失，靠 attach 流程从原生恢复；控制命令用相对指令，不依赖前端快照的 index。
- **音频焦点**：只在服务 start / stop 时 request / abandon，页面切换绝不触碰，避免来电闪避逻辑被干扰。
- **后台计时**：定时关闭放原生 `CountDownTimer` / `Handler`，不使用 JS `setInterval`（WebView 退到后台会被节流）。
- **自签 HTTPS**：原生 ExoPlayer 默认不信任用户 CA，需复用 `network_security_config.xml` 或自定义 TrustManager，否则自签服务音频无法播放。
- **通知权限**：Android 13+ 动态申请 `POST_NOTIFICATIONS`；Android 14+ 声明 `FOREGROUND_SERVICE_MEDIA_PLAYBACK` 与 `foregroundServiceType="mediaPlayback"`。
- **通知栏点击行为**：点通知内容区通过 `PendingIntent` 回到 `MainActivity` 并打开全屏播放页（复用现有 `PAGE_KEYS.audioPlayer` 作为移动端页面 key，与桌面端移除页签注册不冲突）；播放/切歌按钮由 MediaSession 的 `MediaButtonReceiver` 处理，不经过 WebView。

## 九、实施落点

| 层 | 文件 | 职责 |
|---|---|---|
| Kotlin | `MainActivity.kt` 的 `__nasAudio` Bridge + `AudioPlaybackService.kt` | 命令入口、MediaSession、ExoPlayer、前台通知、定时、持久化、状态回推 |
| Manifest | `AndroidManifest.xml` | 服务声明、媒体播放前台服务类型、权限 |
| Rust | `plugins/` 下音频插件（如需从 Rust 触发原生能力） | 仅当 Tauri 命令侧需要时新增；纯 WebView↔Kotlin 桥接无需 Rust 参与 |
| 前端 | `src/composables/useAudioPlayer.js`（统一 store）+ `src/api/` 薄封装 | 平台分派、bridge 调用、状态订阅、持久化、相对指令 |
| 前端 | `src/desktopNav.js` | 移除 `PAGE_KEYS.audioPlayer` 页签注册 |
| 前端 | `src/layouts/DesktopLayout.vue` | 顶栏搜索左对齐缩短、挂播放器 |
| 前端 | `views/desktop/viewer/AudioPlayerView.vue` | **保留**，退化为「完整浮层」形态的视图壳：移除内部 `<audio>` 与播放状态，只读 store；保留删除按钮与确认弹窗 |
| 前端 | 新增顶部极简 / 底部迷你组件（如 `AudioTopbarPlayer.vue` / `AudioMiniPlayer.vue`） | 两个新形态的视图壳，挂在 `DesktopLayout`，只读 store |
| 前端 | `components/FilePreviewOverlay.vue`、`views/desktop/doc/DocLibraryView.vue` | 音频预览分支继续复用 `AudioPlayerView.vue`，但由 props 传值改为写 store + 打开浮层 |
| 前端 | `views/mobile/viewer/AudioPlayerView.vue` | 退化为 store 的视图壳，移除内部 `<audio>` 与播放状态，保留删除入口与定时菜单（定时改调 store） |
| 前端 | `src/i18n/messages/app/{zh-CN,zh-TW,en}.js` | 音频文案按 `app.audioPlayer.*` 三段式统一、合并旧 key、三语补齐 |
