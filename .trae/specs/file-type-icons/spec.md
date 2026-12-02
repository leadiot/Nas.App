# 文件类型图标统一 - Product Requirements Document

## Overview
- **Summary**: 为「同步日志」与「远端空间」列表中的文件/目录，按类型显示对应的 AppIcon 图标，替换当前通用的 `folder`/`file`（移动端）与字母/文本标记（桌面端）。
- **Purpose**: 让用户在列表中一眼区分图片、音频、视频、文档、压缩包等类型，与已有的文档库图标体系保持一致。
- **Target Users**: Nas.App 桌面端与移动端（Android）用户。

## Goals
- 同步日志列表与远端空间列表的文件行，按文件类型展示细分图标。
- 目录继续展示 `folder` 图标；未知/未分类文件回退为通用 `file` 图标。
- 全项目使用单一共享映射，避免重复的 kind→图标 字面量。

## Non-Goals
- 不改动「同步目录文件浏览」（`views/mobile/local/SyncView.vue`、`views/desktop/local/SyncView.vue`）——不属于本次请求的「同步日志 / 远端空间」。
- 不改动首页 ticker 图标、查看器、文档库的业务逻辑。
- 不新增 SVG 图标资源，不改 Rust 后端，不改 i18n。
- 不改变行的点击、选择、查看器等交互行为。

