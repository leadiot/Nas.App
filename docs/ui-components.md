# Sc 界面组件体系规范

本项目不使用 Element Plus 等第三方 UI 框架，而是自建一套以 `sc` 为前缀的组件与样式体系。
前缀**同时用于组件名（`ScXxx`）和 CSS 变量名 / 类名（`sc-*`）**，参照 Element Plus 的组织方式、
Android 的语义色命名，做到一套组件、两端（桌面 / 移动）复用，靠样式做外观差异化。

## 1. 分层与职责

```
src/styles/tokens.css     sc-* 结构令牌（表面/前景/描边/圆角/间距/字号/动效）
src/palettes.js           主题色与强调色令牌由两组种子派生，注入 <style>
src/components/Sc*.vue    sc 组件（页面壳 / 基础控件 / 平台专属）
src/components/ScDemo.vue 组件预览台（开发期 /sc-demo.html）
src/views/common/scExamples/  应用内组件示例页（每个组件一个独立示例 SFC）
```

- **令牌层**：`tokens.css` 只定义静态结构令牌，并以旧变量为来源（`--sc-surface: var(--panel)`），
  保证新旧组件在同一主题下配色一致；主题色令牌 `--sc-primary*` / `--sc-on-primary` 与强调色令牌
  `--sc-highlight` / `--sc-highlight-soft` 在 `palettes.js` 中分别由 `paletteSeeds` / `highlightSeeds`
  派生，运行时覆盖 `main.css` 的兜底值（旧变量 `--accent*` / `--brand*` / `--sc-secondary*` 已移除）。
  用户可在设置中独立选择两色，色相环最小夹角 < 60° 的选项禁用，切换主题色导致冲突时自动避让（`resolveHighlight`）。
- **Android 单向映射**：原生 `colors.xml` 用 `primary_500` / `text_primary` 等语义键，
  `syncNativeTheme()` 把主题色与强调色种子传给壳层（payload 带 `accent` / `brand` / `highlight`），
  原生自行派生其余颜色；Web 侧不反向读取原生颜色。

## 2. 命名与令牌

| 用途 | sc 令牌 | 对齐的 Android 语义 | 旧别名 |
| --- | --- | --- | --- |
| 页面背景 | `--sc-background` | background | `--bg` |
| 卡片/表面 | `--sc-surface` / `--sc-surface-variant` | surface | `--panel` / `--panel-alt` |
| 主文字 | `--sc-on-surface` | text_primary | `--text` |
| 次文字 | `--sc-on-surface-variant` | text_secondary | `--text-soft` |
| 弱提示 | `--sc-on-surface-hint` | text_hint | `--muted` |
| 主题色（顶栏与交互控件共用） | `--sc-primary` | primary | — |
| 主题色前景 | `--sc-on-primary` | onPrimary | — |
| 强调色 | `--sc-highlight` / `--sc-highlight-soft` | — | — |
| 描边 | `--sc-outline` | border_color | `--border` |
| 错误/成功/警告 | `--sc-error` / `--sc-success` / `--sc-warning` | error/success/warning | `--danger` 等 |

新增组件一律使用 `sc-*` 令牌，不直接写死颜色；圆角/间距/字号/阴影用 `--sc-radius-*` /
`--sc-space-*` / `--sc-font-*` / `--sc-shadow-*`。

## 3. 组件清单

### 页面壳：`ScPage` + 宿主 chrome（`ScAppBar` / `ScNoticeBar`）

**分层原则**：全局状态归宿主，页面外观归页面；页面只「声明」，宿主只「摆放」。

- `ScPage`：内容页壳。桌面渲染文档式页头（标题 / 副标题 / 操作区 / 面包屑）+ 内容区 + 底栏；
  移动端只负责内容区与 `layout`，并通过 `usePageMeta` 注册 `title / back / actions / segments / layout`。
- `MobileLayout`（宿主）：按 `pageMeta` 在页面之上渲染一次 `ScAppBar`（品牌色顶栏）
  → `ScNoticeBar`（全局持续状态通知）→ 分段栏 → 页面容器 `.host-body` → 底栏。
  顶栏不参与页面滚动，通知条位于顶栏正下方、参与布局、由 appbar 统一处理 `inset-top`。
- `ScDemo` / `PageExample` 等独立预览显式传 `platform`，不向宿主注册，自行组合 `ScAppBar` 模拟宿主。

**元数据来源**（`src/composables/pageMeta.js`）：
- 静态默认值：`mobileNav.js` 的 `MOBILE_PAGES[key].meta` —— `chrome: "none"`（沉浸式查看器，
  宿主让出全部 chrome）、`padding: true`（未用 `ScPage` 的遗留页，宿主补内边距），缺省即宿主默认。
- 运行时覆盖：`ScPage` 的 `usePageMeta`；只认「已激活且 `ownerKey === currentPage.key`」的注册项，
  KeepAlive 缓存页 `onDeactivated` 让出 owner（激活时固化 key，避免旧页误清新页注册）。
- 动态标题：`setMobileTitle()` 写入 `pageTitleOverride`，`selectSection / selectPage / goBack` 清空。
- 全局通知：`useGlobalNotices` 的 `globalNotices`（`session.offline` 派生 + `pushNotice`），
  与 `ScToast`（瞬时浮层）分工：通知条是常驻状态，页面零感知。

**页面级业务态通知范式**（`views/mobile/local/FoldersView.vue`）：同步闸门暂停提示不在页面
内容区自绘横幅，而是 `watch(gateBanner)` → `pushNotice({ id: "sync-gate", message })`；
文案随轮询 / 语言切换由 watch 重新注册，`onDeactivated` / `onBeforeUnmount` 调用
`dismissNotice(id)` 撤销，避免 KeepAlive 缓存页把状态带到其它页面。新增同类持续状态提示
沿用此模式，不要再往 `.sc-page__body` 里塞 `<p class="notice">`。

`ScPage` props：
- `title`：页面标题（**方案 A：每页显式传入**；移动端留空时回退动态标题 / 导航标题）。
- `description`：桌面副标题。
- `back`：是否显示返回按钮；不传则移动端二级页自动显示。点击由宿主走
  `consumeBack()` → `goBack()` → `selectSection()`，与系统返回键同语义、不会变成死按钮。
- `layout`：`normal | fill | flush | immersive`，**页面内边距的唯一来源**。
  移动端根级 `gap` 恒为 0：`normal` 的间距来自 `.sc-page__body` 的 padding，
  `fill`/`flush`/`immersive` 的 body 无内边距，列表页在 `ScPanel` 滚动层上给内边距（不叠加）。
  **卡片型列表用 `layout="fill"` + `ScPanel surface`**，不要用 `flush` 再靠 `body-class` 补内边距。
- `fill`：等价于 `layout="fill"` 的便捷写法（15 处列表页 / 示例在用）。
- `platform`：`desktop | mobile`，强制外观（预览用），留空按 `isMobile()` 自动判定。
- `segments` / `activeSegment` / `useNavSegments`：分段数据注册给宿主渲染，不传自动读当前分区。
- `bodyClass`：附加到**内容区**的 class（迁移页保留原内容布局样式）。

槽：`#actions`（操作区；桌面在页头、移动端由宿主 `ScAppBar` 渲染）、`#body`、
`#footer`、`#breadcrumb`（桌面面包屑）。

职责边界：`ScPage` 只管内容排版与整体布局，不自持顶栏、不渲染全局通知；
不接管 touch 手势（左滑交给 `ScSwipeRow`），不渲染弹层（卡片交给 `ScDialog`，
全屏 Activity 风格窗口交给 `ScFullscreenDialog`）。
旧的 `ownAppbar`、`FLUSH_PAGE_KEYS`、`#mobile-appbar-actions` Teleport 与
`.mobile .view` 全局边距规则均已删除。

### 内容容器：`ScPanel`
建立从外到内的高度链路，实现「头部固定 / 数据区铺满并内部滚动 / 底部固定」的列表页骨架。
需放在 `ScPage` 的 body 内，且 body 有确定高度（`layout="fill"`，或 `layout="flush"` + `fill`）。
卡片型列表（便签）用前者，并在 `:deep(.sc-panel__body)` 上补内边距与 `position:relative`
（供绝对定位空态居中）；FAB 等 fixed 元素放在 `ScPanel` 外。

- `surface`：开启白色表面（`--sc-surface`），全宽列表页白底贴边用；透明时作纯布局容器。
- 槽：`#header`（固定头部，面包屑 / 工具栏 / 筛选）、默认槽（数据主体，
  `flex:1 + min-height:0 + overflow-y:auto`，**唯一滚动承载层**）、`#footer`（固定底部，批量操作 / 返回上层）。

职责边界：**背景与边框归 ScPanel 不归 ScList**——ScList 保持透明，只渲染行与分隔；
高度与滚动只在 ScPanel 的 body 上发生，避免页面与列表双层滚动。

### 路径导航：`ScBreadcrumb`
统一文件 / 目录层级的路径展示，替换移动端原先三套手写面包屑（同步文件 `.ms-crumbs`、
文档库 `.dl-crumbs`、远端空间全局 `.crumbs` + `.mr-crumbs`）。

- `items`：`[{ label, index, current?, disabled? }]` **完整层级**，调用方无需预先折叠；
  `label` 由调用方翻译好（含首层文案），`index` 点击时原样经 `@select` 回传；
  `current` 是不可点当前层（加粗 + `aria-current="page"`），`disabled` 是调用方自行禁用的项。
  移动端远端空间页首级固定显示当前空间名（「设备 / 公共 / 私密」，与首页入口一致），
  根目录（仅一级）也显示该项作为空间标识与回根锚点；其余页面首级仍为「根目录」。
- **中间层级折叠内聚在组件**：`items` 数量超过 `maxItems`（默认 `3`）时保留
  「首级 + `gapLabel`（默认 `…`）+ 末 `maxItems-1` 级」；默认即「首级 / … / 父级 / 当前级」，
  既能一键回根，也能快速返回上级。省略项不可点；阈值内全部显示。`maxItems="0"` 表示永不折叠。
  `useDocLibrary` / `useRemoteExplorer` 已删除各自的 `gap` 折叠分支，只返回完整层级映射；
  同步文件页本地栈也直接透传。折叠规则只有一处，避免双重折叠。
- `separator`（默认 `/`）与 `ariaLabel` 可配，`class/style/aria-*` 经 `$attrs` 透传。
- **首尾扩展点**：`leading` / `trailing` 两个具名插槽分别摆在最前 / 最后，供调用方按需放
  「返回上级 / 回根目录」等按钮。组件只提供位置与 `.sc-breadcrumb__nav` 统一样式
  （尺寸 + 命中区 + 禁用态，全局块以命中插槽内容），**图标、文案、点击目标由调用方决定**——
  首页=回目录根、返回=回上级均属目录级语义，不在组件内聚。当前业务页未使用这两个插槽：
  回根目录由首级路径项承担，返回上级由底部「返回上层」按钮 / 系统返回键承担；插槽作为通用
  扩展点保留，示例页有演示。
- **职责边界**：组件管层级标签、折叠、分隔符、横向滚动与状态色；背景、内边距、描边仍由
  外层容器负责——移动端是 `ScPanel #header`（页面自管 padding / 描边），桌面端是
  `.browser-location`（保留边框 + 内灰底），避免把页面布局写死在组件里。
- **迁移范围（已全覆盖）**：移动端同步文件 / 文档库 / 远端空间 3 处用默认折叠；
  桌面同步文件、远端 Device / Public / Secret 3 页与 `SyncFolderEditor` 远端目录选择弹窗
  保留原有「完整层级不折叠」行为（`max-items="0"`）——这些页允许点击任意中间层级回跳，
  折叠会让中间层不可达。全局旧 `.crumbs/.crumb/.crumb-sep` 样式已删除。

### 基础控件
- `ScButton`：`type`（default/primary/success/warning/danger/info）、
  `variant`（solid/plain/text/link/on-primary）、`size`、`icon/round/circle/dashed/block/loading/disabled`、
  `nativeType`（表单提交用 `native-type="submit"`）。
  `icon` 为等宽方形图标按钮（30px / 6px 圆角），对齐旧 `.icon-btn`，可叠加 `variant="text"` 去描边；
  移动端由 `mobile.css` 的 `.mobile .sc-button--icon.sc-button` 放大到 36px。
  `variant="link"` 为行内文字链接（继承字号、hover 下划线，替代旧 `.link-btn`）；
  `variant="on-primary"` 为主色底透明圆形按钮（40×40、`--sc-on-primary` 前景，替代旧 `.appbar-btn`，
  用于移动顶栏 `#actions` 与 `ScAppBar`）。
  **全项目 274 处 `class="btn*"` 已迁移**：`btn-primary`→`type="primary"`、
  `btn-danger`→`type="danger"`、`btn-block`→`block`、`btn-plain`→`variant="plain"`、
  `btn-small`→`size="small"`、`btn-round`→`round`；原 `:loading` 从无效 HTML 属性变为
  真实 prop（自动 disabled + spinner）；自定义 class 保留用于局部尺寸覆盖。
  `main.css` 的 `.btn*` 与列表页骨架 `.row-actions .sc-button.sc-button` 保留作兼容。
- `ScFab`：**悬浮操作按钮**（对齐 Nas.Android `FloatingActionButton`），移动端 app 主操作。
  右下角 `fixed` 定位（`max(16px, safe-area)` + 避开 78px 底栏与 `--inset-bottom`）、56px 圆形、
  主题色 `--sc-primary` + 白图标、阴影、26px 图标尺寸。图标走默认槽（通常 `<ScIcon name="add" />`）。
  **两种形态、同一组件（勿增实体），由 `items` / `mode` 配置**：
  - 纯按钮：不传 `items`，退化为单个 `button`；显隐（`v-if`）、`aria-label`、`disabled`、
    `@click` 全部经 `$attrs` 透传。原 `.ap-fab` 已删除；短信 / 联系人 / 便签三处即此形态。
  - 弹出菜单：传 `items`（`[{ key, labelKey | label, icon?, disabled? }]`，与 `ScPopupMenu` 同构）后
    点击主 FAB 向上弹出，选中发 `@select(key)`；`mode="menu"`（默认）是浅底描边文字菜单，
    `mode="dial"` 是 Material 速度拨号（图标圆形子按钮 + 可选标签）。展开时主图标旋转为 ×；
    再次点击 / 选中 / 点外部 / Escape / 返回键收起，关闭语义组件内聚。
    另 `defineExpose({ open })`（仅菜单模式生效），供页面从别处展开同一菜单——动态口令页
    FAB 已接入「扫码 / 快速添加 / 手动输入」三项菜单，替换原 `ScDialog` 选择列表；其空态按钮
    「暂无令牌，点击添加」复用同一菜单，通过 `nextTick(() => fab.open())` 延迟调用以避开
    组件外部点击自动关闭。
  - 定位要点：菜单形态下 fixed 锚点即包含块，弹出层是主按钮的 `absolute` 子元素向上弹
    （`bottom: calc(100% + 12px)`），不依赖父容器——这正是不能直接把 `ScFab` 塞进
    `ScPopupMenu #trigger` 的原因（后者弹出层固定向下、且 fixed 子元素会脱离其 relative 锚点）。
- `ScProgress`：**只读线性进度条**（对齐 Nas.Android `LinearProgressIndicator`），用于倒计时 /
  上传 / 存储用量等确定性进度。`value / max`（默认 0..100）算百分比，`type` 取
  `secondary`（默认，令牌页倒计时）/`primary`/`success`/`warning`/`danger`，走对应 sc 令牌；
  根元素带 `role="progressbar"` 与 `aria-valuenow/min/max`，`class/style/aria-*` 经 `$attrs` 透传。
  外观可用 CSS 变量局部覆盖：`--sc-progress-height`（默认 6px）/ `--sc-progress-track` /
  `--sc-progress-fill` / `--sc-progress-transition`（默认 `0.9s linear`，与令牌页倒计时一致）。
  组件不含外边距，间距由使用场景给出；可拖动的 range（桌面音频播放器 `.au-progress`）
  是表单控件组合，不属于本组件职责。`AppTotpView` 详情弹层已接入，原 `.totp-progress` 已删除。
- `ScSlider`：**可拖动滑杆**，原生 `input[type=range]` 的皮肤统一层，与 `ScProgress` 读写分离
  （前者是输入控件、原生 `role=slider` + 键盘操作；后者是只读 `role=progressbar` 指示器）。
  `v-model` + `min/max/step/disabled`，`variant="light"`（默认，sc 令牌）/ `"dark"`（深色播放器：
  半透明轨道 + 白滑块 + `--sc-primary` 填充）；`@input/@change/aria-*` 经 `$attrs`
  透传到原生 input，保留移动端音视频「拖动中 + 松手提交」的两阶段 seek 逻辑。
  外观可用 `--sc-slider-track / --sc-slider-fill / --sc-slider-thumb / --sc-slider-track-height /
  --sc-slider-thumb-size / --sc-slider-height` 覆盖；双引擎伪元素样式内聚在组件里。
  已替换桌面音频播放器（进度 + 音量）与移动端音频 / 视频播放器共 4 处原生 range，
  原 `.au-range` 伪元素样式与冗余的 `progressPercent/progressStyle` 状态已删除。
