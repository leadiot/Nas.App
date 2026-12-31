# 移动端列表全量迁移到 ScList / ScListItem 实施计划

## 背景与目标

移动端 9 个列表页目前共用一套手写的 `.cell-*` 行体系（定义在 `src/styles/mobile.css`，`.cell-icon` / `.cell-body` / `.cell-title` / `.cell-sub` / `.cell-meta` / `.ap-arrow`），而标准化组件 `ScList` + `ScListItem`（`src/components/`）目前只在组件示例页出现，没有任何生产页面使用。

目标：把这 9 个页面的列表统一迁移到 `ScList` / `ScListItem`，确立其为移动端列表标准，同时尽量保留各页现有的目录金色图标、滑动删除、自定义空态等行为。

## 仓库调研结论

### 受影响页面（9 个，均使用 `.cell-icon`）

| 文件 | 当前容器 | 行结构要点 | 滑动删除 | 右箭头 | 空态 |
| --- | --- | --- | --- | --- | --- |
| `mobile/home/HomeView.vue` | `ScCard.recent-card > .recent-list` | 图标 + 标题 + 时间 | 否 | 有 | 空时整卡隐藏 |
| `mobile/search/SearchView.vue` | `ScCard.result-list > button.result-row` | 图标 + 标题 + 副标题 + meta | 否 | 有 | 自定义 |
| `mobile/local/LogsView.vue` | `ul.mobile-list > li.ml-row` | 图标 + 标题 + meta + 描述 `.ml-desc` | 否 | 有 | 自定义 |
| `mobile/local/SyncView.vue` | `ul.mobile-list > li.mobile-row` | 图标 + 标题 + 副标题 | 是（SwipeRow） | 有 | 自定义 |
| `mobile/remote/RemoteSpaceView.vue` | `ul.mobile-list > li.mobile-row` | 图标 + 标题 + 副标题 | 是（SwipeRow） | 有 | 自定义 |
| `mobile/doc/DocLibraryView.vue` | `ul.mobile-list > li.dl-row` | 图标 + 标题 + 副标题，底部 load-more 哨兵 | 否 | 有 | 自定义 |
| `mobile/app/contacts/AppContactsView.vue` | `.ap-list > .ap-row > .ap-row-btn` | 图标 + 标题 + meta | 否 | **无** | 自定义 `.ap-empty` |
| `mobile/app/sms/AppSmsView.vue` | `.ap-list > .ap-row > .ap-row-btn` | 图标 + 标题 + 副标题 + meta | 否 | **无** | 自定义 `.ap-empty` |
| `mobile/app/otp/AppTotpView.vue` | `.ap-card-list.totp-list > .mobile-card > button.ap-card-btn` | 图标（首字母 `.totp-initial`）+ 标题 + 副标题 | 否 | 有 | 自定义 |

> 移动端其他列表（如 GtdView、AppNotesView）**不**使用 `.cell-*`，本次不纳入范围。

### 组件 API 与能力差距

- **`ScList`**：props `loading` / `empty` / `divided`(默认 true) / `maxHeight` / `emptyIcon`；插槽 `#loading` / `#empty` / 默认。负责滚动、行间分隔线（`.sc-list--divided > * + *`）、内建加载/空态。
- **`ScListItem`**：props `title` / `subtitle` / `active` / `arrow`(默认 true)；插槽 `#icon` / `#trailing` / 默认。根节点是 `<button>`，图标区固定为 34px 圆角方形 + `--sc-primary-soft` 底 + `--sc-primary` 色（svg 20px）。
- **`ScSwipeRow`**：props `width` / `actions`；emit `action` / `click` / `open` / `close`；默认插槽是前景层 `.sc-swipe__front`（一个 `<div>`，自管 `@click` 并处理滑动后误触）。当前 `SwipeRow` 是它的兼容别名，已在 `SyncView` / `RemoteSpaceView` 使用。

**能力差距（需先补齐再迁移）：**

1. **目录金色图标**：现有 `.cell-icon.dir { color: #ffd700 }`（底不变，只改图标色）在文件列表中用于区分目录。`ScListItem` 图标区颜色写死为 `--sc-primary`，无法表达。→ 给 `ScListItem` 增加 `iconTone` prop（`default` | `folder`），`folder` 时图标色取新增令牌 `--sc-folder`（值 `#ffd700`，与现网一致），底仍为 `--sc-primary-soft`。`tokens.css` 目前无 folder/gold 令牌，需新增。
2. **滑动行组合**：`ScSwipeRow` 前景是 `<div>`，内部放 `ScListItem`（`<button>`）HTML 合法；行点击走 `ScSwipeRow` 的 `@click`（其内部已做滑动后 400ms 误触抑制），`ScListItem` 不再绑 `@click` 避免双发。经验证可行，无需改组件。
3. **多行文案 / 尾部徽标**：`title`/`subtitle` 只能两行；日志的 `.ml-desc`、短信的 `.cell-meta` 等需用默认插槽自定义，尾部内容走 `#trailing`。`ScListItem` 默认插槽已支持任意内容。
4. **无箭头行**：联系人、短信行无右箭头 → 传 `:arrow="false"`。
5. **空态文案**：各页空态文案/图标是页专属（i18n key 不同），不能用 `ScList` 默认的 `common.empty`。→ 各页把现有空态 markup 移入 `ScList` 的 `#empty` 插槽，文案不变，**无需新增 i18n key**。

