# 老版本兼容代码索引

本文件登记为 Android 11 / WebView 83（Chromium 83）等老环境所做的样式与交互兼容。
目标是把补丁集中、可检索、可整体移除，避免散落在业务代码里变成"祖传魔法"。

## 标记约定

| 标记 | 用途 | 剥离方式 |
| --- | --- | --- |
| `/* @compat-block[webview83] ... /* @end-compat */` | A 类：可整体移除的 CSS 规则块 | `LEGACY_COMPAT=0` 时由 `scripts/compat/strip-compat-css.mjs` 自动删除 |
| `/* @compat[webview83] ... */` / `// @compat[...]`（单行） | 散落在组件内、需人工确认的兜底（如显式 `flex-direction`、原生桥） | 按标记检索后逐条删除（不参与自动剥离） |
| `/* @compat-keep[webview83] ... */` | C 类：由兼容引出但已成全站基线的代码，不建议移除 | 不参与自动剥离 |

检索命令：`grep -R "@compat" src scripts vite.config.js src-tauri/gen/android`

## 构建开关

```bash
npm run build                  # 默认：启用全部 A 类兼容
LEGACY_COMPAT=0 npm run build  # 关闭 A 类兼容（关 polyfill、恢复 Vite 默认 target、剥离 @compat CSS 块）
```

开关只影响 A 类（WebView 版本兼容）；B 类（Android 平台交互适配）始终启用。
升级最低支持 WebView 前，先用 `LEGACY_COMPAT=0` 打包并在目标机型验证，再按下方步骤真正删除。

## 兼容点清单

### A 类：纯 WebView 83 兼容（目标移除）

| 兼容点 | 原因 / 缺失特性 | 代码位置 | 移除条件 |
| --- | --- | --- | --- |
| 构建目标降级 | Vite 默认 baseline 为 Chrome 111+，老 WebView 解析新语法白屏 | `vite.config.js` `build.target: "chrome83"` | 最低 WebView ≥ 111 或用户端不再有老系统 |
| Flex gap 转子元素 margin（`@supports not (gap: 1px)` 回退） | Chromium 84 才支持 flex `gap`，83 下间距全部消失；保留原生 `gap`，仅老 WebView 命中 margin 回退 | `scripts/compat/postcss-flex-gap-polyfill.mjs`、`vite.config.js`、`src/styles/main.css` 的 `.sc-page__body--fill > .toolbar` 兜底 | 最低 WebView ≥ 84 |
| 焦点框 reset | Chromium 86 才支持 `:focus-visible`，83 下点击按钮残留黄/橙焦点框 | `src/compat/legacy-webview.css` | 最低 WebView ≥ 86 |
| 安全区变量兜底 | 旧 WebView 不提供 `env(safe-area-inset-*)` | `src/compat/legacy-webview.css` 的 `--safe-*` 默认值、`main.css` 的 `--inset-*` 中 `var(--safe-*, 0px)` 兜底；原生注入桥见 B 类 | 最低 WebView ≥ 93 且宿主不再 edge-to-edge |
| 组件内显式 flex 容器声明 | 供 flex gap polyfill 跨规则识别（5 处 `:deep()` / 跨文件选择器） | `RichTextEditor.vue`、`LogsView.vue`、`SecretLockCard.vue`、双端 `ImageViewerView.vue` | 移除 polyfill 后可顺手清理 |
| 扫码框尺寸与配色兜底 | `aspect-ratio`（Chrome 88+）、`color-mix()`（Chrome 111+）、`min()`（Chrome 79+）老 WebView 不支持，会导致扫描框无高度/无边框 | `ScScanner.vue` 的 `.sc-scanner__frame` / `.sc-scanner__error`（`@compat[webview83]`） | 最低 WebView ≥ 111 |

### B 类：Android 平台交互适配（升级 WebView 后仍需保留）

| 兼容点 | 原因 | 代码位置 | 移除条件 |
| --- | --- | --- | --- |
| 软键盘高度与光标跟随 | Android WebView 直到 M139 才支持「IME 调整视觉视口」，M83 下视觉视口固定；MIUI + edge-to-edge 下 `adjustResize` 也未必真正收缩 WebView，需原生实测可见显示帧直接收缩 `android.R.id.content` 布局高度 | `AndroidManifest.xml`（`adjustResize`）、`MainActivity.kt`（`installKeyboardInset` / `--ime-height` / 键盘态 `--inset-bottom` 归零）、`src/compat/insets.js`、`src/compat/useKeyboardInset.js`、`ScFullscreenDialog.vue`、`AppNotesView.vue` | 最低 WebView ≥ 139 且各编辑器无需手动跟随光标 |
| 原生安全区注入 | edge-to-edge 下 WebView 视口覆盖系统栏，且旧 WebView 无 `env()` | `src/compat/insets.js`、`MainActivity.kt`（`InsetsBridge` / `applyInsets`，写入 `--safe-top/bottom/left/right`）；贴边浮层统一用 `--inset-*`（`ScFab` / `ScActionSheet` / `ScSwipeHint` 等） | 宿主不再使用 edge-to-edge |
| 状态栏主色与浅色图标 | MIUI / 部分 ROM 不尊重 `statusBarColor`，需与 ScAppBar 同色透出 | `MainActivity.kt`（`applySystemBarAppearance`）、`themes.xml` | 不再需要兼容非标准 ROM |

### C 类：设计基线（不建议移除）