- `ScInput`：`v-model`（含 `.number` / `.trim`）、`clearable`、`size`、`#prefix/#suffix`；
  `clearable` 默认 `true`，有值时显示清空按钮，传 `:clearable="false"` 关闭；有值时清空按钮
  优先于 `suffix-icon`。边框内新增 `prefix-icon` / `suffix-icon` props（ScIcon 名称，槽优先），
  边框外新增 `prepend` / `append` props 与同名槽，实现 Element Plus 风格的前后置块，二者可同时使用。
- `ScInputGroup`：纯拼合容器，把相邻 `input` / `ScInput` / `ScButton` 拼成一个视觉整体。
  容器只管外观——`gap:0`、相邻 `-1px` 负边距、接缝圆角裁 0、聚焦时抬 `z-index`；
  不渲染额外 DOM 层，不接管 `v-model` / 事件 / 请求，业务留在页面。
  原生 input 用 `:focus`、`ScInput`（根 div 包 input）用 `:focus-within` 判定聚焦，两者都兼容。
  拼合规则写在**独立非 scoped style 块**：插槽内容由使用方页面渲染，不带本组件 `data-v`，
  scoped 选择器无法命中；用 `.sc-input-group.sc-input-group` 重复类名稳定压过子组件自身的
  scoped 样式。用于收敛桌面列表页 9 处重复的 `.search-group` 结构。
- `ScSelect`：原生 `<select>` 的 sc 令牌皮肤统一层，对齐旧全局 `.select`（32px 行高、描边与焦点环走
  `--sc-outline` / `--sc-focus-ring`），`size` 取 `default / large / small`。`v-model` 支持 `.number`
  / `.trim`；`items`（`[{ value, label | labelKey, disabled? }]`，`labelKey` 走 `$t`）与默认插槽
  自定义 `<option>` 二选一（槽优先）；`class` / `style` / `aria-*` / `@change` / `@mousedown` 等
  原生属性与事件经属性透传落到根 `<select>`，局部尺寸覆盖写页面 scoped `.sc-select` 规则即可。
  全项目 15 个文件中 45 处原生 `<select>` 已标准化替换，旧全局 `.select` 样式保留作兼容。
- `ScCheckbox`：**全应用列表多选的标准复选框**，统一选择图标为 `check_box` / `check_box_outline_blank` /
  `indeterminate_check_box_outline`。隐藏的原生 `input[type=checkbox]` 覆盖组件区域，保留键盘聚焦与
  无障碍语义；`v-model` 或 `:checked` + `@change`，`indeterminate`（半选，aria-checked=mixed）、
  `disabled`、`size`（默认 20px）；`$attrs`（`aria-label` / `@click.stop` 等）透传到原生 input。
  颜色走 `--sc-primary` / `--sc-on-surface-hint`，焦点环走 `--sc-focus-ring`。
  `ScTable`（表头全选含半选、行选）、移动端 5 个原生 checkbox 列表、双端 `PhotoGrid`、
  `RemoteSpaceView` / `TrashView` / `LogsView` / `PlaylistPickerDialog` 与 `ColumnSettings` 均已接入；
  表单布尔开关（`BindView` / `SyncFolderEditor` / `TextpadView` / `QuickRuleDialog`）与单选树
  `ScTreeNode`（`radio_button_*`）保持各自语义，不纳入本组件。
- `ScRadio`：sc 体系单选按钮，与 `ScCheckbox` 同构；统一选择图标为 `radio_button_checked` /
  `radio_button_unchecked`。隐藏的原生 `input[type=radio]` 覆盖组件区域，保留键盘聚焦、表单与
  无障碍语义；同 `name` 分组互斥，支持 `v-model` + `value`（分组模式发所选项 value）或
  `:checked` + `@change`（受控模式发 Boolean），可选默认插槽渲染标签文本；`disabled`、`size`
  （默认 20px）；`$attrs`（`name` / `aria-label` / `@click.stop` 等）透传到原生 input。
  颜色 / 焦点环走 `--sc-primary` / `--sc-on-surface-hint` / `--sc-focus-ring`。
  供表单式单选组使用；`ScChoiceDialog`（单选弹层，`check`）、`ScSegmented`（胶囊单选组）及
  `ScTreeNode`（整行 `<button>` 单选树，`radio_button_*`）保持各自交互形态，不嵌入本组件。
- `ScThumbnail`：**图片缩略图统一组件**，状态机 `main → fallback → failed`；主图失败且提供
  `fallback` 时先切备用地址，再失败或无地址时显示 `defaultIcon`（默认 `image`）。`src` /
  `fallback` 变化自动重置，避免列表刷新卡在旧失败态。`src` / `fallback` / `alt` / `fit`（默认
  `cover`）/ `loading`（默认 `lazy`）/ `defaultIcon` / `placeholderSize`（默认 24）/ `showLoading`
  （加载中旋转指示器，缩略图网格默认关闭避免批量闪烁）；发 `load` / `error` / `state-change`。
  根容器承载尺寸、圆角与颜色（`class` / `style` 透传），内部 `<img>` 绝对填满。
  已接入双端 `PhotoGrid`、双端 `AppPhotoLibraryView` 相册封面与双端 `HomeView` 信息条；
  双端 `ImageViewerView` 大图查看器保持独立。
- `ScAvatar`：**身份头像统一组件**，与 `ScThumbnail` 分工：前者表示「身份标识」，后者表示「内容预览」。
  内部组合 `ScThumbnail` 复用 `main → fallback → failed` 图片状态机，不重复实现 `@error` / `@load`；
  主图与备用图均失败或无地址时回退 `name` 首字符（取首个 Unicode 字符并转大写）或 `icon`（默认 `person`）。
  `src` / `fallback` / `name` / `icon` / `size`（默认 40，可传 px 或 CSS 长度，也可由外层 class / style 覆盖
  `--sc-avatar-size`）/ `shape`（`circle` 默认 | `rounded`）/ `alt` / `loading` / `showLoading`；
  转发 `load` / `error` / `state-change`。字体与图标尺寸按 `--sc-avatar-size` 等比缩放
  （0.42 / 0.5），背景与前景走 `--sc-primary-soft` / `--sc-primary`。
  已接入 `ProfilesView`、`AppContactsView`（详情与编辑态）、`AppTotpView`；
  相册人像分组封面属于内容预览，仍走 `ScThumbnail`。
- `ScSwitch`：`v-model`（Boolean）、`disabled`、`@change`；`$attrs`（`aria-label` / `name` 等）
  经 `inheritAttrs: false` 透传到隐藏的原生 checkbox，保留键盘聚焦与 `role="switch"` 语义。
  颜色 / 焦点环走 sc 令牌；尺寸由 `data-platform` 差异化（桌面 40x22 白点、移动端 44x26
  `--sc-surface` 圆点），与迁移前两端各自的 `.switch` 一致。
- `ScDialog`：`v-model:open`、`title`、`width`、`modal`（默认 `true`，`false` 时不显示遮罩 / 不阻断背景）、
  `showClose`（默认 `true`，标题栏显示关闭按钮）、`closeOnMask`（默认 `true`，模态点遮罩 / 非模态点外部关闭）、
  `draggable`（默认 `false`，按住标题栏拖动，限制在视口内）、`#header/#actions`。
  **只负责弹出对话框的一致性**（遮罩 / 标题 / 关闭 / 返回键），不接管 Activity。
  遮罩 `z-index:100`（高于 `ScFullscreenDialog` 50），
  保证「全屏编辑器 → 未保存确认」时确认框仍在窗口之上。
  全项目弹层骨架已统一到本组件：移动端 `.ap-dialog*`、桌面 / common 的
  `.dialog-mask / .dialog / .dialog-title / .dialog-actions` 均已删除，
  `main.css` 只保留 `.dialog-text / .dialog-input` 内容类。
  `mobile.css` 只保留 `.ap-field / .ap-input / .ap-select / .ap-textarea / .ap-hint` 等通用表单与提示类。
  内容较多、需要完整窗口与返回按钮的交互改用 `ScFullscreenDialog`（见「平台专属」）。
- `ScDrawer`：**侧滑抽屉（桌面平台专属）**，与 `ScDialog` 的居中卡片并列，适合整屏高度的侧边筛选 / 设置面板。
  `v-model:open` + `title`（可用 `#header` 覆盖）+ `width`（默认 `340px`）+ `placement`
  （`right` 默认 / `left`）+ `closeOnMask` + 默认槽（滚动内容区）+ `#actions`（底部操作）+ `@close`。
  只负责遮罩 / 侧栏 / 标题 / 滚动区 / 底部操作 / 关闭语义（遮罩 / 关闭按钮 / 返回键 / v-model），
  表单与业务留在页面；返回键同样由组件内 `useBackHandler` 接管，页面不要重复注册。
  遮罩 `z-index:40`（低于 `ScFullscreenDialog` 50 与 `ScDialog` 100），全 sc 令牌。
  已从桌面同步日志页「高级筛选」抽出，移动端日志页仍内联一份（形态一致，后续可收敛）。
- `ScChoiceDialog`：**单选弹层**（对齐 Android `AlertDialog.setSingleChoiceItems` / Material
  simple dialog），填「模态 + 标题 + 显示当前值 + 点击即选」这一档，与 `ScSegmented`
  （内联胶囊、无遮罩 / 无标题）、`ScPopupMenu`（锚定动作菜单、不显示当前值、选中即收起）分工。
  `v-model:open` + `title` + `items`（`{ key, labelKey | label, disabled? }`，与
  `ScSegmented` / `ScTabs` / `ScPopupMenu` 同构）+ `value`（**只读**展示当前项 key，选中项显示
  `check` 图标）+ `ariaLabel`（默认取 `title`）+ `@select(key)` / `@close`，`#actions` 默认内置
  `$t('common.action.cancel')` 取消按钮。内建 `role=radiogroup/radio`、`aria-checked` 与
  ←/→/Home/End 键盘导航（跳过禁用项）；全 sc 令牌（选中项 `--sc-primary` +
  `--sc-primary-soft`），`[data-platform="mobile"]` 加高到 44px。
  **刻意不提供 `v-model`、不改值、不自动关窗、不做相等守卫**：`chooseTheme` / `choosePalette`
  这类选择是异步写配置、失败要回滚、成功才关窗，值与显隐必须由页面掌控；点击当前项同样 emit。
  关闭语义全部交给内层 `ScDialog`（返回键 / 遮罩 / `@close`），本组件不重复注册
  `useBackHandler`。已用于移动「我的」页的外观 / 主题色 / 界面语言三处设置。
- `ScUpload`：**上传弹层**（清单 + 逐文件/整批进度 + 同名覆盖开关 + 取消），纯展示与交互原语。
  `v-model:open` + `v-model:overwrite` + `items`（`{ key, name, size, issueText?, statusText?, percent?, type? }`，
  `issueText` 非空即置灰不可上传）+ `phase`（`UPLOAD_PHASE`: `confirm | running | done`）+ `total / percent` +
  `dragging / busy / message / notice`，发 `@pick / @add / @remove / @start / @cancel / @close`。
  隐藏 `input[type=file]` 内聚在组件内，`defineExpose({ pick })` 供移动端原生选择触发；
  桌面系统对话框选择由页面在 `@pick` 中处理，拖拽高亮由页面注入 `dragging`。
  组件不感知空间、私密令牌与上传协议：远端空间由 `useUploadQueue` 按平台分流
  `remote_upload_files`（桌面路径版）与 `remote_upload_bytes`（移动字节版），
  `views/common/RemoteUploadDialog.vue` 仅做状态机到 `ScUpload` 的适配。
- `ScCard`：`hoverable`、`flush`（面板型，去内边距 / gap 并裁圆角）、`bare`（纯外壳：等价旧 `.mobile-card`，根不带 `sc-card` 类、无 display/padding/gap，默认槽不包 `.sc-card__body`，内容结构与直接子元素完全交给使用方；视觉由全局块的 `.sc-card--bare` 提供，页面自身的 `display` 类不会被 scoped 压制）、`#header/#footer`。
- `ScList` + `ScListItem`：列表容器与行。容器管滚动（`maxHeight`）、分隔（`divided`）、
  形态（`variant="rows" | "cards"`）与**内建加载态 / 空态**（`loading`/`empty`，文案可用
  `#loading/#empty` 插槽覆盖）；行管「图标 + 文案 + 尾部 + 箭头」骨架（`title/subtitle`、
  `active`、`arrow`，`#icon/#trailing/默认` 槽）。业务（图标名、打开逻辑、文案）留在页面。
  `variant="rows"`（默认）是连续行 + 通栏分隔线，行用 `ScListItem`；`variant="cards"` 是
  容器透明 + `flex column; gap:12px; padding:4px 0`，行用 `ScCard flush` 提供圆角/描边/阴影，
  此时模板不再加 `sc-list--divided`（`divided` 被忽略）。**卡片型列表不要用 `ScListItem`
  再靠 `:deep()` 覆盖成卡片**——圆角与阴影归 `ScCard`。已用于桌面首页「最近文件」、
  搜索结果列表，以及移动端便签 / 令牌 / 全部应用三个卡片列表。
- `ScTabs`：`v-model` + `items`（`{ key, label | labelKey, disabled? }`）、`ariaLabel`、
  `@change`。容器 + 行边界，只管显示 / 选中 / 发事件，不承载面板、不发起业务请求；
  内建 `role="tablist"/"tab"`、`aria-selected` 与 ←/→/Home/End 键盘导航，跳过禁用项。
  外观沿用 `data-platform`：桌面 2px 下划线，移动端纯文字变色。已用于桌面 / 移动搜索页的
  「本地 / 远端」切换（重搜副作用仍留在页面），以及 `SyncFolderEditor` 的
  基础 / 策略 / 包含 / 排除 四个编辑标签页（`items` 用 `labelKey` 走 i18n）。
- `ScSegmented`：**分段选择器**（Segmented Control，胶囊式单选组），用于筛选 / 枚举值切换，
  与 `ScTabs` 的页内选项卡（下划线）形态区分。`v-model` + `items`
  （`{ key, label | labelKey, disabled? }`，`key` 允许 `null` 作「全部」等空值项）、`ariaLabel`、
  `@change`；只管显示 / 选中 / 发事件，切换后的请求与表单联动留在页面。
  内建 `role="radiogroup"/"radio"`、`aria-checked` 与 ←/→/Home/End 键盘导航（跳过禁用项）；
  外观走 sc 令牌（容器 `--sc-outline` / `--sc-surface-variant`，选中项 `--sc-surface` + `--sc-primary`
  + `--sc-shadow-sm`），按 `data-platform` 差异化行高（桌面 28px、移动端 34px）。
  默认单行胶囊组；选项多或文案长时用 `wrap`（按容器宽度自适应分列，单列最小宽度由
  `--sc-segmented-min-col` 控制，默认 120px）或 `columns`（固定列数等宽网格，优先于 `wrap`）
  切为多行网格，按钮文案允许换行、不靠缩短文案硬塞；`v-model` / `@change` / ARIA 契约不变。
  已用于桌面待办的状态筛选、`SyncFolderEditor` 的远端节点切换与 `QuickRuleDialog` 的规则类型选择。
- `ScPopupMenu`：**锚定弹出菜单**（对齐 Android `PopupMenu`），统一承载移动 appbar
  「更多」溢出菜单与桌面工具栏下拉菜单。`items`（`{ key, labelKey | label, icon?, disabled? }`，
  `icon` 为可选能力、当前弹出菜单统一纯文字不传）、
  `align`（`start|end`，控制弹出层左右贴边）、`ariaLabel`（默认 `$t('common.field.actions')`）、
  `disabled`、`@select`；**触发形态由页面指定**：不传 `#trigger` 时渲染内置 `more` 图标按钮，
  传 `#trigger="{ open, toggle, bind }"` 时用自定义按钮，`bind` 含 `aria-haspopup` /
  `aria-expanded` / `disabled` / `onClick`，页面 `v-bind="bind"` 补齐 ARIA 与开关。
  组件只管开关 / 选中 / 发事件与关闭语义（返回键 `useBackHandler`、外部点击 `root.contains`、
  Escape 内聚），业务动作留在页面。内建 `menu`/`menuitem` ARIA 与焦点环；
  全 sc 令牌：品牌底图标用 `--sc-on-secondary`，弹出层 `--sc-surface` 浅底 +
  `--sc-on-surface` 深色菜单项，`z-index:95`（高于 `ScFullscreenDialog` 50、低于 `ScDialog` 100），
  `[data-platform="mobile"]` 收窄 `min-width`；`.sc-popup-menu__caret` 供插槽触发按钮使用，
  放在组件内独立非 scoped `<style>` 块（插槽内容由父组件编译，scoped 选择器命中不了）。