## Background & Context
- 图标统一在 [AppIcon.vue](file:///d:/workspace/Git/Nas.App/src/components/AppIcon.vue)，已包含文件类型图标：`folder`、`file`、`doc-text`、`doc-image`、`doc-audio`、`doc-video`、`doc-code`、`doc-office`、`doc-archive`。SVG 无 width/height 属性，显示尺寸由父级 CSS 控制，颜色继承 `currentColor`。
- 服务端在「同步日志行」与「远端条目」上均返回 `kind` 字段（数值与 [enums.js](file:///d:/workspace/Git/Nas.App/src/enums.js) 的 `FILE_KIND` 一致：TEXT=30/LOGS=31/CODE=32、IMAGE=41、AUDIO=42、VIDEO=43、OFFICE=50、ARCHIVE=60；NONE=0）。Rust 侧 `sync_log.rs`、`remote.rs` 已确认携带 `kind`。
- `FILE_TYPE = { DIR: 10, DOC: 20 }`，与 `FILE_KIND.DIR` 同为 10。
- 文档库 [DocLibraryView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue#L39-L51) 已有一份本地 `KIND_ICON` 映射并按 `row.kind` 取图标——这是全项目既定的图标细分约定，本次应复用/收敛为单一来源。
- [utils/media.js](file:///d:/workspace/Git/Nas.App/src/utils/media.js) 的 `mediaKind(name)` 可把文件名归类为 image/audio/video/text，可作为 `kind` 缺失时的扩展名兜底。
- 当前通用图标的渲染点：
  - 移动端：[LogsView.vue L214-216](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/LogsView.vue#L214-L216)（`rowIconName` 返回 folder/file）、[RemoteSpaceView.vue L446](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/RemoteSpaceView.vue#L446)、[TrashView.vue L196](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/TrashView.vue#L196)。
  - 桌面端：[LogsView.vue #cell-type](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue#L533-L537) 渲染字母 `D/F`；远端 4 个视图（Public/Device/Secret/Trash）的 `.file-mark` 渲染字母 `D/F`。
- [DataTable.vue](file:///d:/workspace/Git/Nas.App/src/components/DataTable.vue#L168-L170) 支持 `#cell-{key}` 具名插槽，可直接放入 `<AppIcon>`。

## Functional Requirements
- **FR-1**: 新增共享工具 `src/utils/fileIcon.js`，导出：
  - `KIND_ICON`：`FILE_KIND` 数值 → AppIcon 名称的映射（与文档库现有约定一致）。
  - `fileIconName(row)`：目录（`row.type === FILE_TYPE.DIR`）返回 `folder`；否则优先按 `row.kind` 取 `KIND_ICON`，`kind` 缺失/为 0 时按 `row.name` 扩展名推断（复用 `mediaKind` + 办公/压缩扩展名表），最终回退 `file`。
- **FR-2**: 移动端同步日志 [LogsView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/LogsView.vue) 的 `rowIconName(row)` 改为调用 `fileIconName(row)`。
- **FR-3**: 移动端远端空间 [RemoteSpaceView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/RemoteSpaceView.vue) 与 [TrashView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/TrashView.vue) 行图标改为 `fileIconName(row)`。
- **FR-4**: 桌面端同步日志 [LogsView.vue](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue) 的 `#cell-type` 由字母 `D/F` 改为 `<AppIcon :name="fileIconName(row)" />`。
- **FR-5**: 桌面端远端 4 个视图（Public/Device/Secret/Trash）的 `.file-mark` 由字母 `D/F` 改为 `<AppIcon :name="fileIconName(row)" />`。
- **FR-6**: 文档库 [DocLibraryView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue) 收敛为复用共享 `KIND_ICON`，移除本地重复字面量（行为不变）。

## Non-Functional Requirements
- **NFR-1**: 不破坏现有构建：`npm run build` 通过。
- **NFR-2**: 图标尺寸与对齐不退化——移动端沿用现有 `.ml-icon`/`.mr-icon`/`.mt-icon` 的 svg 尺寸 CSS；桌面端为新图标补充最小尺寸约束，保证在表格单元格内可见且不溢出。
- **NFR-3**: 零运行时依赖新增，纯前端改动，不涉及 Rust。

## Constraints
- **Technical**: AppIcon 的 svg 无默认宽高，必须靠 CSS 给定尺寸；颜色走 `currentColor`，各列表原有的 dir/doc 配色类应保留。
- **Business**: 图标映射必须与服务端 `FILE_KIND` 数值及文档库现有视觉一致，不得自创分类。
- **Dependencies**: 依赖 `src/enums.js`（`FILE_KIND`/`FILE_TYPE`）与 `src/utils/media.js`（`mediaKind`）。

## Assumptions
- 同步日志行与远端条目（含回收站）均携带 `kind`；个别历史行 `kind` 可能为 0/NONE，此时扩展名兜底保证仍显示细分图标。
- 桌面端 `.file-mark` 替换为图标后，原 dir/doc 配色类（若存在）仍能让图标着色；若该元素无显式颜色，则使用默认文本色，保证可见。

## Acceptance Criteria

### AC-1: 同步日志按类型显示图标
- **Type**: `rule`
- **Given**: 同步日志列表存在目录、图片、音频、视频、文档、压缩包等行（`row.kind` 分别为 10/41/42/43/30·31·32·50/60 或对应扩展名）
- **When**: 渲染移动端与桌面端同步日志列表
- **Then**: 目录行显示 `folder`；图片→`doc-image`、音频→`doc-audio`、视频→`doc-video`、文本文档/代码→`doc-text`、办公→`doc-office`、压缩包→`doc-archive`；未匹配到的文件显示 `file`
- **Pass Condition**: 在两端代码中，行图标均通过 `fileIconName(row)` 解析，且不再硬编码 `'folder' : 'file'` 或字母 `D/F`
- **Evidence**: 源码检查（mobile + desktop LogsView）

### AC-2: 远端空间按类型显示图标
- **Type**: `rule`
- **Given**: 远端空间（设备/公共/私密/回收站）列表存在目录与各类型文件
- **When**: 渲染移动端与桌面端远端空间列表
- **Then**: 行图标按 `fileIconName(row)` 显示细分图标，目录为 `folder`
- **Pass Condition**: 5 个远端视图（mobile RemoteSpaceView、mobile TrashView、desktop Public/Device/Secret/Trash）的文件标记均使用 `fileIconName(row)`，无 `'folder' : 'file'` 或 `D/F` 残留
- **Evidence**: 源码检查

### AC-3: 单一共享映射，无重复字面量
- **Type**: `rule`
- **Given**: 本次改动涉及的所有视图
- **When**: 检查 kind→图标 映射来源
- **Then**: 所有映射均来自 `src/utils/fileIcon.js` 的 `KIND_ICON`，文档库不再保留本地重复定义
- **Pass Condition**: `KIND_ICON` 仅在 `fileIcon.js` 中定义一次；`DocLibraryView` 导入并复用
- **Evidence**: `grep` 验证 `KIND_ICON` 定义点唯一

### AC-4: 前端构建通过
- **Type**: `rule`
- **Given**: 改动完成
- **When**: 在仓库根执行 `npm run build`
- **Then**: 构建成功无报错
- **Pass Condition**: 退出码 0，无编译错误输出
- **Evidence**: `npm run build` 命令输出

### AC-5: 视觉一致性
- **Type**: `rubric`
- **Dimension**: 文件类型图标在同步日志与远端空间的视觉一致性（图标族、尺寸、对齐、配色不退化）
- **Scale**: 1-5
- **Anchors**: 1 = 图标缺失/变形/对齐错乱或尺寸溢出；3 = 图标显示正确但与文档库族不一致或某端尺寸明显失调；5 = 与文档库 `doc-*` 图标族完全一致，两端尺寸/对齐/配色自然
- **Pass Threshold**: >= 4
- **Evidence**: 源码检查 + 必要时构建产物核对

## Open Questions
- [ ] 桌面端 `.file-mark` 当前是否带有 dir/doc 配色？若不带，图标是否需要保留与移动端一致的黄色（目录）/绿色（文件）区分？——实现阶段核对 CSS 后决定，不影响映射逻辑。