## 设计决策（需确认）

1. **目录金色**：通过 `ScListItem` 新增 `iconTone="folder"` 保留。✅ 推荐（现网行为不变）。
2. **分隔线**：`ScList` 默认 `divided` 加行间分隔线。现网各页分隔线不统一（部分无）。→ **统一采用 `divided` 默认（有分隔线）**，作为标准化的一部分；首页 recent 也会从「无分隔」变为「有分隔」，与全端列表一致。
3. **图标外观**：迁移后图标统一为 34px 圆角方形 + accent 软底（现网是 40px 圆形 + brand 软底）。→ 接受此标准化差异（Sc 体系既定外观）。
4. **语义标签**：`ScList` 是 `<div>` 而非 `<ul>`，会把现网的 `ul.mobile-list > li` 改为 div。→ 接受（Sc 体系既定，a11y 由 ScListItem 的 button 提供）。

## 改动文件清单

**组件 / 令牌（先做，被所有页面依赖）：**
- `src/styles/tokens.css`：新增 `--sc-folder: #ffd700`。
- `src/components/ScListItem.vue`：新增 `iconTone` prop 与 `.sc-list-item__icon--folder` 颜色修饰。
- `src/views/common/scExamples/ListExample.vue`：在示例与 props 表中补充 `iconTone` 说明（保持示例与组件同步）。

**页面迁移（9 个）：** 见上表。每页：用 `<ScList>` 替换内层列表容器，`<ScListItem>` 替换行；保留外层 `ScCard`/section 结构；行点击、图标名、目录判定、尾部内容逻辑不变；把现有空态移入 `#empty` 插槽（或保留 `v-if` 隐藏行为，与现网一致）；删除该页已不再使用的 scoped 行样式。

**全局样式清理（迁移全部完成后，确认无引用再做）：**
- `src/styles/mobile.css`：删除迁移后确认无引用的 `.cell-icon` / `.cell-body` / `.cell-title` / `.cell-sub` / `.cell-meta` / `.ap-arrow` 规则。**保留**仍被其他地方使用的规则（如 `.cell-badge`、`.ml-*`、`.mobile-list` 相关等），删除前逐个 grep 验证。

## 实施步骤（依赖顺序）

1. **令牌 + 组件增强**：在 `tokens.css` 加 `--sc-folder`；`ScListItem` 加 `iconTone` prop 与对应 CSS；`ListExample` 同步文档。`npm run build` 确认组件无回归。
2. **迁移简单页（无滑动、有箭头、标题+副标题）**：`HomeView`、`SearchView`、`DocLibraryView`、`AppTotpView`。逐页替换 + 删 scoped 死样式。
3. **迁移无箭头页**：`AppContactsView`、`AppSmsView`（`:arrow="false"`，默认插槽表达 meta，空态移入 `#empty`）。
4. **迁移多行文案页**：`LogsView`（`.ml-desc` 用默认插槽）。
5. **迁移滑动页**：`SyncView`、`RemoteSpaceView`（`ScListItem` 放进现有 `ScSwipeRow`，点击走 swipe 的 `@click`，删除走 `@action`）。
6. **全局样式清理**：grep 确认 `.cell-*` / `.ap-arrow` 无残留引用后，从 `mobile.css` 删除对应规则。
7. **构建校验**：`npm run build` 通过。

## 验证

- `npm run build` 通过（前端无类型/打包错误）。
- 逐页在 `npm run tauri dev`（Android 或桌面移动端预览）目检：行布局、目录金图标、滑动删除、空态文案与现网一致；分隔线统一出现。
- grep 确认 `mobile.css` 中被删除的规则无任何 `.vue` 残留引用。

## 风险与处理

- **视觉不一致回退**：9 页一次性迁移，若某页观感偏差大，可单独回退该页（改动相互独立）。
- **误删全局样式**：`.cell-*` 可能被示例页或未迁移视图间接引用 → 删除前必须 grep 全仓验证，宁留勿误删。
- **滑动行点击双发 / 失效**：`ScSwipeRow` 前景已接管 click，`ScListItem` 不得再绑 `@click`；实现时核对，dev 中实测点击与左滑删除。
- **`npm run build` 不捕获未定义变量**：AGENTS.md 提示视图改动需在 `tauri dev` 实际验证，不能只靠 build。