- `ScTag`：`type`、`variant`（soft/solid/outline）、`round`。
- `ScToast`：轻提示宿主，无 props，读取 `composables/useToast` 的 `toasts` 只读状态；
  `TransitionGroup` 进出场、2.8 秒自动消失、最多 3 条、点击 × 关闭，底部居中并避让底部导航与安全区。
  由 `App.vue`（绑定页）与 `DesktopLayout` / `MobileLayout` 各挂载一次，页面只调用
  `showToast` / `toastSuccess` / `toastError` / `usePageToast`；配色走 `--sc-error/-success/-warning-*`。

### 平台专属
- `ScTable`（桌面）：数据表格，列定义 + 数据驱动（columns/rows/modelValue/selectable 等），样式 scoped 且走 sc 令牌。
- `ScSwipeRow`（移动）：左滑操作行，`width`（单按钮宽度，默认 68）、`actions`（`{ key, label, variant, icon }`，
  `variant` 缺省时 delete 用危险色、其余用品牌色；按钮统一「图标 + 小字」上下排布，图标由组件内 `ACTION_ICONS`
  按 `key` 集中映射，`icon` 可覆盖，`label` 兼作 `aria-label`/`title`）、`action/click/open/close` 事件与
  `open/close/toggle` 暴露方法；touch 手势自管，靠 `composables/useSwipe` 的 `swipeState` 单例保证同一时刻只有一行展开。
- `ScLoadMore`（移动）：上滑加载更多的**尾部触底组件**，`loading`（请求中）、`hasMore`（还有下一页）、
  `count`（已加载条数，为 0 时只保留观察哨兵、不渲染文案）与 `@load` 事件；`#default` 槽可覆盖
  「可加载但未触发」时的空白占位。内部自持哨兵并调用 `composables/useLoadMore`
  （以 `.view` 滚动容器为 root、`rootMargin: 240px 0px`），命中且 `hasMore && !loading` 时 `emit("load")`；
  三态文案用 `common.state.loading` / `common.state.noMore`。`$attrs` 透传到根节点，`margin-tabbar` 等页面级 class 继续可用。
  `loading` 可省略（默认 false），适用于便签这类本地切片分页（无请求中态，`@load` 只需让页面推进 `limit`）。
  **只做交互骨架**：分页请求留在页面的 `@load`，`ScList` 保持不变，二者只渲染列表尾部一小块。
  与 `ScTable` 的「桌面专属」一样，这是文档约定 + 使用范围的平台分层，组件内没有 `isMobile()` 运行时守卫。
- `ScFullscreenDialog`（移动）：**全屏「Activity 风格」对话框**，与 `ScDialog` 的遮罩卡片并列，
  用于内容较多、需要完整窗口与返回按钮的交互。只做窗口骨架——`fixed inset:0`（z-index 50，
  低于 `ScDialog` 遮罩 100，保证确认弹层能叠在其上）+ 品牌色 appbar（返回箭头 / 标题 / `#actions`）
  + 滚动 body + `#footer` 固定底栏；业务内容与表单留在页面。
  `v-model:open`（或页面 `v-if` 分支 + `:open="true"`）、`title`（或 `#title` 槽）、
  `back`（`false` 隐藏；**函数为自定义返回拦截**，如编辑器的未保存确认）、`bodyClass`（透传到滚动 body，
  供页面保留命名空间类，页面规则需写 `:deep(.sc-fullscreen-dialog__body.xxx)` 提高特异性）、
  `#actions` / `#footer` 槽与 `@close` / `@back`。
  **不接管 `mobileNav` / Activity 栈**；返回箭头与系统返回键统一经 `useBackHandler(() => open, onBack)`，
  函数型 `back` 完全交由页面处理（与 `ScPage.onBack` 一致）。  appbar 走 `--sc-primary` /
  `--sc-on-primary`，根背景 `--sc-background`，不复制旧 `.ap-subbar` 的 `#ffffff` 硬编码。
  **收敛已完成**：移动端 `.ap-dialog` 手写弹层（含表单 / 选择器 / 底部弹层）全量迁到 `ScDialog`，
  需要完整窗口与返回按钮的 8 个子视图用本组件；`ScDialog` 遮罩 100 高于本组件的 50，
  「全屏编辑器 → 未保存确认」等叠加场景仍成立。
- `ScScanner`（移动）：**相机扫码取景层**，全屏取景 + 扫描框 + 状态/错误提示 + 关闭语义，
  z-index 1000（高于 `ScDialog` 100）。组件内聚 jsQR 动态加载（`import("jsqr")`，进扫码才加载，
  不打进首屏包）、`getUserMedia` 后置相机、`requestAnimationFrame` 逐帧解码、canvas 降采样到 640px、
  相机流与 RAF/timer 的生命周期清理、返回键（`useBackHandler`）、关闭按钮。
  **不绑定业务**：解码文本交给 `verify(text)` 回调，由页面决定如何解析 / 校验 / 保存——
  `verify` 返回 `null` 视为成功（组件自动关闭取景层），返回字符串视为失败文案（组件显示并延时 1.2s
  恢复扫描），抛异常同样按错误文案处理。`v-model:open` 控制显隐（打开启动相机、关闭释放），
  `labels` 可覆盖通用文案 `scan.camera.hint / common.state.scanPreparing / scan.camera.busy / scan.camera.unsupported`（common 三语）。
  令牌页 `AppTotpView`（`verifyScanned` 解析 `otpauth://` + 去重 + 保存）与移动绑定页 `BindView`
  （`verifyScanned` 解析 `host;codes;pass` + 直接绑定）均已接入；
  绑定页不经 `MobileLayout`，另在页面内挂了 `window.__nasHandleBack = consumeBack` 桥接以启用返回键关闭。

### 组合：`ScList` + `ScSwipeRow`
移动端需要左滑操作的列表直接叠三层，无需适配代码或 `:deep()` 覆盖：
`ScList`（默认槽）→ `ScSwipeRow`（`v-for` 行）→ `ScListItem`（前景层默认槽）。
`ScList` 的 `divided` 编译为 `.sc-list--divided[data-v-*]>*+*`，末尾 `*` 不带 scoped 属性，
因此 `ScSwipeRow` 根节点 `.sc-swipe` 直接命中分隔线；其 `overflow:hidden` 只裁内容，不影响 border-top。
`loading` / `empty` 会替换整个默认槽，左滑行随之不渲染；`maxHeight` 滚动与 touch 手势不冲突
（纵向手势在 `onMove` 里提前返回，`preventDefault()` 仅在判定为横向后调用）；
`useSwipe` 的 `swipeState` 单例互斥跨列表生效；列表页在导航 / 弹窗切换时调 `closeOpenSwipe()` 收起。生产用法见 `views/mobile/local/SyncView.vue`、
`views/mobile/remote/RemoteSpaceView.vue`、`views/mobile/doc/DocLibraryView.vue`（左滑「详情」弹只读属性框），示例见 `SwipeRowExample.vue`。

约定：
- 点击只绑 `ScSwipeRow` 的 `@click`。`ScListItem` 是 `<button v-bind="$attrs">`，若同时绑 `@click`
  会透传后冒泡到 `.sc-swipe__front` 的 `onFrontClick`，导致业务触发两次。
- `@action` 参数是 `action.key`（字符串），不是 action 对象；用 `@action="onAction(row, $event)"` 接 key。
- 左滑行用 `:arrow="false"`（`ScListItem.arrow` 默认 `true`）。
- 左滑按钮统一图标 + 小字，宽度沿用组件默认 68px，各页面不再单独覆盖 `:width`；新增动作时优先在 `ScSwipeRow` 的 `ACTION_ICONS` 补图标映射，语义特殊时用 `action.icon` 覆盖。
- 左滑提示统一由 `MobileLayout` 挂载的 `ScSwipeHint` 做一次性引导：`ScSwipeRow` 首次挂载时经 `useSwipeHint` 延迟弹出，点「知道了」或自行展开一次左滑后写入 `nas.swipe_hint_shown` 不再出现；行尾不常驻左滑提示图标（同步目录原 `more_horiz` 等价入口已移除，仅保留启停按钮）。

### 图标：`ScIcon`
统一图标组件，SVG 内联且颜色继承 `currentColor`；全项目一律用 `ScIcon`，
兼容转发层已删除。

- **命名**：统一 `snake_case`，默认采用 **Material Symbols 官方名称**（rounded 风格、FILL 1 实心）。
  路径表 `components/scMaterialIcons.js` 由 `@material-symbols/svg-400` 按需提取生成（自动生成，
  勿手改），`viewBox="0 -960 960 960"`；Material 未收录的图标在 `ScIcon.vue` 的 `CUSTOM_ICONS` 手写：
  品牌/平台类（`atomgit`、`github`、`gitee`、`qq`、`wechat`，沿用各自 viewBox，如 `atomgit` 1024）、
  补充的 Material Design Icons 通用图标（`file_image`、`file_table`、`note`、`sticker_check`，
  取自 `@mdi/js` 7.4.47，24×24 viewBox）及原有 2048 图标（`game_2048`，1024 画布）。
  `MATERIAL_ICONS` 中箭头 / 复选 / 圆形 / 单选 / 云上传 / 新建目录 / 锁定 / 恢复 /
  永久删除相关的 16 个键（`arrow_back`、`arrow_upward`、`check_box`、
  `check_box_outline`、`check_box_outline_blank`、`check_circle`、
  `check_circle_outline_outline`、`circle`、`circle_outline`、`cloud_upload`、
  `create_new_folder`、`delete_forever`、`lock`、`radio_button_checked`、
  `radio_button_unchecked`、`restore`）已改用
  MahApps.Metro.IconPacks / MaterialDesign 经典 24×24 路径并按 `x×40、y×40-960`
  映射到 960 画布，重新生成路径表时须保留这 16 项覆盖；另新增 `folderarrowdown`、
  `foldersync`、`lockopen` 三项，取自 MDI（Material / pictogrammers 24×24）并按同口径映射，
  重新生成时同样须保留。
- **`filled`**（默认 `true`）对应 FILL 轴：`false` 取 FILL 0 路径（目前用于 `favorite` 空心态，
  如 `<ScIcon name="favorite" :filled="isFavorite" />`）。
- **`size`** 设置显示尺寸：数字按 `px`，字符串按 CSS 尺寸（支持 `rem`、`em`、`var(--token)` 等）；
  **`color`** 覆盖图标颜色。两者都不传时沿用外部 CSS，保持既有布局不变。
- dev 模式下访问未知图标名会在控制台输出 `[ScIcon] 未知图标：xxx` 告警，便于发现拼写错误或遗留旧名。

### 色彩：`tokens.css` 与主题色板
- 页面与组件不单独定义色值，优先复用主题变量：`--sc-primary` / `--sc-on-primary` 为用户选择的主题色（顶栏与交互控件共用）；`--sc-highlight` / `--sc-highlight-soft` 为用户选择的强调色（与主题色并列的分类高亮）；状态色、前景对比色、功能固定色等语义令牌集中在 `styles/tokens.css` 的 `--sc-*`（如 `--sc-error`、`--sc-warning`、`--sc-favorite`、`--sc-swipe-muted`、`--sc-immersive-bg`、`--sc-overlay*`、`--sc-on-image*`、`--sc-thumb`）。两色独立存 `ui.palette` / `ui.highlight`，色相太近时禁用冲突项并自动避让，保证任意色板组合下都能醒目区分；状态色固定语义、不随换肤变化，只随明暗模式调亮度。
- 同步日志图标口径（桌面 / 移动一致）：文件类型列「文件」用主题色（`--sc-primary`）、「目录」用强调色（`--sc-highlight`）；同步方向列「下载」用主题色、「上传」用 `--sc-highlight`。
- 例外：遮罩统一用 `--sc-overlay` / `--sc-overlay-medium` / `--sc-overlay-strong`，图片上的前景与半透明按钮底用 `--sc-on-image` / `--sc-on-image-soft`，滑块与开关 thumb 用 `--sc-thumb`；2048 棋盘、查看器渐变与深色 chrome 等固定功能色不随主题切换，但需集中到 `tokens.css`，不在视图里散落 hex。

## 4. 迁移状态与兼容

- **桌面**：全部列表/表单页统一使用 `ScPage`；全部 11 个列表页已从 `DataTable` 迁移到 `ScTable`。
- **移动（宿主 chrome 收敛）**：appbar、分段、全局通知统一由 `MobileLayout` 渲染一次；
  `ScPage` 通过 `usePageMeta` 注册元数据，页面不再自持顶栏。`ownAppbar` 开关、
  `FLUSH_PAGE_KEYS` 静态表、`#mobile-appbar-actions` Teleport 与 `.mobile .view` 全局边距规则全部删除，
  详见 §3「`ScPage` + 宿主 chrome」。
- **遗留页**：首页仍自绘内容（未用 `ScPage`），由 `meta.padding: true` 让宿主补内边距，
  后续迁移到 `ScPage` 后即可删掉该 meta；搜索页已迁移到 `ScPage`，`meta.padding` 已删除。
  四类查看器用 `meta.chrome: "none"` 保持沉浸式。
- **移动端搜索页**（`views/mobile/search/SearchView.vue`）：按宿主 chrome 方案重排为 `ScPage`
  → `ScInputGroup + ScInput(clearable, #prefix 搜索图标) + ScButton` 搜索组（撑满整行，`ScInputGroup`
  内聚拼合外观）→ 未搜索时历史 chip（手写按钮改 `ScButton variant="plain" round`）；搜索时
  `ScTabs` → `ScCard flush + ScList`（loading / empty / 结果三态合并到列表内建态，`#empty` 覆盖
  搜索空文案）。令牌归一到 sc-*，原 `.search-*` / `.panel-head` / `.history-*` / `.search-tip`
  手写样式全部删除，`mobileNav.js` 的 `meta.padding` 同步删除。
- **同步目录页**（`views/mobile/local/FoldersView.vue`）：按宿主 chrome 方案重排为
  `ScPage(layout="fill")` → `ScPanel surface`（唯一滚动层）→ `ScList`（内建 loading / empty +
  `ScSwipeRow` 行）→ `ScLoadMore`；顶栏操作走 `#actions` 注册的「新建 + `ScPopupMenu`」，
  闸门暂停提示走全局 `ScNoticeBar`。删除手写 `ul.mobile-list`、`.mobile-more`、`.mf-menu`
  遮罩菜单、页面内 `gateBanner` 横幅与未使用的删除确认框；`useLoadMore` 的哨兵滚动根同步
  改为 `.sc-panel__body`（旧 `.view` 容器已删除，未用 `ScPanel` 的页退回 `.host-body`）。
  常用目录弹窗的候选列表也收敛为 `ScList`（`:loading` / `:empty` + `#empty` 显示
  `commonError` 或 `sync.folders.commonEmpty`）→ `ScListItem`（`#leading` 勾选框、
  `title` / `subtitle`、`arrow=false`）；分隔线由 `ScList--divided` 单一提供，
  用 `:deep(.sc-list-item) { border-bottom: 0 }` 去掉行自带的边框，状态区高度压到 72px。
  勾选框用 `@click.stop.prevent` 防止与行按钮的 `@click` 造成一次点击切换两次。
- **桌面**：`DesktopLayout` 状态栏的离线标记保持原样，本轮未统一到 `ScNoticeBar`。
- **按钮**：全项目 274 处 `class="btn*"`（51 个视图文件）与 13 处 `class="icon-btn"`（6 个文件）
  已替换为 `ScButton`；仅 `main.css` 中的旧 `.btn*` 规则和列表页骨架
  `.row-actions .sc-button.sc-button` 保留兼容，旧 `.icon-btn` 规则已删除。
  查看器工具栏用 `icon + variant="text"` 并保留 `.viewer-icon` 局部反馈样式，
  同步任务的 `.task-action` 局部覆盖改用 `.task-status` 前缀提高优先级。
- **开关**：新增 `ScSwitch` 收敛桌面 `SettingsView.vue`（40x22）与移动 `ProfilesView.vue`（44x26）
  两套手写 `.switch` / `.track` 实现，共 7 处；两端局部样式删除，尺寸差异改由 `data-platform`
  皮肤承担，并统一补齐 focus-visible 焦点环与 `role="switch"`。