| 基线 | 说明 | 代码位置 |
| --- | --- | --- |
| `.sc-fill` + `#app` 100% / relative | 全站统一的铺满型页面与遮罩定位根；四物理属性替代 `inset` 简写，被 20+ 处引用 | `src/styles/main.css` |
| 全屏弹层留在页面 DOM 树内（不用 `Teleport`） | 父组件 scoped `:deep()` 覆盖样式依赖 DOM 祖先链 | `ScDialog`、`ScActionSheet`、`ScDrawer`、`ScFullscreenDialog`、`ScScanner`、`MobileDocViewer`、`FilePreviewOverlay` 等；贴边提示 `ScSwipeHint` 例外（`<Teleport to="body">`，无 `:deep()` 依赖） |

## 已知局限与注意事项

- **flex gap polyfill**：回退规则包在 `@supports not (gap: 1px)` 内，支持 `gap` 的浏览器（桌面 WebView2、Chromium 84+ WebView）完全走原生实现、不受以下局限影响；仅 WebView 83 回退分支：`flex-wrap: wrap` 时交叉轴间距加在全部子元素上、由容器负 `margin-bottom`（纵向排布为 `margin-right`）抵消，避免 `align-items: center` 下末尾子元素错位；容器负外边距在「wrap 容器自身又是纵向 flex 容器子项」时会缩小其外边距盒，可能让滚动容器多出幽灵溢出（`main.css` 已对 fill 内容区底栏与其嵌套 `.toolbar-group` 兜底）；行末非最后一个子元素仍多出主轴 `margin-right`；子元素已有同方向 `margin-*` 可能被生成规则覆盖；CSS `order` 重排时 `:first/:last-child` 按 DOM 顺序计算。移除插件后自然消失。
- **`useKeyboardInset`（B 类）**：`adjustResize` 正常时 `--keyboard-height` 保持 0、仅 `keyboardOpen=true` 供便签隐藏排版工具栏（页面边距始终保持常态，不随键盘收紧）；老 ROM 上布局视口未收缩时才按 `visualViewport` 差值或原生 `--ime-height` 抬底。桌面端窗口缩小时 `keyboardOpen` 仍可能变为 `true`，但 `--keyboard-height` 保持 0，不会抬底。全局 `input` 监听在键盘态合并到下一帧用镜像元素测量 textarea 光标位置（同步布局），需避免在高频输入路径追加同步调用。
- **`--ime-height` 与 `--inset-bottom`**：`--safe-bottom` 始终保存真实导航栏高度；键盘可见时 `applyInsets()` 仅把 `--inset-bottom` 内联覆盖为 0（收起时 `removeProperty` 恢复 CSS 的 `max(env(), --safe-bottom)`），隐藏 `ScFullscreenDialog` 等原本为导航栏预留的底部避让区，避免露出空白。`--ime-height` 供前端判定 `keyboardOpen`，仅在布局视口未收缩时才作为 `--keyboard-height` 兜底（收缩生效时 `--keyboard-height` 保持 0，避免重复抬底）。`installKeyboardInset` 键盘态把 `android.R.id.content` 的 `layoutParams.height` 设为可见显示帧的 `rect.bottom`（WebView 的 `padding` 不参与内容视口计算，无法让 `window.innerHeight` 减小；edge-to-edge 下 content 顶边为 0，`rect.top` 是状态栏高度、不可扣除），使 content 底边正好落在键盘上沿；收起时恢复原始高度，与系统 `adjustResize` 幂等。可见帧底边在无键盘时刷新，content 原始高度仅首次无键盘时捕获一次（`MATCH_PARENT` 同为 `-1`，不能用 `<0` 判断是否已捕获，否则键盘态的收缩高度会被当成基线导致收起后无法还原）。
- **状态栏图标固定浅色**：依赖 `src/palettes.js` 的 5 个主色均为深色；若新增浅色主色，需同步改 `MainActivity.applySystemBarAppearance` 的 `isAppearanceLightStatusBars`。
- **启动异常兜底**：`index.html` 的 `#boot-error` 仅用于应用未挂载时展示启动失败；`main.js` 挂载成功后会主动收起，避免非关键资源加载失败永久遮挡界面。
- **安全边界**：`MainActivity.applyInsets()` 只拼 Float 系统 insets / density，`ThemeBridge.apply()` 的 `accent` 经 `Color.parseColor` 且捕获异常；`#boot-error` 用 `textContent` 输出错误文本，均无脚本/HTML 注入面。
- **隐藏而非删除的能力**：管理应用界面已隐藏「重置统计」入口，但 `useQuickEntries().resetUsage` 与 `quick.manager.resetUsage` / `confirmUsage` 文案保留，便于后续恢复或统一清理。

## 后期移除步骤

1. `LEGACY_COMPAT=0 npm run build`，在最低支持机型上回归启动页、绑定页、对话框、列表间距、按钮焦点、状态栏与安全区。
2. 确认无回归后删除 A 类：
   - 删除 `src/compat/legacy-webview.css`、`scripts/compat/`；
   - `vite.config.js` 移除 `flexGapPolyfill` / `stripCompatCss` 与 `LEGACY_COMPAT` 开关，`build.target` 恢复默认；
   - `src/main.js` 移除 `legacy-webview.css` 引入；
   - 按 `@compat[webview83]` 逐条清理组件内 5 处显式 `flex-direction`；
   - `MainActivity.kt` 删除 `InsetsBridge` 与 `applyInsets()`（仅当 B 类也已不需要时），同时把 `ScFab` / `ScActionSheet` / `ScSwipeHint` 的 `--inset-*` 还原为 `env()`。
3. 删除 `docs/compat.md` 或归档为历史记录。