- **输入拼合**：新增 `ScInputGroup` 与示例（`InputGroupExample.vue` + 预览台小节），
  桌面列表页 9 处 `.search-group`（9 个文件）全部改为 `<ScInputGroup>`：去掉
  `search-input` / `search-btn` 拼合类，`v-model`、`@keyup.enter/esc`、`@click` 原样保留，
  `DocLibraryView` 的 `toolbar-group` class 保留。`main.css` 删除 `.search-group` /
  `.search-input` / `.search-input:focus` / `.search-btn` 四条旧规则，只留
  `.sc-input-group > .input { width:120px }` 作为列表页搜索框默认宽度（拼合外观归组件）。
  **独立搜索页不动**：桌面 / 移动 `SearchView.vue` 各有自己的 scoped `.search-input`，
  `mobile.css` 的 `.mobile .search-input { width:96px }` 与 `DesktopLayout` 的
  `topbar-search-input` 均保留。
  （后续移动端 `SearchView` 已重排到 `ScPage + ScInputGroup`，其 scoped `.search-input` 删除；
  `.mobile .search-input { width:96px }` 现仅剩列表页拼合搜索框的潜在命中，桌面搜索页原样保留。）
- **表格全量迁移**：`DataTable.vue` 已删除，11 个桌面列表页统一用 `ScTable`；`main.css` 的
  `.table-wrap` / `.data-table*` / `.col-check` / `.empty-row` 规则同步删除，
  `mobile.css` 的 `.mobile .data-table th/td` 死规则清除。`.cell-name` / `.file-name` /
  `.file-mark*` / `.col-type` / `.col-size` / `.col-time` 仍由列配置与单元格插槽使用，保留。
  `rowClass` 返回的行状态类改用 `is-clickable`；需要穿透覆盖选择列时用 `:deep(.sc-table__check)`。
- **弹层全量迁移**：`DialogShell.vue` 已删除，12 个视图共 15 处弹层统一用 `ScDialog`，
  `v-model:open` / `:open + @close`、`title`、`#actions` 槽与 `useBackHandler` 返回键语义不变。
  差异：默认槽包进 `.sc-dialog__content`（`flex:1` + `overflow-y:auto`），`header` / `footer`
  条件渲染；间距由叠加的 24/28px 收紧为 12/16px，圆角 10px→12px，内容色继承改为
  `--sc-on-surface-variant`。`.detail-list` 自带的 `overflow-y:auto` 变为冗余但无害
  （`.mf-dialog-list` 后续改由 `ScList` 承载，已去掉该局部规则）。`main.css` 的 `.dialog-mask / .dialog / .dialog-title / .dialog-text /
  .dialog-input / .dialog-actions` 仍被 `SyncFolderEditor`、移动端 app 各页、`BindView`
  等几十处手写弹层使用，本次保留（后续两轮已全部收敛到 `ScDialog`，`main.css` 现只留
  `.dialog-text / .dialog-input`）；`mobile.css` 的 `.mobile .dialog-actions .btn`
  为 `ScButton` 迁移遗留的死规则，本次未改动（全量收敛时已删除）。
- **图标兼容层清理**：`AppIcon.vue` 兼容转发层（仅 `import ScIcon` + 转发 `name`）已删除，
  删除前确认 0 引用（含 `<component :is>` 动态组件与字符串引用均不指向它）；
  残留的注释 / 示例文案 / 历史 spec 路径一并同步到 `ScIcon`。
- **轻提示更名（方案 C）**：`ToastHost.vue` → `ScToast.vue`，3 个挂载点（`App.vue` /
  `DesktopLayout` / `MobileLayout`）、`useToast.js` 注释、README 中英文目录同步。
  内部类名统一 `sc-toast__*`（含 `TransitionGroup name="sc-toast"` 与配套过渡类），
  语义色换成 `--sc-error/-success/-warning-*` 别名，圆角 / 字号 / 间距用
  `--sc-radius-md/--sc-font-sm/--sc-space-*` 等价替换；仅 `--inset-bottom` 与阴影值
  因无 sc 对应而保留。无外部类名依赖，视觉零差异。配套 `ToastExample.vue` +
  registry base 组 + ScDemo 小节。
- **左滑行全量迁移**：`SwipeRow.vue` 已删除，6 个移动视图（music 详情/头部、photo 相册、
  local `FoldersList`（现整合入 `FoldersView`）/`SyncView`、remote `RemoteSpaceView`）共 6 处统一用 `ScSwipeRow`。
  两者脚本逐行一致（props / 4 emit / `defineExpose` / touch 手势 / `useSwipe` 单例互斥），
  调用侧零适配：`:actions`、`:width`、事件、`variant: "muted"` 与 `FoldersList` 的
  `:ref + toggle()` 展开方式全部保留。无全局 `.ap-swipe*` 规则、无 `:deep()` 依赖，
  类名差异纯内部（`ap-swipe*` → `sc-swipe__*`、`dragging` → `is-dragging`）。
  令牌除 `--sc-on-primary`（原 `#fff`，深色主题下按 `accent-contrast` 取深色文字，
  属有意的对比度修正）外全部等价。`composables/useSwipe.js`（原 `components/swipeState.js`）与示例 `SwipeRowExample.vue` 保留。
- **页面壳兼容层清理**：`PageShell.vue` 是 0 引用的遗留页面壳（自带 scoped `.page*` 样式，
  `main.css` 并无 `.page*` 全局规则），已删除；删除前 40 个视图全部使用 `ScPage`。
  `ScPage` 的 `fill` 布尔 prop 仍被 15 处列表页 / 示例使用，作为 `layout="fill"` 的便捷写法保留，
  仅注释与文档去掉旧组件名。至此旧组件（`AppIcon` / `DialogShell` / `DataTable` / `SwipeRow` /
  `ToastHost` / `PageShell`）已全部收敛；`main.css` 只保留列表页骨架与
  `.dialog-text / .dialog-input` 等通用内容类（手写弹层骨架后续全量收敛时已删除）。
- **顶栏前景对比度修正**：`ScPage` 的移动端 appbar 背景是 `--sc-secondary`（`--brand`，
  明暗主题下都是深色种子），原先前景却用 `--sc-on-primary`（`--accent-contrast`）。
  深色主题下 accent 会提亮，`accent-contrast` 因此派生为深色字 `#1f2430`，与品牌深底叠加后
  对比度只剩 1.96～2.76:1（5 个色板实测），标题与返回箭头几乎看不见；浅色主题下
  `accent-contrast` 恰好是白色，所以问题只在深色主题暴露。改为与 brand 配对的
  `--sc-on-secondary`（`--brand-contrast`，由 `palettes.js` 的 `foregroundOn(brand)` 派生，
  恒为白色，实测 5.62～7.93:1），与旧 `MobileLayout` 的 `.title { color:#fff }` 对齐。
  `.sc-page--mobile .sc-page__actions :deep(button)` 的硬编码 `#fff` 也换成同一令牌
  （后续因溢出菜单问题收窄为 `> :deep(button)`，见 §4「顶栏溢出菜单文案空白」）。
  `--sc-on-primary` 仍服务于 `ScButton` / `ScTag` / `ScSwipeRow`（它们的底是 `--sc-primary`）。
  注：后续色板收敛为单一主色并移除 `--accent*` / `--brand*` / `--sc-secondary*` 后，
  顶栏与交互控件统一走 `--sc-primary` / `--sc-on-primary`，上述双色对比度问题已不复存在。
- **文档库六类顶栏 `title` / `back` 显式化**：移动端 `views/mobile/doc/DocLibraryView.vue` 新增
  `title`（`String`）与 `back`（`[Boolean, Function]`，默认 `undefined`）两个 prop，透传为
  `<ScPage :title="title" :back="back">`；六个分类薄封装页（text / image / audio / video / office / archive）
  各自传 `:title="$t('doc.xxx')"`（简短 `doc.*`，与 `mobileNav.js` 对应页的 `titleKey` 一致）与
  `:back="true"`，使实现符合方案 A「每页显式传 title」。
  - 标题此前依赖 `ScPage.displayTitle` 的导航兜底；显式传入后列表页标题不再受
    `mobileNav.titleOverride` 影响，而 `useDocLibrary` 的 `setMobileTitle(row.name)` 只在打开文件
    跳转查看器前调用、返回时由 `goBack()` 清空，故无回归。桌面端仍按 `TITLE_KEYS` 由 kind 推导
    `doc.*Title`（集合概念），两端标题差异是注释写明的有意设计。
  - 返回按钮此前走 `ScPage.showBack` 的默认值 `mobile && mobileNav.history.length > 0`：六类文档页
    是 home 分区 extras（二级页），`goTo()` → `openMobilePage()` 会压入返回栈，逻辑上本就显示；
    显式传 `true` 是把它固定为页面契约，点击仍由 `ScPage.onBack()` 走返回栈回首页
    （这六页无注册弹层，`consumeBack()` 直接放行）。
    `back` 保留 `[Boolean, Function]` 是为了与 `ScPage` 语义对齐（可传自定义返回函数），
    `default: undefined` 保证不传时布尔转换不会把值 cast 成 `false`。
- **返回按钮空返回栈兜底**：显式 `back=true` 让 `showBack` 不再依赖
  `mobileNav.history.length > 0`，空栈时按钮照常渲染，但 `ScPage.onBack()` 里 `goBack()`
  返回 `false` 且不做任何事，形成「点击无响应」。用 Vue 自定义渲染器（`createRenderer` +
  假 DOM host）真实挂载 `ScPage` 复现：有栈点击回 `home`，空栈点击 `pageKey` 仍为 `docText`；
  同法核对 `mobileNav` 只有一份 chunk、`goBack` 导出映射正确、`navigate.js` 到 `openMobilePage`
  的压栈链路用 `ssrLoadModule` 仿真无误，故问题只在该分支。
  - 修复：`onBack()` 在 `goBack()` 返回 false 时 `selectSection(currentSection.value)` 回当前分区
    入口页，与 `openMobilePage` 的「状态重置时补入口页」兜底对齐。**不改 `goBack()` 本身**——
    `MobileLayout.onSystemBack()` 依赖它在根页返回 false 来弹退出确认。默认 `back`（未显式传）时
    `showBack` 只在有栈时为真，兜底分支不会触发，故零回归。
- **app 页面顶栏 `title` / `back` 显式化 + 与系统返回键对齐**：五个已启用且
  `ownAppbar: true` 的 app 页（`AppContactsView` / `AppSmsView` / `AppNotesView` /
  `AppGtdView` / `AppTotpView`）此前 `title` 与 `back` 都没传：标题靠 `ScPage.displayTitle`
  兜底读 `currentPage.titleKey`，返回按钮靠 `showBack` 默认值
  `mobile && mobileNav.history.length > 0`，导航状态被重建时会丢返回按钮。
  - 统一按方案 A 显式传 `:title="$t(...)"` 与 `:back="true"`，与文档库六类一致（§6 第 1 条）。
    标题取各自在 `mobileNav.js` 的 `titleKey`：contacts → `menu.app.contacts`、sms → `menu.app.sms`、
    notes → `menu.app.notes`、gtd → `menu.app.gtd`、totp → `menu.app.totp`；三语齐全（便签的键在
    `i18n/messages/app/`，其余四个在 `common/`），与兜底值完全相同，视觉零变化。
    这些页不调用 `setMobileTitle`，显式 title 后 `displayTitle` 不再走 `titleOverride` /
    `titleKey` 兜底，无回归；编辑/详情等内部子状态仍由 `.ap-subbar` 的 `.ap-subtitle`
    显示自己的标题，appbar 标题保持固定（与改动前一致）。
  - 同时 `ScPage.onBack()` 在
  `goBack()` 前补 `consumeBack()`（引自 `composables/useBackHandler`），与
  `MobileLayout.onSystemBack()` 的「弹层 → 返回栈 → 退出确认」顺序对齐：这些 app 页把编辑、
  详情、多选、菜单等注册进 `useBackHandler`，顶栏返回必须先关掉子状态，不能绕过它们直接
  离开页面（也避免跳过编辑器的未保存确认）；内容区原有 `.ap-subbar` 自写返回按钮仍保留，
  两者等价。副作用是其他二级页（如 `SyncView` 子目录、`LogsView` 高级筛选）的顶栏返回
  也改为先消费子状态，属于修正原有与系统返回键不一致的行为，非回归。
  - 验证：`createRenderer` + 假 DOM 真实挂载并触发 `.sc-page__back` 的 `onClick`：
    子状态打开时点击只关子状态（`pageKey` 仍 `contacts`）、关闭后点击回 `home`、
    空返回栈点击由 `selectSection` 兜底回 `home`。`npm run build` 后按 `mobileNav-*.js`
    的引用核对当前生效的 5 个 app chunk，均编译出对应 `title:i.$t(...)` 与 `back:!0`
    （`dist` 里有上一轮旧 hash 残留，入口未引用）。
- **顶栏溢出菜单文案空白**：反馈「右上角的弹出菜单内容显示均为空白」。先排除数据层：
  `menuItems` 的 `t("app.sync")` 等 23 个键在三语中全部齐全，`AppBarMenu.vue` 的
  `{{ item.label }}` 也有值。真正原因是 `ScPage.vue` 的
  `.sc-page--mobile .sc-page__actions :deep(button) { color: var(--sc-on-secondary) }`
  （恒白）用 `:deep(button)` 命中了 `#actions` 槽内的**所有后代** button，包括 `AppBarMenu`
  的 `.ap-menu-pop button`；后者在 `app.css` 里是 `--panel` 浅底 + `--text` 深色字，
  被强制染白后白底白字，整块菜单看似空白。这是 app 页迁移到 `ScPage`（`#actions` 落进
  `.sc-page__actions`）后才暴露的回归，旧全局 appbar 时代不存在。
  - 修复：收窄为 `.sc-page--mobile .sc-page__actions > :deep(button)`（产物
    `.sc-page--mobile .sc-page__actions[data-v-*]>button`），只作用于 appbar 的直接工具按钮；
    它们都是 `.appbar-btn`，原本也有 `mobile.css` 的 `#fff` 兜底。`AppBarMenu` 的
    `<span class="ap-menu">` 包裹层使菜单项不再是直接子级，`--text` 正常生效：
    浅色主题 `#1f2430` / `#ffffff`、深色主题 `#e7eaf0` / `#1a1f26` 对比度均正常。
- **移动端根级 gap 统一清零**：截图反馈「列表和 appBar 之间有一块空白」——蓝色 appbar 与白色
  `ScPanel surface` 之间有一条约 16px 的浅灰带。根因是 `ScPage` 根用了
  `display:flex; flex-direction:column; gap:var(--sc-space-4)`（16px），`flush` 只去掉了
  `.sc-page__body` 的 `padding`、没去掉根级 `gap`；该间隙露出 `MobileLayout` 的 `.view`/shell
  背景 `--bg`（`#f3f5f8`），于是形成空白带。旧 `MobileLayout` 的 appbar 与 `.view.flush` 是紧贴的，
  迁移到 `ScPage` 后属回归；`immersive` 早已单独 `gap:0`，说明作者知道要清零但漏了其他 layout。
  - 初次修复只覆盖 `.sc-page--mobile.sc-page--flush, .sc-page--mobile.sc-page--fill { gap: 0 }`，
    后来便签截图暴露 `normal` 页会与 body 的 `padding-top` 叠成双倍间距，故**扩展到全部移动端布局**：
    `.sc-page--mobile { gap: 0 }`（与根规则同为 (0,2,0)，靠源码顺序生效，编译产物中排在其后）。
    桌面页头与内容仍需 16px 间距，故只作用于 `.sc-page--mobile`。这样间距归口单一来源
    ——`.sc-page__body` 的 padding——`normal` / `flush` / `fill` 都不会再出现「根 gap + padding」叠加。
    影响 16 个移动端 `layout="flush"` 页（其中 4 个带 `fill`）、`normal` 页与 `PanelExample` /
    `PageExample` 演示形态；附带让 `.sc-page__segments` 的 `sticky top: calc(56px + var(--inset-top))`
    与 appbar 底部真正对齐，不再有 16px 初始偏移。`ScPage` 的 `.sc-page__body` 内部 gap 不动。
- **上滑加载收敛**：新增 `ScLoadMore`（移动平台专属），把 4 个页面的 `useLoadMore` 调用、
  `ref="sentinel"` 与三行条件分支收进组件：`views/mobile/doc/DocLibraryView.vue`、
  `views/mobile/local/LogsView.vue`、`views/mobile/remote/RemoteSpaceView.vue`、
  `views/mobile/remote/TrashView.vue`。调用形态统一为
  `<ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />`；
  `RemoteSpaceView` / `TrashView` 保留 `class="margin-tabbar"` 透传。`composables/useLoadMore.js` 本身不改
  （`closest(".view")` 祖先链与 240px `rootMargin` 均保持），`canLoad()` 由组件内
  `hasMore && !loading` 实时求值，等价于原先的 `!loading && canLoadMore`。
  迁移前 12 处 `.mobile-more` 中其余 8 处是点按钮加载（5）与一次列完（3），一度**不在本组件职责内**；
  后续便签的按钮与「没有更多数据了」两行也收敛到标准 `ScLoadMore`（见下方「便签尾部收敛」），
  现余 6 处（点按钮 / 一次列完）仍保留 `mobile.css` 的 `.mobile-more` 全局容器。
  `ScList` 的内建 `loading` / `empty` 仍是替换默认槽的整体态，与尾部追加态语义不同，二者不合并。
- **便签列表顶部与 appbar 间隔过大**：截图（720×1280，DPR 2）中线像素扫描显示蓝色 appbar
  到 y=159、浅灰 `--bg` 到 y=221、首张卡片白底从 y=226 开始，即约 66 设备像素 = 33 CSS px
  的空白带。根因是 `normal` 布局叠加了根级 `gap` 16px + `.sc-page--mobile.sc-page--normal >
  .sc-page__body` 的 `padding-top` 12px + `.ap-card-list` 的 `padding` 4px = 32 CSS px，与实测吻合。
  - **便签不能用 `layout="flush"`**：`flush` 语义是「贴边全宽列表」（去 body 内边距、根高 100%、
    不给 body `--fill`），供文档库 / 联系人 / 短信这类白色贴边行列表使用；便签是**卡片型页面**
    （`.mobile-card` 圆角卡片 + `ScFab` fixed + `.notes-empty` 绝对定位），需要四周内边距。
    曾尝试改为 `flush` 再用 `body-class` + `:deep(.notes-home){padding:12px}` 补回来，
    属「换错布局再打补丁」，已撤销——`layout` 应由内容形态决定，间距问题归组件层。
  - 间距修复在 `ScPage`（见上一条「移动端根级 gap 统一清零」）：**不改便签的 layout 语义**，
    只把移动端根 `gap` 清零，`normal` 下顶部间距降为 12px（body padding）+ 4px
    （`.ap-card-list` padding）= 16 CSS px，水平留白 16px，与卡片圆角协调。
    随后按「列表由 ScPanel 包装」的要求改为 `layout="fill"`（见下一条），
    间距来源从 body padding 平移到 `.sc-panel__body` 的 padding，数值不变。
  - **列表改由 `ScPanel` 包装**：用户要求便签列表用 ScPanel。ScPanel 需 body 有确定高度，
    而便签不能用 `flush`，故改为 `<ScPage ... layout="fill">`（不带 `flush`）——`ScPage` 的
    `effectiveFill` 使 body 拿到 `flex:1; min-height:0`，根拿到 `height:100%`，链路成立。
    `<ScPanel surface>` 只包 `.ap-card-list.notes-list` 与 `.ap-empty.notes-empty`（数据主体 +
    空态都进默认槽即唯一滚动层），`ScFab`（`position:fixed`）与 `<input hidden>` 留在
    `ScPanel` 外、仍在 `v-if="!editor"` 内。scoped 样式补
    `:deep(.sc-panel__body) { position: relative; padding: 12px 16px }`：卡片型列表需要四周
    留白，且 `.notes-empty` 是 `absolute; inset:0`，需要滚动层作定位容器。`layout="fill"` 时
    body 无内边距，间距由这一处单一提供（12 + `.ap-card-list` 的 4 = 16 CSS px），不叠加。
    便签当时是点按钮 `loadMore` 分页（`limit += PAGE_SIZE`）、不接 `ScLoadMore`，按钮随列表在
    ScPanel 内滚动；后续已改为标准 `ScLoadMore`（见下方「便签尾部收敛」）。编辑态
    `.ap-subview` 是 fixed 覆盖层，不受影响。
  - **同期待查**：`AppGtdView` / `AppTotpView` 同为 `normal` 页且自带 `:deep(.gtd-page)`
    `padding:16px`、`:deep(.totp-home)` `padding:12px`，与 body 的 12px padding 仍会叠加
    （顶部约 28 / 24 CSS px，根 gap 清零后已从 44 / 40 下降）；若要精确对齐需收敛这两处的
    双层 padding，本轮按反馈范围未动。`AppContactsView` / `AppSmsView` 是 `flush`，无此问题。
- **卡片型列表收敛：`ScList variant="cards"` + `ScCard flush`**：用户问「便签列表是否可以换成
  ScList」，直接把 `.ap-card-list` → `ScList`、`.mobile-card` → `ScListItem` 会形态错配：
  `ScList` 是白底 + 相邻行通栏分隔线、容器无 gap，`ScListItem` 是 `min-height:54px`、
  `border-bottom`、`padding:8px 16px` 的连续行；便签/totp 是独立圆角卡片 + 12px 间隙，
  硬换要用一堆 `:deep()` 把 `ScListItem` 改造成卡片，与「ScList 只渲染行与分隔」的边界相反。
  `ScCard` 注释已写明移动端采用与 `.mobile-card` 同源令牌（12px 圆角 / 恒裁剪 / relative /
  轻阴影），`flush` 又能去掉 padding/gap 让 `.ap-card-btn` 自管内部布局，是卡片行的正确归口。
  - 扩展 `src/components/ScList.vue`：新增 `variant` prop（`rows` 默认 / `cards`，带 validator），
    模板 `:class` 改为 `'sc-list--divided': divided && variant !== 'cards'` 与
    `'sc-list--cards': variant === 'cards'`；新增 `.sc-list--cards { display:flex;
    flex-direction:column; gap:var(--sc-space-3); padding:var(--sc-space-1) 0;
    background:transparent }`（同特异性 (0,2,0)，排在 `.sc-list` 白底规则之后生效）。
    组件只管容器透明与卡片间隙，圆角/描边/阴影仍归 `ScCard`；`maxHeight` 滚动、
    `loading`/`empty` 内建态、`$attrs` 透传不变。
  - 迁移两页：`AppNotesView` 的 `<div class="ap-card-list notes-list">` →
    `<ScList variant="cards">`、行 `<div class="mobile-card">` → `<ScCard flush>`；
    `AppTotpView` 的 `<div class="ap-card-list totp-list">` → `<ScList variant="cards">`、
    行同样换 `<ScCard flush>`。删掉两页冗余的 `.notes-list` / `.totp-list`（`gap:12px`）
    与 `app.css` 的 `.ap-card-list` 全局定义（迁移前仅这两页使用）。`.cell-rail`
    的 `position:absolute` 依赖 `relative` 祖先，`ScCard` 的 `[data-platform=mobile] .sc-card`
    恰好提供；便签 `.sc-panel__body` 的 `padding:12px 16px` 与 `position:relative` 保留，
    顶部间距仍是 12 + cards 的 4 = 16 CSS px，视觉零变化。
  - 示例：`ListExample.vue` 加 rows/cards 切换按钮、cards 演示区（`data-platform="mobile"`
    触发 ScCard 移动端外观 + `--bg` 浅灰底衬托）、`variant` props 条目与 code 双形态示例；
    `registry.js` 已有 `list` 条目指向该 SFC，无需新增。ScDemo 不进生产包，用 Vite
    `ssrLoadModule` 编译验证 5 个 SFC 均 OK。
  - 验证：`npm run build` 通过（1.73s）；产物 `ScList-*.css` 含
    `.sc-list--cards[data-v-4c146575]{gap:var(--sc-space-3);padding:var(--sc-space-1) 0;
    background:0 0;flex-direction:column;display:flex}` 且排在 `.sc-list` 之后；
    按 `mobileNav-*.js` 引用定位生效 chunk `AppNotesView-BZ8zeW8f.js`（含 `ScCard`/`ScList`/
    `layout:\`fill\``/`variant:\`cards\``）与 `AppTotpView-BzKlU-XL.js`；两页生效 CSS 中
    `ap-card-list` 计数为 0。
- **移动端「全部应用」页收敛到 `ScList variant="cards"`**：`views/mobile/app/AppListView.vue`
  原是 `<ul class="app-list">`（flex column / 8px gap / list-style:none）+ `<li>` +
  `<button class="mobile-card app-item">`，空态用 `v-else` + `.ap-empty`，样式用旧变量
  `--text` / `--brand-soft` / `--brand` / `--muted`。该页在 `FLUSH_PAGE_KEYS`（经
  `APP_PAGE_KEYS`）、当时 `mobileNav` 无 `ownAppbar`，根仍是 `.mobile-page` 自带 12px 留白，
  与卡片型列表的形态完全一致（**后续已调整**：见 §4「`.mobile-page` 收敛到 `ScPage`」，
  根已换为 `ScPage`，原 `.app-list-page` 改为内层内容容器）。
  - 改为 `<ScList variant="cards" :empty="!ALL_APP_ENTRIES.length">` →
    `<ScCard flush>` → 内部 `<button class="app-item">`（`ScCard` 是 div，`$attrs` 能透传
    click 但键盘不可达，按钮必须放内部；`:active` 反馈也写在 button 上），删 `.app-list`
    容器规则、`<ul>/<li>` 与 `mobile-card` 类，卡片外观（1px 描边 / 12px 圆角 / 轻阴影）
    交给同源令牌的 `ScCard`。旧变量令牌化：`--sc-on-surface` / `--sc-secondary-soft` /
    `--sc-secondary` / `--sc-on-surface-hint`，字号 `--sc-font-lg`、圆角 `--sc-radius-md`、
    间距 `--sc-space-3`。
  - 用户选「接受统一视觉」：gap 8px → 12px、上下留白由 12px → 16px（ScList cards 自带
    `padding:4px 0`）、空态由 `.ap-empty`（44px padding、无图标）改为 ScList 内建态
    （180px min-height + 图标 + `common.state.empty`）；`ALL_APP_ENTRIES` 是 12 项静态常量，
    无 loading / 分页 / 真实空态，收益主要是形态统一与令牌化。
  - 验证：`npm run build` 通过（2.44s）；产物 `AppListView-DU5KdXx9.js` 编译出
    `variant:"cards"` + `empty:!ALL_APP_ENTRIES.length` + `ScCard flush` + `$t(titleKey)`，
    `AppListView-B2_vFZSn.css` 全 sc 令牌；`ssrLoadModule` + `compileTemplate` 编译
    3 个 SFC 模板错误 0，`renderToString` 验证 `sc-list--cards` / 12 个 `sc-card--flush` /
    12 个 `app-item` / 无 `sc-list--divided` / 无手写 `.app-list` / 内建空态分支，全 PASS。
  - **约定**：移动端卡片型列表一律 `ScList variant="cards"` + `ScCard flush` + 内部 button，
    不要手写 `<ul class="app-list">` / `.mobile-card` 组合，也不要用 `ScListItem` 覆盖成卡片。
  - **纯外壳卡片统一到 `ScCard bare`**：用户问「mobile-card 是否都可以换成 ScCard」，结论是外观层等价、结构层有差异——`.mobile-card` 是无 padding/flex/包裹层的纯视觉壳，而 `ScCard` 默认带 16px padding + `.sc-card__body` 包裹，直接换会凭空多出布局。故给 `ScCard` 加 `bare` 模式（根不带 `sc-card` 类、默认槽不包 body、无 display/padding/gap），一次迁移短信(5)/待办(4)/令牌(1)/联系人(7)/便签(2) 共 19 处，保留各页 `display:flex` 行卡片与 `inline style`，`.mobile-card` 全局定义已删除。
- **便签尾部收敛到标准 `ScLoadMore`**：用户要求把「没有更多数据了」提示与「加载更多」按钮
  一起换成**标准** `ScLoadMore`（不扩展 `trigger` / `manual` 等模式）。便签原先是点按钮本地切片
  （`limit += PAGE_SIZE`，无网络请求、无 `loading`），与组件的上滑自动触发语义不同；直接用标准
  形态即可，前提是让 `hasMore` 精确且 `loadMore` 幂等。
  - `AppNotesView.vue`：新增 `filtered` computed（关键字过滤后的完整列表）、
    `visible = filtered.slice(0, limit)`、`hasMore = filtered.length > limit`；`loadMore()` 改为
    `limit = Math.min(limit + PAGE_SIZE, filtered.length)`，保证 `@load` 反复触发也不会越过总数、
    `hasMore` 能收敛为 false。顺带修掉既有 bug：原判定 `rows.length > limit` 用的是**未过滤**的
    `rows`，搜索时会出现「加载更多」却点不出新数据。
  - 模板：删掉 `ScList` 内两行 `.mobile-more`（按钮 + `common.state.noMore`），在 `</ScList>` 之后、
    `ScPanel` 默认槽内放 `<ScLoadMore :has-more="hasMore" :count="visible.length" @load="loadMore" />`
    ——与 `DocLibraryView` / `LogsView` 的标准层级一致（`ScLoadMore` 与 `ScList` 并列）。
    省略 `loading`（组件默认 false）：本地切片没有请求中态，「加载中...」不会出现；
    `canLoad()` 退化为 `hasMore`，哨兵仍以 `.view` 为 root、`rootMargin 240px` 提前触发。
    `.notes-empty` 是 `absolute inset:0`，不占流内位置，不影响哨兵。
  - 文案与样式由组件统一：`.sc-load-more`（`--sc-on-surface-hint` / `--sc-font-xs` /
    `--sc-space-3`）取代 `.mobile-more`（`--muted` / 12px / padding 12px），视觉等价；
    「可加载但未触发」时 `#default` 槽为空白占位，滚到底自动加载下一页，点按钮消失。
    这也把便签从「点按钮加载」划入上滑加载范围，`mobile.css` 的 `.mobile-more` 仍供其余 6 处使用。
  - 验证：`npm run build` 通过（1.98s）；按 `mobileNav-*.js` 引用定位生效 chunk
    `AppNotesView-BGPcr5L9.js`，编译出 `d(ue,{"has-more":ct.value,count:K.value.length,onLoad:ft})`
    （`ue` = `ScLoadMore`、`ct` = `hasMore`、`K` = `visible`、`ft` = `loadMore`），
    含 `Math.min(k.value+E,G.value.length)` 与 `layout:\`fill\`` / `variant:\`cards\``；
    `ScLoadMore-*.js` 保持原 props 未改，便签生效 CSS 仍为 `.sc-panel__body{padding:12px 16px;position:relative}`。

- **全屏 Activity 风格对话框收敛：`ScFullscreenDialog`**：讨论「是否需要全屏对话框、模拟标准 Activity 窗口
  且有返回按钮」时核查发现该能力**已存在**：`.ap-subview + .ap-subbar + .ap-subbody` 三件套
  （`fixed inset:0; z-index:80`、品牌色 appbar、`ScIcon arrow_back`、滚动内容区），8 处用在 4 个 app 页，
  且各页已用 `useBackHandler` 接入系统返回键；另有 `ScDialog`（遮罩卡片）、`.ap-dialog`（底部/居中弹层）、
  桌面 `.dialog-mask` 共四套并存。结论是「能力不缺，缺的是收敛」，用户选**方案 A**（新建独立组件，
  不给 `ScDialog` 加 `fullscreen` 变体、也不复用与 `mobileNav` 强耦合的 `ScPage`），并明确
  **现有非 `ScDialog` 组件后续都会进行收敛**。
  - 新增 `src/components/ScFullscreenDialog.vue`（移动平台专属，§3）：窗口骨架 + `back` 函数拦截 +
    `useBackHandler` + sc 令牌 appbar。层级保持 80/90，使「编辑器未保存 → 确认框」仍能叠加。
  - 迁移 8 处：contacts（详情 / 编辑）、sms（详情 / 编辑）、notes（编辑）、otp（info / edit / add）。
    统一形态 `<ScFullscreenDialog v-else... :open="true" :title='...' :back="..." body-class="...">`：
    外层 `v-if/v-else` 分支继续管挂载，组件 `open` 恒 true；返回箭头 `back` 直接复用页面原函数
    （`requestCloseEditor` / `closeEditor` / `backToList`，详情用 `() => (detail = null)`），
    系统返回键经组件内 `useBackHandler` 走同一个 `onBack`，不会绕过未保存确认。
    `#actions` 收原 appbar 右侧工具按钮，`.ap-bottom-actions` / `.totp-footer` 收进 `#footer` 槽。
  - 删掉各页 `.ap-subview` / `.ap-subbar` / `.ap-subbody` 三层 div，原 `.ap-subbody` 的额外类名
    改由 `bodyClass` 透传到组件滚动 body；页面 scoped 覆盖相应改为
    `:deep(.sc-fullscreen-dialog__body.xxx)`（提高特异性以稳定覆盖组件默认 `padding:var(--sc-space-3)`）：
    contacts 的 `.contacts-detail-body/.contacts-edit-body`、sms 的 `.sms-detail-body/.sms-edit-body`、
    otp 的 `.totp-info-body` 与新增 `.totp-form-body`（`padding:0`，由 `.totp-form` 自管内边距）、
    notes 的 `.ap-subbody` → `:deep(.sc-fullscreen-dialog__body.notes-editor-body)`（保留 flex column）。
    `app.css` 中已零引用的 `.ap-subview/.ap-subbar/.ap-subtitle/.ap-subbody` 定义删除，
    仅保留仍被 3 处使用的 `.ap-bottom-actions`。
  - 配套 `FullscreenDialogExample.vue` + registry `platform` 条目 + ScDemo 小节 + docs §3/§5/§6 与
    AGENTS 组件清单。后续收敛 `.ap-dialog` 表单 / 选择器时按 §3 的定位迁入本组件。

  配套 `LoadMoreExample.vue` + registry platform 组 + ScDemo 小节。

- **移动端联系人确认框收敛到 `ScDialog`**：用户要求「删除、未保存提示等对话框替换为 ScDialog」。核查
  `AppContactsView` 有 3 处 `.ap-dialog-mask.ap-center-mask` 手写居中确认框（`dialog` 单值取
  `delete` / `discard` / `systemImport`），互斥且都是「一句提示 + 底部按钮」，正属 `ScDialog` 职责；
  页面另有一条 `useBackHandler(dialog, ...)` 专门给手写框接管系统返回键。
  - 层级修正（`src/components/ScDialog.vue`）：`.sc-dialog__mask` `z-index:50` → `100`。原值低于
    `ScFullscreenDialog` 的 80，会让「编辑器未保存 → 丢弃确认」被全屏窗口盖住；100 同时高于
    `.ap-dialog-mask` 的 90，桌面 `.dialog-mask` 保持 50。
  - 页面改动：三处 `div` 弹层合并为单个
    `<ScDialog :open="!!dialog" :title="dialogTitle" @close="dialog = null">`，`dialogTitle` /
    `dialogHint` computed 按 `dialog` 切已有 i18n key（无新增文案），`#actions` 内三分支沿用原按钮
    （取消 / 删除 danger / 丢弃 danger / 保存 / 确认 primary）；删除页面级
    `useBackHandler(dialog, ...)`，返回键由 `ScDialog` 内部注册，组件 setup 晚于页面故位于栈顶。
    scoped 补 `.contacts-dialog-hint{margin:0;line-height:1.6}` 与
    `:deep(.sc-dialog__actions .sc-button){flex:1;justify-content:center}` 保留旧居中框等宽按钮观感，
    其余外观（遮罩 / 卡片 / 标题 / 内容 / 底栏 / 返回键）交给组件。
  - 验证：`npm run build` 通过（1.97s）；按 `mobileNav-Bqx5Bov3.js` 定位生效 chunk
    `AppContactsView-ton2KJ6t.js`，含 `import{t as oe}from"./ScDialog-BAz6ZhG_.js"` 与
    `m(oe,{open:!!B.value,title:Ot.value,onClose:...},{actions:...})`，`ap-dialog-mask` / `ap-hint` 零残留；
    `ScDialog-DAEiuKmL.css` 含 `z-index:100`；生效 CSS `AppContactsView-DuWR7znY.css` 含
    `[data-v-bdd0a47b] .sc-dialog__actions .sc-button{flex:1;justify-content:center}`。
    另用 `createRenderer` 假 DOM 挂载 + 真实 `useBackHandler` 模块验证返回栈顺序：
    `consumeBack()` 依次消费 `dialog` → `editor`，且 `dialog` 关闭后自动注销 handler。
  - 其余 `.ap-dialog` 弹层（sms / notes / gtd / photo / otp / calllog / music 等）已在下一轮全量收敛（见下条）。

- **移动端 `.ap-dialog` 全量收敛到 `ScDialog`**：用户要求「项目中的 ap-dialog 统一替换为 ScDialog」。
  盘点 23 处 `.ap-dialog-mask`（11 个文件 + 上一轮已迁的 contacts），两种形态：
  `.ap-center-mask + .ap-center-dialog` 居中确认框（`.ap-center-dialog .ap-dialog-actions .btn{flex:1}`
  等宽按钮）与无 `ap-center-mask` 的底部表单 / 选择器（`.ap-dialog` 圆角 `16px 16px 0 0`、
  padding 含 `--inset-bottom`）。按用户要求统一收敛为 `ScDialog` 居中卡片，不再保留两套弹层骨架。
  - 迁移形态：单值 `dialog`（字符串或对象）的多个 `v-if/v-else-if` 块合并为**一个** `ScDialog`
    （`:open="!!dialog"` + `@close="dialog = null"`，标题用模板内三元切已有 i18n key，
    内容与 `#actions` 按 `dialog` 分支）；独立布尔态用 `v-model:open`
    （`MobileLayout` 的 `exitConfirm`、sms 的 `typePicking`）。otp 的 choice 与 delete
    因内容差异大拆为两个 `ScDialog`。共 12 个文件 14 处 `ScDialog`，无新增文案。
  - 删掉所有页面级 `useBackHandler(dialog, ...)` / `useBackHandler(typePicking, ...)` 与
    `MobileLayout` 的 `useBackHandler(exitConfirm, ...)`，返回键由 `ScDialog` 内部接管；
    无剩余调用的文件同步删 `useBackHandler` import，保留 notes / otp / sms 其余 handler
    与 `MobileLayout` 的 `consumeBack`。
  - 样式：`mobile.css` 删 `.ap-dialog-mask / .ap-dialog-mask.ap-center-mask / .ap-center-mask .ap-dialog /
    .ap-dialog / .ap-dialog h3 / .ap-dialog-actions / .ap-center-dialog` 及按钮等宽规则，
    保留通用 `.ap-field / .ap-field>span / .ap-input / .ap-select / .ap-textarea / .ap-hint`；
    每个迁移文件补 `:deep(.sc-dialog__actions .sc-button){flex:1;justify-content:center}`
    延续等宽按钮观感（music detail / music header / photo albums 三个原本无 `<style scoped>`
    的文件新增样式块）。`ScDialog` 的 `class` 经 `$attrs` 落到组件根，故 gtd 的
    `class="gtd-edit-dialog"` 让 `.gtd-edit-dialog .gtd-card` / `.gtd-edit-dialog .ap-textarea`
    继续生效；otp 删 `.totp-mask / .totp-chooser / .totp-chooser h3`、保留 `.totp-chooser-list`；
    sms 的 `.ap-dialog-list / .ap-dialog-item` 改名 `.sms-type-list / .sms-type-item`。
  - 层级与注释：最终 `ScFullscreenDialog` 50 < `ScDialog` 100（桌面 `.dialog-mask` 仍 50），
    两个组件的头部 / 样式注释同步去掉已删除的 `.ap-dialog-mask` 90 并修正旧的 80 数值。
  - 验证：`npm run build` 通过（1.72s）；`ScDialog` 因被多入口共享提升进主包
    `index-Bi2FCIAa.js`（`__name:"ScDialog"` + `useBackHandler(()=>open,requestClose)`），
    CSS 在 `index-BSslDK58.css` 含 `z-index:100`；按 `mobileNav-i_jS0mXt.js` 定位 7 个生效
    app chunk 均含 `onClose:` / `actions:` 且 `ap-dialog-mask` 零残留；`src` 全量 grep
    `ap-dialog` 零命中。Vite `ssrLoadModule` 编译验证 14 个 SFC 全 OK（calllog / music / photo
    等 5 页未进生产包，故 build 不覆盖、必须单独编译验证）；另用 `@vue/compiler-sfc` 编译
    `ScDialog.vue` + `createRenderer` 假 DOM 真实挂载两个实例，验证「只渲染打开的遮罩、
    返回键与点遮罩各关闭一次并 emit close、`v-model:open` / `:open + @close` 两种契约」，PASS。
- **桌面 / common 手写弹层全量收敛到 `ScDialog`**：用户「一起处理吧」承接上条未覆盖的桌面端
  `.dialog-mask` 骨架。盘点 24 处 `dialog-mask`，分布 13 个文件（桌面 15：contacts / sms /
  otp×3 / gtd×2 / BindView×2 / remote Device·Public·Secret×2 / Trash；移动 5：ChoiceDialog /
  ProfilesView / RemoteSpaceView×3；common `SyncFolderEditor` 4）。
  - 形态：`<div class="dialog-mask" @click.self>` + `<div class="dialog">` + `h3.dialog-title` +
    `.dialog-actions` → `<ScDialog :open="..." :title='...' @close="...">`，内容进默认槽、按钮进
    `#actions`；单值 / 对象态用 `:open="!!x" + @close`，布尔态可 `v-model:open`。**props 表达式在父
    渲染时立即求值**（插槽才延迟执行），故原 `v-if="dialog"` 内的 `dialog.title` 提成 `:title`
    后必须写 `dialog?.title || ""`，否则弹层关闭（`dialog=null`）时抛 `TypeError`；
    4 个 remote 页已按此处理。自定义宽度改用
    `width` prop（contacts 720 / otp 600 / sms 540 / BindView 320·620 / picker 520 /
    SyncFolderEditor 620·移动端 `100%`），特殊 `max-height` 用 `class` 经 `$attrs` 落到组件根 +
    `:deep(.sc-dialog)` 覆盖（gtd / ProfilesView sync / SyncFolderEditor）。
  - **表单语义**：contacts / sms / otp 的 `<form @submit.prevent>` 原以 `native-type="submit"`
    按钮提交。ScDialog 的 `#actions` 在 `footer`、表单在默认槽，故保留 `<form id="...">`，
    提交按钮加 `form="..."`（HTML5 跨层级关联，ScButton 由 `$attrs` 透传到原生 button），
    并在 form 内补 `<button type="submit" hidden>` 恢复多输入框时的回车隐式提交。
  - **`SyncFolderEditor`**（common，桌面卡片 / 移动端全屏双形态）：主壳用
    `<ScDialog :open="true" :close-on-mask="!mobile" :width="mobile ? '100%' : '620px'" @close="close()">`，
    移动端 `:style` 内联覆盖遮罩 padding / 背景；`.editor-bar`（返回 / 标题 / 删除）与 `.tabs`
    放 `#header` 槽固定顶栏，`.dialog-body` 放默认槽，按钮放 `#actions`；`.editor-full :deep(.sc-dialog)`
    去 gap / 圆角 / 阴影并铺满，`.editor-full :deep(.sc-dialog__actions)` 保住底部固定操作条，
    标题类改名 `.editor-title` 并补桌面字号规则。3 个子弹层（deleting / picker / remote）同样收敛，
    picker / remote 用 `:close-on-mask="false"` 保持原「不能点遮罩关闭」；    删 `.picker-mask` /
    `.confirm-mask` 的 z-index 80/90（ScDialog 同为 100，靠 DOM 顺序叠放）。
    **后续已调整**：见 §4 最后一条「`SyncFolderEditor` 拆成内容组件」，本段为当时的迁移记录。
  - 返回键：删除 `mobile/local/FoldersView` 的 `useBackHandler(editorOpen, ...)`、
    `ProfilesView` 4 个、`RemoteSpaceView` 3 个重复注册，统一交给 ScDialog 内部；
    `ChoiceDialog.vue` 保留为业务封装（选项列表），内部骨架换成 ScDialog。
    `ProfilesView` / `RemoteSpaceView` / `ChoiceDialog` 补 `:deep(.sc-dialog__actions .sc-button){flex:1}`
    延续移动端等宽按钮观感。**后续已调整**：见 §4 最后一条「`ChoiceDialog` 标准化 →
    `ScChoiceDialog`」，该业务封装已删除，等宽按钮规则移入标准组件。
  - CSS：`main.css` 删 `.dialog-mask / .dialog / .dialog-title / .dialog-actions` 四条骨架规则
    （保留 `.dialog-text / .dialog-input`），`mobile.css` 删死规则 `.mobile .dialog-actions .btn`。
    至此 `src` 全量 grep `dialog-mask` / `dialog-title` / `dialog-actions` 零命中。
  - 验证：`npm run build` 通过；Vite `ssrLoadModule` 单独编译 14 个改动 SFC 全 OK；
    产物 CSS 旧骨架类零命中、`index-*.css` 含 `sc-dialog__mask` 且 `z-index:100`，
    `AppContactsView-*.js` 等含 `form:"...-form"` 与 `native-type:"submit"` 关联；
    `@vue/server-renderer` 真实渲染 ScDialog 验证「默认标题 + #actions / #header 覆盖 + width /
    open=false 不渲染」PASS；57 处 `ScDialog` 调用契约（`v-model:open` 或 `@close`）零异常。

- **「`SyncFolderEditor` 做如下调整」→ 内容组件与窗口包装分离**：用户要求 ① 组件本身只负责
  编辑内容的布局交互；② 桌面端与移动端分别自行用 `ScDialog` / `ScFullscreenDialog` 包装。
  - `src/views/common/SyncFolderEditor.vue`：删主壳 `<ScDialog :open="true" ...>`、`#header` 槽、
    `.editor-bar`（返回 / 标题 / 删除）、`isMobile()` 与 `mobile` 变量、`.editor-full` 全屏覆盖样式
    和 `.editor-bar .editor-title` / `@media` 中 `.picker-dialog` 死规则。根改为 `<div class="sync-editor">`
    （flex column、`min-height:100%`）：`.tabs` 用 `position:sticky; top:0` 固定在包装器滚动区顶部，
    `.dialog-body` `flex:1`，新增 `.editor-actions` 用 `sticky; bottom:0` 固定取消 / 保存按钮；
    背景统一 `var(--sc-surface, var(--panel))`。3 个内部编辑子弹层（删除确认 / 本地目录 / 远端目录）
    仍属编辑交互，保留 `ScDialog`（遮罩 100 > `ScFullscreenDialog` 50，可叠在全屏窗口上）。
  - 新增 `showCancel` prop（默认 true）控制底部取消按钮；`close()` 改名 `requestClose()` 并返回
    布尔（`busy` / `pickerOpen` / `remoteOpen` 时返回 false 不 emit close），`defineExpose({ requestClose, askDelete })`
    供包装方转发关闭与 appbar 删除。`onMounted` 的相册权限查询不再带 `!mobile` 守卫。
  - `desktop/local/FoldersView.vue`：`<ScDialog v-if="editorOpen" v-model:open="editorDialogOpen"
    :title="editorItem?.id ? ... : ..." width="620px" @close="requestCloseEditor">` 包 `<SyncFolderEditor ref="editorRef">`；
    `watch(editorOpen)` 打开时重置 `editorDialogOpen`，`requestCloseEditor` 转发 `requestClose()`，
    返回 false 时恢复 open，避免内部弹层打开时对话框被关掉。内容组件的 `@close` 关闭 `editorOpen`。
  - `mobile/local/FoldersView.vue`：`<ScFullscreenDialog v-if="editorOpen" :open="true" :title=...
    :back="requestCloseEditor" @close="editorOpen = false">` 包同一个内容组件，`:show-cancel="false"`
    （appbar 已有返回箭头）；`#actions` 放 appbar 删除按钮（`editorItem?.id` 时显示，
    `editorStatus?.watch === WATCH.RUNNING` 禁用，点 `@click="editorRef?.askDelete()"`）。
    返回箭头与系统返回键走 `back` 函数 → `requestClose`，被子弹层拦截时不关窗口。
    页面自身的列表删除确认 `ScDialog` 保持不变。
  - 验证：`npm run build` 通过（2.23s）；产物共享 chunk 含 `expose({requestClose:...,askDelete:...})`、
    `sync-editor` / `editor-actions`；桌面 `FoldersView-*.js` 含 `width:"620px"` + `onUpdate:open`
    + 标题三元，移动 `FoldersView-*.js` 含 `back:` + `#actions` 的 `askDelete` 调用；
    源码 `editor-full` / `isMobile` / 旧标题类零命中。Vite `ssrLoadModule` 编译 5 个相关 SFC 全 OK；
    `@vue/server-renderer` 渲染包装契约（桌面 mask/title/width/#actions/默认槽，移动
    appbar/标题/#actions/body 默认槽）PASS。
- **移动 `FoldersList.vue` 整合进 `FoldersView.vue`**：`FoldersList.vue` 只被
  `mobile/local/FoldersView.vue` 单页引用，属页面专属子组件，删除文件并把内容并入父页：
  - `<FoldersList :rows :loading :busy :active :gate-banner @事件>` 的 7 个 emit 与 5 个 props
    全部取消；列表根 `<ScPage layout="flush">`（含 `#actions` 的「+ / 更多」、`mf-menu` 菜单、
    常用目录 `ScDialog`、gate banner、空态、`ScSwipeRow` 列表、`.mobile-more` 尾部）直接成为
    `FoldersView` 模板首块；两个窗口 / 确认弹层（`ScFullscreenDialog`、列表删除 `ScDialog`）
    仍为并列根元素。
  - 原 `:rows="rows.map(...)"` 改为父页 `displayRows` computed（把 `folderStatus[id]` 合并到行上），
    模板中 `rows` 引用统一换成 `displayRows`；`emit("create"/"view"/"edit"/"logs"/"toggle"/
    "add-common"/"restore")` 改为直调 `openCreate` / `openFolderSync` / `openEdit` /
    `openFolderLogs` / `toggleWatch` / `addCommonFolders` / `restoreFolders`，`closeOpenSwipe()`
    保留在对应入口。子组件版 `openEdit` 与父页同名，已删除并在 `onSwipeAction` 的 edit 分支
    补 `closeOpenSwipe()`。
  - import 合并：`ScPage` / `ScSwipeRow` / `syncCommonFolderCandidates` / `watchStatusText` /
    `closeOpenSwipe` / `useBackHandler`；`menuOpen` 的 `useBackHandler` 保留（菜单非 ScDialog），
    常用目录 `ScDialog` 的返回键仍由组件内部接管。scoped 样式 31 条 `mf-* / .sync-gate-banner /
    .mf-create-btn` 等整体并入父页 `<style scoped>`。
  - 验证：`npm run build` 通过（3.09s）；`mobileNav` 引用的生效 chunk `FoldersView-*.js` 含
    `mf-menu` / `mf-dialog-item` / `sync.folders.commonDialogTitle` / `onUpdate:open` 等，
    CSS 产物含全部 `mf-*` 规则；对比合并前两文件，31 个 i18n key、32 个函数零丢失（新增的
    `createTitle` / `editTitle` / `requestCloseEditor` 来自上一轮），仅 `mobile-folders` 类随
    外部改动消失。Vite `ssrLoadModule` 编译 6 个相关 SFC 全 OK；`@vue/compiler-sfc`
    `compileTemplate` 模板错误 0、`_ctx` 只剩 `$t`（无未定义 setup 变量）。
  - **约定**：只被单一页面引用的页面专属列表 / 面板子组件不单独建文件，直接并入页面，
    避免一层无意义的 props / emit 转接。
- **`SyncFolderEditor` 标签栏换用 `ScTabs`**：手写 `.tabs/.tab`（含 `.tab:hover`、`.tab.active`
  与 `@media` 里的 `.tabs/.tab` 规则）全部删除，改为
  `<ScTabs v-model="activeTab" :items="TABS" class="editor-tabs" />`；`TABS` 的 `label`
  改为 `labelKey`（`sync.tab.basic/policy/include/exclude`，4 个 key 不变），由组件内
  `$t(item.labelKey)` 渲染。`activeTab` 与 4 个 `<template v-if/v-else-if>` 分支不变，
  `@change` 不需要（v-model 已驱动分支）。
  - 标签栏的 sticky 固定属包装器滚动链路，不能丢：`class="editor-tabs"` 经 `$attrs`
    合并到 `ScTabs` 根 `.sc-tabs`，内容组件写 `:deep(.sc-tabs.editor-tabs)`（0,3,0 特异性，
    稳定高于组件自身 `.sc-tabs[data-v]`）覆盖 `position:sticky; top:0; z-index:1; flex:none;
    margin-top:0; overflow-x:auto; background:var(--sc-surface,var(--panel))`。
    `ScTabs` 自带的桌面下划线与 `[data-platform="mobile"] .sc-tabs` 居中 / 去下划线规则保留。
  - 验证：`npm run build` 通过（1.83s）；共享 chunk `useSyncStatus-*.js` 编译出
    `modelValue` + `"onUpdate:modelValue"` + `items` + `class:"editor-tabs"`，CSS
    `useSyncStatus-*.css` 含 `[data-v-*] .sc-tabs.editor-tabs{...position:sticky;top:0...}`；
    Vite `ssrLoadModule` + `@vue/compiler-sfc` 编译 2 个 SFC 模板错误 0；用真实 `ScTabs`
    组件 `renderToString` 渲染验证 `class="sc-tabs editor-tabs"` 落到根、`role=tablist`、
    4 个 `role=tab`、`aria-selected="true"`、`labelKey` 经 `$t` 出中文，全 PASS。
  - **约定**：页内选项卡一律 `ScTabs` + `labelKey`，不再手写 `.tabs/.tab`；需要 sticky /
    覆盖容器样式时用 `class` 经 `$attrs` 落到组件根并写 `:deep(.sc-tabs.xxx)`，
    不要改组件内部样式。
- **分段选择器标准化：`ScSegmented`**：用户要求把桌面待办界面的 `.seg` 标准化并给出建议名称。
  盘点发现两套手写分段结构：`main.css` 的全局 `.seg / .seg-item / .seg-item.active`
  （胶囊式，桌面待办 `AppGtdView` 用）与 `SyncFolderEditor` 内的 scoped `.seg / .seg-item`
  （表单内紧凑拼合式，无 padding、相邻 border-left、active 用 accent-soft 底色），
  另有 `mobile.css` 的 `.mobile .seg-item { height:34px }` 尺寸适配。二者交互语义相同
  （一组互斥按钮、切换有副作用），且都不属于 `ScTabs` 的选项卡形态，故新建独立组件收敛。
  - **命名建议 `ScSegmented`**（Segmented Control）：业界通用叫法（iOS / Material /
    Ant Design 同名），与 `ScTabs` 明确分工；全拼符合 `Sc*` 命名习惯，不沿用 `.seg` 缩写。
    备选 `ScSegmentedControl`（语义完整但偏长）、`ScSegmentGroup`（易与 `ScInputGroup`
    这类纯拼合容器混淆）。
  - 新增 `src/components/ScSegmented.vue`：`v-model` + `items`（`{ key, label | labelKey,
    disabled? }`，与 `ScTabs` 同一契约，`key` 可为 `null`）、`ariaLabel`、`@change`；
    `role="radiogroup"/"radio"` + `aria-checked` + ←/→/Home/End（跳过禁用项）；
    桌面 28px / `data-platform="mobile"` 34px 行高沿用旧 `.mobile .seg-item`。
    `class` 等 `$attrs` 落到根 `.sc-segmented`。
  - 迁移两处：`AppGtdView` 的 `FILTERS` 从 `value/label` 改 `key/labelKey`，
    `setFilter`（自写相等守卫 + 赋值 + 请求）改为 `onFilterChange`（只做 `notice=""` + `load()`），
    **`v-model` 已同步更新 `filter`，`change` 里再做相等判断会因值已更新而误判返回**；
    `SyncFolderEditor` 的 `NODES` 同样改 `key/labelKey`，`v-model="form.remoteNode"` +
    `@change="setNode"` 保留 `suggestRemotePath(true)` 联动副作用。
    紧凑拼合外观统一为胶囊式（选中项由 accent-soft 底色改为表面色块 + 主色字 + 轻阴影），
    这是标准化的预期视觉收敛。
  - CSS：`main.css` 删 `.seg / .seg-item / .seg-item.active` 三条全局规则，
    `mobile.css` 的 `.mobile .seg-item` 从与 `.mobile .chip` 共用的规则中摘除（`.chip` 保留），
    `SyncFolderEditor` 的 4 条 scoped `.seg*` 规则删除。
    至此 `src` 全量 grep `class="seg"` / `.seg-item` 零命中（仅组件注释留历史名）。
  - 配套 `SegmentedExample.vue` + registry `base` 条目 + ScDemo 小节 + docs/AGENTS 同步。
  - 验证：`npm run build` 通过（2.12s）；产物 `ScSegmented-DCwOqiUd.js` 编译出
    `role:radiogroup` / `role:radio` / `aria-checked` / `key:r.key??i`（null key 安全）
    与 `labelKey` 的 `$t` 调用，CSS `ScSegmented-HKUsMeZQ.css` 含全 sc 令牌与
    `[data-platform=mobile] .sc-segmented__item{height:34px}`；
    `AppGtdView-BnGCk5u4.js` 含 `ce,{modelValue:L.value,"onUpdate:modelValue":...,items:O,
    "aria-label":$t("common.field.status"),onChange:ot}`，`useSyncStatus-BknT7Ld9.js` 含
    `"onUpdate:modelValue":...J.value.remoteNode=...,items:re,onChange:Un`。
    Vite `ssrLoadModule` + `compileTemplate` 编译 5 个 SFC 模板错误 0；
    `@vue/server-renderer` 渲染验证 radiogroup / aria-checked / active / labelKey / disabled 全 PASS；
    `@vue/compiler-sfc` 编译客户端版 + `createRenderer` 假 DOM 真实挂载，用响应式父组件模拟
    v-model，验证「emit 顺序 update→change、重选不 emit、disabled 不 emit、
    ArrowRight 跳过禁用项并移动焦点、v-model 回写 active」，全 PASS。
  - **约定**：筛选 / 枚举值切换一律 `ScSegmented`（`v-model` + `items`，`labelKey` 走 i18n），
    页内选项卡一律 `ScTabs`；不再手写 `.seg / .seg-item`。`v-model` 已更新状态，
    `change` 只放业务副作用，不要重复做相等守卫；`key` 用 `null` 表示「全部」等空值项。
- **`AppBarMenu` 标准化 → `ScOverflowMenu`（后续已合并为 `ScPopupMenu`，见下一条）**：`views/mobile/app/AppBarMenu.vue` 是移动「应用」包
  顶栏溢出菜单（6 页共用），非 `Sc*` 前缀、样式散落在 `views/mobile/app/app.css` 的
  `.ap-menu / .ap-menu-pop`、触发按钮借用 `mobile.css` 的 `.appbar-btn` 全局类，
  且 items 用已翻译的 `label` 字符串、事件名 `@action`，与体系其它控件的
  `labelKey` / `@select` 契约不一致。
  - **命名建议 `ScOverflowMenu`**（Overflow Menu）：准确描述「顶栏放不下的操作收进 more 菜单」
    这一交互，不绑死 appbar 位置；与 `ScTabs` / `ScSegmented` 同属选择型控件，
    也便于后续承接桌面下拉菜单。备选 `ScPopupMenu`（通俗但偏泛）、
    `ScAppBarMenu`（最小改动但绑死位置）、`ScMenu`（过泛，易与分段 / 导航菜单混淆）。
  - 新建 `src/components/ScOverflowMenu.vue`：根 `div.sc-overflow-menu`（不再是 `span.ap-menu`），
    图标触发 + `role="menu"` 弹出层；`items` 支持 `labelKey | label`、`item.disabled`，
    `ariaLabel` 默认 `$t('common.field.actions')`、`disabled` prop、`@select`；
    `useBackHandler` 接管返回键，`document` 点击用 `root.contains` 判定外部点击（不再用
    `closest(".ap-menu")`），另补 Escape 收起、`aria-haspopup` / `aria-expanded` / `menuitem` ARIA
    与 `focus-visible` 焦点环。样式全部移入组件 scoped 块并走 sc 令牌
    （`--sc-on-secondary` 浅色图标、`--sc-surface` 浅底、`--sc-shadow-lg`、
    `--sc-radius-md`、`--sc-space-*`），`top: calc(100% + 2px)` 等价于旧 `top:42px`，
    `z-index:95` 层级不变。
  - 6 个页面（`contacts / calllog / sms / otp / gtd / notes`）改 import 与调用：
    `<ScOverflowMenu :items="menuItems" @select="onMenu" />`；`menuItems` 里 35 处
    `label: t("x")` → `labelKey: "x"`，由组件内 `$t` 渲染（`selectMode` 依赖的 computed 保留）。
    脚本按 `{ key, label }` 形态机械替换并逐文件断言命中数，contacts 的详情字段
    `{ icon, label, value }` 不受影响。`calllog` 页在 `mobileNav.js` 中本就注释未注册，
    不进生产包，但仍同步迁移。
  - CSS 与注释：`app.css` 删 4 条 `.ap-menu*` 规则；`ScPage.vue` 的
    `.sc-page--mobile .sc-page__actions > :deep(button)` 注释更新——新组件根是 div、
    触发按钮与菜单项都是孙级，规则不命中，组件自持前景色，避免白底白字导致菜单空白。
    `src` 全量 grep `AppBarMenu` / `ap-menu` 零命中（其它 `@action` / `label: t(` 属
    `ScSwipeRow` 的 actions 契约，不在本轮范围）。
  - 配套 `OverflowMenuExample.vue` + registry `base` 条目 + ScDemo 小节（品牌底小条模拟
    appbar，浅色图标可见）+ docs/AGENTS/memory 同步。
  - 验证：`npm run build` 通过（1.89s）；产物 `ScOverflowMenu-CBt8WYqd.js` 编译出
    `role:menu` / `menuitem` / `aria-haspopup` / `labelKey` 的 `$t` 调用，
    `ScOverflowMenu-BZtI5OOU.css` 含全 sc 令牌、`z-index:95`、`top:calc(100% + 2px)`；
    5 个生效页面 chunk 均含 `items:...` + `onSelect:...` + `labelKey`（数量 10/10/1/2/8 对应
    contacts/sms/otp/gtd/notes）；Vite `ssrLoadModule` + `compileTemplate` 编译 10 个 SFC
    模板错误 0；`createSSRApp/renderToString` 验证 closed 态 ARIA 与图标；
    `@vue/compiler-sfc` 编译客户端版 + `createRenderer` 假 DOM（注入假 `document` 监听），
    验证「打开 / role=menu / labelKey 走 $t / disabled 不 emit / 选中 emit key 并收起 /
    外部点击 / Escape / 系统返回键消费并收起」全 PASS。
  - **约定（已由下一条 `ScPopupMenu` 约定取代）**：顶栏溢出菜单一律 `ScOverflowMenu`
    （`items` 用 `labelKey`，动作走 `@select`），不再手写 `.ap-menu` / `.appbar-btn` 菜单组合；
    菜单类组件的关闭语义（返回键 / 外部点击 / Escape）由组件内聚，
    页面不要重复注册 `useBackHandler`。
  - **后续建议（已按下一条执行）**：桌面 `components/ActionMenu.vue` 是同类下拉菜单
    （文字 + caret 触发、`$t(item.label)`、`@select`、`role=menu`、Escape），被桌面 contacts / sms
    的导入导出菜单用；建议后续改名 `ScActionMenu` 或与 `ScOverflowMenu` 合并为一套菜单组件。
- **`ScOverflowMenu` + `ActionMenu` 合并 → `ScPopupMenu`（方案 A）**：用户提出「把 trigger 抽出来
  由用户指定，然后合并，统称 `ScPopupMenu` 更好？」，核对两边契约后确认：逻辑层完全一致
  （开关 + 选中 + 返回键 / 外部点击 / Escape 三套关闭语义 + `menu`/`menuitem` ARIA），
  差异只在触发形态（图标 vs `ScButton` 文字 + caret）、左右贴边（`right:0` vs `left:0`）、
  `min-width`（148 vs 180）、`z-index`（95 vs 30）与旧变量 vs sc 令牌。合并后命名
  `ScPopupMenu`（Android `PopupMenu` 同名，锚定弹出菜单，不绑 appbar / action，
  与 `ScDialog` / `ScFullscreenDialog` 分层清晰）——这是在「合并两处」前提下的最优命名，
  上一条里把它列为「偏泛备选」的判断基于「只做溢出菜单」的旧前提，已更新。
  - 新组件 `src/components/ScPopupMenu.vue`：`#trigger` 作用域插槽
    `{ open, toggle, bind }` + **内置默认 `more` 图标触发**（不传插槽时），
    `bind` 是 `computed`（`aria-haspopup` / `aria-expanded` / `disabled` / `onClick`），
    解决「插槽方案会丢触发按钮 ARIA」这一主要代价；`disabled` prop 同时作用于内置触发与 `bind`。
    `align="start|end"` 生成 `.sc-popup-menu--start/--end` 控制 `left/right`；
    `top: calc(100% + 2px)`、`z-index:95`、`min-width:160px`，
    `[data-platform="mobile"]` 收窄到 148px；`.sc-popup-menu__caret` 与移动端皮肤
    放独立非 scoped `<style>` 块（插槽内容由父组件编译，scoped 命中不了）。
  - 迁移：6 个移动页 `ScOverflowMenu` → `ScPopupMenu` 并加 `align="end"`（用内置触发，零样板）；
    桌面 contacts / sms 共 4 处 `ActionMenu` → `ScPopupMenu` + `#trigger` 插槽
    （`ScButton v-bind="bind"` + `<span class="sc-popup-menu__caret" />`），
    `importItems/exportItems` 的 `label` → `labelKey`（`ScTable` 的 `columns.label` 不动），
    contacts 的 `@select="exportFile"` 规范为 `exportFile()`——`useSms.exportFile(format="json")`
    有默认参数，不能让 `key` 混进去。
    `ScOverflowMenu.vue` / `ActionMenu.vue` / `OverflowMenuExample.vue` 删除，
    示例改 `PopupMenuExample.vue`（同时演示内置触发与自定义触发）、
    registry `popupMenu`、ScDemo 双触发小节、`ScPage.vue` 注释同步。
  - 验证：`npm run build` 通过（2.26s）；产物 `ScPopupMenu-DY7TRg68.js` 编译出
    `renderSlot("trigger", { open, toggle, bind })` 带 fallback、`align` class、`$t(labelKey)`，
    `ScPopupMenu-BNyrHmlR.css` 含 `--start/--end` 贴边、`.sc-popup-menu__caret` 全局类、
    `[data-platform=mobile] .sc-popup-menu__pop{min-width:148px}`；
    移动页 chunk 含 `align:"end"`，桌面页 chunk 含 `{trigger:r(({bind:e})=>[f(b,m(_(e)),...)])`
    与 `sc-popup-menu__caret`；`ssrLoadModule` + `compileTemplate` 编译 12 个 SFC 模板错误 0；
    `renderToString` 验证默认触发与插槽触发的 ARIA；客户端编译版 + `createRenderer` 假 DOM
    验证「align / 默认触发全套关闭语义与选中 / 插槽 bind ARIA 与 disabled 透传 /
    插槽触发打开与选中 / disabled prop 不打开」，全 PASS。
  - **约定**：锚定弹出菜单一律 `ScPopupMenu`；触发形态由页面指定（默认 `more` 图标，
    自定义走 `#trigger` 并 `v-bind="bind"`），`items` 用 `labelKey`、动作走 `@select`；
    关闭语义由组件内聚，页面不要重复注册 `useBackHandler`。
- **`ChoiceDialog` 标准化 → `ScChoiceDialog`**：`views/mobile/profiles/ChoiceDialog.vue` 原是
  「我的」页专属子组件（81 行，包 `ScDialog` 渲染一组 44px 选项按钮 + 选中项 `check`），
  仅 `ProfilesView.vue` 引用 3 次，用旧变量 `--border/--panel/--text/--accent-soft`、
  无 ARIA / 键盘、`options: {value,label}` 由页面用 `t()` 预算。讨论「是否有必要独立成标准组件」
  时确认体系里**确有空档**（`ScSegmented` 内联、`ScPopupMenu` 锚定动作菜单、`ScDialog` 纯壳，
  都不覆盖「模态 + 标题 + 显示当前值 + 点击即选」），且 `chooseTheme` / `choosePalette` 是异步
  写配置、失败回滚、成功才关窗，**选中即收起的 `ScPopupMenu` 不能复用**；反论点是
  「只被单一页面引用的页面专属子组件直接并入该页」的既有约定，但按「全量收敛到 Sc 体系」
  的方向与「用于选择项的交互」的通用定位，选**抽标准组件**。
  - 新增 `src/components/ScChoiceDialog.vue`（§3）：契约同构为
    `v-model:open` + `items: { key, labelKey | label, disabled? }` + `value` + `@select`，
    令牌化并补 `radiogroup/radio` ARIA、键盘导航、`[data-platform="mobile"]` 行高差异化；
    关闭语义交给内层 `ScDialog`。**不给 `v-model`、不改值、不自动关窗、不做相等守卫**，
    这是与 `ScSegmented`（`v-model` 已更新状态、`@change` 只放副作用）最关键的差异。
  - 迁移：`ProfilesView.vue` 的 `THEME_OPTIONS` → `THEME_ITEMS: {key,labelKey}`，
    `themeLabel` 同步改 `key/labelKey`；删掉 3 个预算 label 的 computed，改为静态
    `PALETTE_ITEMS` / `LANGUAGE_ITEMS`（`paletteOptions` / `localeOptions` 的
    `value` → `key`，`label` 直接文案保留，由组件内 `$t` 展开）；3 处调用改
    `<ScChoiceDialog v-model:open ... :items=... :value=... @select=...>`，
    页面原有 `saving` 守卫 / 失败回滚 / 成功关窗逻辑不动。旧 `ChoiceDialog.vue` 删除。
    配套 `ChoiceDialogExample.vue` + registry `choiceDialog` + ScDemo 小节。
  - 验证：`npm run build` 通过（2.10s）；产物 `ScChoiceDialog-CBFxo4Cs.js` 含
    `role:radiogroup` / `role:radio` / `aria-checked` / `$t(labelKey)` / `check` 图标，
    CSS 含全 sc 令牌与 `[data-platform=mobile] .sc-choice-dialog__item{height:44px}`；
    `ProfilesView` chunk 编译出 3 组 `open` + `onUpdate:open` + `title` + `items` + `value` + `onSelect`。
    `ssrLoadModule` + `compileTemplate` 编译 5 个 SFC 模板错误 0（`_ctx` 只剩 `$t`/`$slots`）；
    `renderToString` 验证 ARIA / 文案 / 选中态 / 取消按钮 / `open=false` 不渲染；
    客户端编译版 + `createRenderer` 假 DOM 验证「点击 emit select 但不改值不关窗 /
    点击当前项仍 emit / disabled 不 emit / 方向键跳过禁用并移动焦点 / End / 取消与
    内层 `@close` 转发 `update:open=false` + `close`」，全 PASS。
  - **约定**：需要「模态单选、显示当前值」的设置项一律 `ScChoiceDialog`；`items` 用 `labelKey`，
    值与关窗由页面掌控（异步成功后再关），组件不自动关窗、不加相等守卫；
    `ScSegmented` 管内联筛选、`ScPopupMenu` 管锚定动作菜单，三者不要混用。
- **`.mobile-page` 收敛到 `ScPage`**：`styles/mobile.css` 的全局 `.mobile-page` 只有
  `min-height:100%` 一条，被 5 个页面当根容器用：`mobile/home/HomeView`（`.home`）、
  `mobile/search/SearchView`（`.search-page`）、`mobile/profiles/ProfilesView`（`.mine`）、
  `mobile/app/AppListView`（`.app-list-page`）、`mobile/app/game2048/App2048View`（`.game-page`）。
  这些页面此前由 `MobileLayout` 渲染全局 appbar / 分段（`mobileNav.js` 注释明确写着
  「分区根页 home/remote/mine 与查看器等尚未迁移」）。
  - 迁移形态：`<div class="mobile-page xxx">` →
    `<ScPage :title="$t(...)" layout="flush"><div class="xxx">...</div></ScPage>`，
    **保留原内层 div 与其全部 scoped 样式**（padding / gap / max-width / margin 等），
    只把壳换成 `ScPage`；`layout="flush"` 令 `.sc-page__body` 无内边距，且 `.sc-page--flush`
    的 `height:100%` 承接原 `min-height:100%`。不把原 class 塞 `bodyClass` 再靠 `:deep()`
    覆盖——`ScPage` 的 body 自带 `gap:16px`、normal 布局还有 padding，特异性搏斗会引入视觉回归。
    内层 div 是 body 的唯一子元素，body 的 gap 不生效。
  - **后续演进（首页移除内层 div）**：`HomeView` 的 `.home` div 只作样式前缀、无自身布局
    样式（原 `padding:16px` 已由 normal 布局的 body padding 承接），已移除，改为
    `<ScPage class="home" :title="...">`，内容直接落默认槽。关键是 Vue 3 子组件根会继承
    父作用域 `scopeId`：`class="home"` 经 `$attrs` 落到
    `<section class="sc-page home" data-v-home data-v-scpage>` 后，原有 `.home .ticker-panel`
    等前缀选择器（编译为 `.home .xxx[data-v-home]`）继续命中，无需改写成 `:deep()`；
    反过来 `bodyClass` 不可行——`.sc-page__body` 不带父 `scopeId`。内容变成 body 的多个
    flex 子项后须补 `.home :deep(.sc-page__body){gap:0}` 抵消 body 自带 `gap:16px`
    （否则与各卡片 `margin-bottom:8px` 叠成 24px），间距仍由各元素 margin 单一来源控制。
    顺带修掉深色阴影规则的历史 bug：`:global(:root[data-theme="dark"] .home) .search-bar`
    在 scoped 编译下会**吞掉 `:global()` 之后的选择器**，变成给 `.home` 自身加阴影；
    改为普通 `:root[data-theme="dark"] .home .search-bar`（前缀保持全局、末段追加 scopeId）。
  - 配套：`mobileNav.js` 的 `MOBILE_PAGES` 给 `home` / `search` / `mine` / `appList` /
    `game2048` 标记 `ownAppbar: true`，`MobileLayout` 据此让出全局 appbar 与分段，
    改由 `ScPage` 自持（`.view.scpage` 也去 padding）；删除 `mobile.css` 的 `.mobile-page` 规则，
    `app.css` 顶部注释同步。至此仅 `remote` 分区根页、`about`、四类查看器仍用布局全局 appbar。
  - **标题**：按方案 A 每页显式传 `title`。`home` 用 `menu.nav.home`、`search` 用 `common.action.search`、
    `appList` 用 `menu.app.list`、`game2048` 用 `menu.app.game2048`；**`mine` 必须用
    `menu.nav.mine`（「我的」）而非 `mine.base.title`（「账户」）** —— 布局根页标题取
    `currentSection.titleKey`，而 `ScPage` 不传 title 时回退的是 `currentPage.titleKey`，
    两者在「我的」分区并不相同。
  - **已知差异**：`ScPage` 的 appbar 是 `.view` 内 `position:sticky`，布局的
    `.offline-banner` 仍在 `.view` 外，因此这几个页面离线横幅会出现在 appbar 之上
    （原来在 appbar 之下）；底部 tabbar、返回按钮（`showBack` 同取 `history.length>0`）、
    分段栏（`currentSection.items` 均只有 1 项，两端都不渲染）不受影响。
  - 验证：`npm run build` 通过（1.93s）；5 个页面产物均含各自 title（首页用 normal 布局、
    其余 4 页含 `layout:"flush"`），
    产物 CSS 无 `.mobile-page`；`ssrLoadModule` + `compileTemplate` 编译 7 个 SFC 模板错误 0，
    `renderToString` 验证 `ScPage` 移动 appbar / 标题 / flush body，以及 `AppListView`
    仍渲染 `sc-list--cards` 与内层 `.app-list-page`；逐页断言 import / 根壳 / 内层容器 /
    无 `mobile-page` / 标签闭合，加 `mobileNav` 5 个 `ownAppbar` 与 `mobile.css` 清理，全 PASS。
  - **约定**：新页面一律 `ScPage`，不再用 `.mobile-page` / 布局全局 appbar；
    迁移既有页面时原内容容器原则上保留为 `ScPage` 的唯一子 div，别把根样式挪到 `bodyClass`。
    若内层 div 只作样式前缀、无自身布局样式，可进一步移除并把 class 挂到 `ScPage` 根
    （首页即此例外），同时用 `:deep()` 清零 body 的 gap；不要在 scoped CSS 里用
    `:global(A) B` 形式。

## 5. 预览与验证

开发期启动 `npm run dev`，访问 `http://127.0.0.1:1420/sc-demo.html`：

- 顶部控制条切换 **5 色板 × 明暗 2 主题 × 桌面/移动 2 平台**。
- 集中展示 ScPage 两端形态、全部基础控件、ScTable、ScDialog、ScChoiceDialog、ScToast、ScIcon、ScLoadMore、ScBreadcrumb、ScFullscreenDialog、ScSegmented、ScPopupMenu。
- 验证任意色板/主题组合下 `sc-*` 令牌的一致性。

`sc-demo.html` 与 `src/sc-demo-main.js` 不进入生产包（build 只打 `index.html`）。

### 应用内组件示例页（`menu.system.scGallery`，pageKey `scGallery`）

与开发期预览台不同，**应用内**有一个正式可达的组件示例页，随生产包发布：

- 入口：桌面「系统」菜单 →「组件示例」；移动端「我的」→「组件示例」。
- 页面：`src/views/common/scExamples/ScGalleryView.vue`（两端共用 `ScPage`），
  左侧（桌面）/ 顶部（移动）组件列表，选中即渲染对应示例。
- 每个组件一个**独立示例 SFC**：`scExamples/{Page,Panel,Button,Input,InputGroup,Dialog,ChoiceDialog,Card,List,Switch,Tabs,Segmented,PopupMenu,Tag,Icon,Toast,Table,SwipeRow,LoadMore,FullscreenDialog}Example.vue`，
  统一用 `ScExampleBlock` 承载「说明 + 实时演示 + 可复制使用代码 + Props 表」。
- 清单元数据集中在 `scExamples/registry.js`：新增组件示例时在此登记，并补 `menu.system.scGallery` 所在
  三语文案命名空间（`scdemo.*`）。文案 key 定义于 `i18n/messages/common/`。

## 6. 新增页面约定

1. 页面根用 `ScPage`，标题通过 `title` 传入，移动端二级页显式传 `:back="true"`；列表页
   `layout="fill"` 或 `flush`，查看器用 `immersive`。
2. 桌面列表页骨架：`ScPage fill` → 工具条 → `ScTable` → 底栏（`main.css` 的列表页骨架类仍可用）。
3. 移动列表页：贴边全宽列表用 `ScPage layout="flush" fill` → `ScPanel surface`（`#header`
   面包屑/工具、默认槽放 `ScList`（`variant="rows"` + `ScListItem`）、`#footer` 固定底栏）；
   卡片型列表（便签、令牌）用 `ScPage layout="fill"`（**不带 `flush`**）→ `ScPanel surface`
   → `ScList variant="cards"` + 行 `ScCard flush`，在 `:deep(.sc-panel__body)` 上给单一滚动层
   加内边距并作为绝对定位空态的容器，FAB 等 fixed 元素留在 `ScPanel` 外。
   两者都靠 `fill` 让 body 有确定高度，ScPanel 才能建立滚动链路。操作按钮放 `#actions`，
   左滑用 `ScSwipeRow`，上滑分页在列表尾部放 `ScLoadMore`（与 `ScList` 并列置于 `ScPanel`
   默认槽，`@load` 里发请求，不要再自己调 `useLoadMore`）；便签的本地切片分页也用标准
   `ScLoadMore`（无异步请求，省略 `loading`）。新页面一律用 `ScPage`（自动 `usePageMeta` 注册），
   `mobileNav.js` 的 `meta` 只在 `chrome: "none"`（沉浸式）或 `padding: true`（未用 ScPage 的遗留页）时显式写。
   只被单一页面引用的页面专属列表 / 面板子组件直接并入该页面（如 `mobile/local/FoldersList.vue`
   已整合进 `FoldersView.vue`），不要额外建一层 props / emit 转接。
4. 内容较多、需要完整窗口与返回按钮的移动端交互用 `ScFullscreenDialog`（`v-model:open`，或页面
   `v-if` 分支 + `:open="true"`），配 `title` / `#actions` / `#footer` / `bodyClass`；返回拦截用函数型
   `back`，系统返回键由组件内 `useBackHandler` 自动接管。简短确认仍用 `ScDialog`（遮罩 100，
   高于 `ScFullscreenDialog` 的 50，可叠在其上；页面不要再为同一弹层重复注册 `useBackHandler`），
   不要再手写 `.ap-subview` / `.ap-subbar` / `.ap-dialog-mask` / `.dialog-mask`；
   移动端与桌面 / common 手写弹层均已全量收敛。
   跨端共用的编辑内容组件（如 `SyncFolderEditor`）**不自带窗口骨架、不做 `isMobile()` 判断**，
   由桌面 `ScDialog` / 移动端 `ScFullscreenDialog` 各自包装；内容组件用 `defineExpose` 暴露
   `requestClose` / `askDelete` 给包装方，返回拦截交给函数型 `back` 或 `@close` 转发。
5. 筛选 / 枚举值切换用 `ScSegmented`（`v-model` + `items: { key, labelKey, disabled? }`），
   页内选项卡用 `ScTabs`（`v-model` + 同构 `items`），二者不要混用、不要手写 `.seg` / `.tabs`；
   `change` 里只放业务副作用，`v-model` 已负责状态更新；`key` 为 `null` 表示「全部」等空值项。
6. 颜色只用 `sc-*` 令牌；新增文案补三语 i18n。
7. 轻提示调 `showToast` / `toastSuccess` / `toastError`（或 `usePageToast` 接入页面 error/notice），
   宿主 `ScToast` 由 `App.vue` 与两端布局统一挂载，页面不要重复挂载或手写 `.toast*` 结构。
8. 锚定弹出菜单一律 `ScPopupMenu`：触发形态由页面指定（不传 `#trigger` 用内置 `more` 图标；
   自定义触发必须用 `v-bind="bind"` 补齐 ARIA 与开关），`items` 用 `labelKey`、动作走 `@select`，
   `align` 管左右贴边；顶栏图标按钮统一 `ScButton variant="on-primary" icon`、行内链接用 `ScButton variant="link"`，不再手写 `.ap-menu` / `.appbar-btn` / `.link-btn` / `.action-menu` 组合。
   返回键、外部点击、Escape 的收起语义由组件内聚，页面不要为同一菜单重复注册
   `useBackHandler`。
9. 模态单选（显示当前值）用 `ScChoiceDialog`（`v-model:open` + `items: { key, labelKey | label,
   disabled? }` + `value` + `@select`）：组件只发 `select`、不改值、不自动关窗、不做相等守卫，
   异步写配置成功后再由页面更新值与关窗（失败回滚 + 报错），与 `ScSegmented`（内联筛选
   `v-model`）/`ScPopupMenu`（锚定动作菜单、选中即收起）分工，不要混用。
   关闭语义交给内层 `ScDialog`，页面不要重复注册 `useBackHandler`；也不再写页面专属的
   `ChoiceDialog` 子组件。
