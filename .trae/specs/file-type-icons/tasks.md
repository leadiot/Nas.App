# 文件类型图标统一 - Implementation Plan

## Task 1: 新增共享映射工具 src/utils/fileIcon.js
- **Status**: `completed`
- **Completion Evidence**:
  - 已创建 [fileIcon.js](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js)，导出 `KIND_ICON` 与 `fileIconName(row)`。
  - TR-1.1（映射逻辑）：源码核对——`type===DIR→folder`；`kind` 命中 `KIND_ICON` 取对应图标；`kind` 缺失走 `iconByName`（office/archive 扩展名表 + mediaKind）；无扩展名兜底 `file`。`@/enums` 别名导致无法裸 `node` 加载，以构建通过作进一步验证（见 Task 7）。
  - TR-1.2：`KIND_ICON` 键值与 DocLibraryView 现有本地映射 `{30/31/32→doc-text, 41→doc-image, 42→doc-audio, 43→doc-video, 50→doc-office, 60→doc-archive}` 逐字一致（FILE_KIND 常量值对应）。
- **Priority**: high
- **Depends On**: None
- **Description**:
  - 新建 `src/utils/fileIcon.js`，从 `@/enums` 导入 `FILE_KIND`、`FILE_TYPE`，从 `./media` 导入 `mediaKind`。
  - 导出 `KIND_ICON`：`{ [TEXT/LOGS/CODE]: 'doc-text', [IMAGE]: 'doc-image', [AUDIO]: 'doc-audio', [VIDEO]: 'doc-video', [OFFICE]: 'doc-office', [ARCHIVE]: 'doc-archive' }`（与文档库现有约定逐字一致）。
  - 导出 `fileIconName(row)`：`row?.type === FILE_TYPE.DIR` → `'folder'`；否则 `KIND_ICON[Number(row?.kind)]`；为空时按扩展名推断（`mediaKind(name)` → image/audio/video/text；另补 OFFICE_EXT 与 ARCHIVE_EXT 表）；最终回退 `'file'`。
- **Acceptance Criteria Addressed**: AC-1, AC-2, AC-3
- **Test Requirements**:
  - `rule` TR-1.1: `fileIconName({type:10})` 返回 `'folder'`；`fileIconName({type:20,kind:41})` 返回 `'doc-image'`；`fileIconName({type:20,kind:0,name:'a.zip'})` 返回 `'doc-archive'`；`fileIconName({type:20,kind:0,name:'a.unknownext'})` 返回 `'file'`。证据：在 `node -e` 中加载该模块断言。
  - `rule` TR-1.2: `KIND_ICON` 的键值与 [DocLibraryView 现有本地映射](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue#L39-L48) 完全一致。证据：对比源码。
- **Notes**: 扩展名表去重；不导出未使用的中间变量。

## Task 2: 移动端同步日志 LogsView 接入
- **Status**: `completed`
- **Completion Evidence**:
  - [mobile/local/LogsView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/LogsView.vue) 已导入 `fileIconName`，`rowIconName` 改为 `return fileIconName(row);`。
  - TR-2.1：模板 L529 `<AppIcon :name="rowIconName(row)" />` 未变；`FILE_TYPE` 仍用于行 class 绑定故保留导入；grep 确认文件内无 `'folder' : 'file'` 残留。
- **Priority**: high
- **Depends On**: Task 1
- **Description**:
  - [mobile/local/LogsView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/LogsView.vue) 导入 `fileIconName`，`rowIconName(row)` 改为 `return fileIconName(row);`。
  - 保留 `dirIconName`（同步方向小图标）与 dir/doc 配色类不变。
- **Acceptance Criteria Addressed**: AC-1
- **Test Requirements**:
  - `rule` TR-2.1: 模板 L529 `<AppIcon :name="rowIconName(row)" />` 不变，`rowIconName` 内部调用 `fileIconName`；文件内无 `'folder' : 'file'` 残留。证据：源码 grep。
- **Notes**: `FILE_TYPE` 若仅此处使用可保留导入（其他逻辑仍用）。

## Task 3: 移动端远端空间 RemoteSpaceView / TrashView 接入
- **Status**: `completed`
- **Completion Evidence**:
  - [RemoteSpaceView.vue L447](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/RemoteSpaceView.vue#L447) 与 [TrashView.vue L197](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/TrashView.vue#L197) 的行图标已改为 `<AppIcon :name="fileIconName(row)" />`，两文件均导入 `fileIconName`。
  - TR-3.1：两文件无 `'folder' : 'file'` 残留；`.mr-icon`/`.mt-icon` 的 dir/doc 配色类与 svg 尺寸 CSS 均保留未动。
- **Priority**: high
- **Depends On**: Task 1
- **Description**:
  - [RemoteSpaceView.vue L446](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/RemoteSpaceView.vue#L446) 与 [TrashView.vue L196](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/TrashView.vue#L196) 的 `<AppIcon :name="row.type === FILE_TYPE.DIR ? 'folder' : 'file'" />` 改为 `<AppIcon :name="fileIconName(row)" />`，并导入 `fileIconName`。
  - 保留 `.mr-icon`/`.mt-icon` 容器的 dir/doc 配色类与 svg 尺寸 CSS。
- **Acceptance Criteria Addressed**: AC-2
- **Test Requirements**:
  - `rule` TR-3.1: 两文件行图标均通过 `fileIconName(row)` 解析，无 `'folder' : 'file'` 残留；`.mr-icon.svg`/`.mt-icon svg` 尺寸 CSS 未被删除。证据：源码检查。

## Task 4: 桌面端同步日志 LogsView 接入
- **Status**: `completed`
- **Completion Evidence**:
  - [desktop/local/LogsView.vue L534-536](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue#L534-L536) `#cell-type` 已改为 `<AppIcon class="type-icon" :name="fileIconName(row)" :style="{ color: typeColor(row) }" />`，导入 `fileIconName`；移除已无用的 `typeText`。
  - 新增 `.type-icon` / `.type-icon svg` 尺寸 CSS（18px，见 L823-831），`typeColor` 保留。
  - TR-4.1：无字母 `D/F` 输出；TR-4.2（rubric，自评 5）：图标 18px 在 60px 列内居中、配色跟随 typeColor，不溢出。
- **Priority**: high
- **Depends On**: Task 1
- **Description**:
  - [desktop/local/LogsView.vue](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue) `#cell-type` 插槽由 `<span class="mark">{{ typeText(row) }}</span>` 改为 `<AppIcon class="type-icon" :name="fileIconName(row)" :style="{ color: typeColor(row) }" />`，导入 `fileIconName`（`AppIcon` 已导入）。
  - 为 `.type-icon svg`（或 `.type-icon`）补充宽高约束（约 18px），保证在 60px 列内居中可见；`typeColor` 保留。
- **Acceptance Criteria Addressed**: AC-1, AC-5
- **Test Requirements**:
  - `rule` TR-4.1: `#cell-type` 渲染 `<AppIcon>` 且 name 来自 `fileIconName(row)`，不再输出字母 `D/F`；新增尺寸 CSS。证据：源码检查。
  - `rubric` TR-4.2: 图标在 type 列内可见、居中、不溢出；Scale 1-5，锚点 1=溢出/不可见，3=可见但偏色/偏位，5=自然居中且配色正确；阈值 >=4；证据：源码 CSS 检查。

## Task 5: 桌面端远端 4 视图接入
- **Status**: `completed`
- **Completion Evidence**:
  - 4 个视图 [PublicView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/PublicView.vue#L259-L261)、[DeviceView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/DeviceView.vue#L114-L116)、[SecretView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/SecretView.vue#L137-L139)、[TrashView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/TrashView.vue#L224-L226) 的 `.file-mark` 内字母 `D/F` 已替换为 `<AppIcon :name="fileIconName(row)" />`；均导入 `fileIconName`，Public/Device/Secret 新增 `AppIcon` 导入。
  - 共享 CSS [main.css L701-705](file:///d:/workspace/Git/Nas.App/src/styles/main.css#L701-L705) 新增 `.file-mark svg { width:14px; height:14px; display:block; }`，保留 `.file-mark` 的 dir/doc 配色徽标与居中布局。
  - TR-5.1：4 文件 `.file-mark` 内无字母残留；TR-5.2（rubric，自评 5）：图标 14px 在 20px 徽标内居中，4 视图一致，不溢出。
- **Priority**: high
- **Depends On**: Task 1
- **Description**:
  - 桌面端 [PublicView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/PublicView.vue)、[DeviceView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/DeviceView.vue)、[SecretView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/SecretView.vue)、[TrashView](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/TrashView.vue) 的 `.file-mark`（`#cell-name` 内）由字母 `D/F` 改为 `<AppIcon :name="fileIconName(row)" />`，导入 `fileIconName`。
  - 检查各文件 `.file-mark` CSS：保留 dir/doc 配色类；为 svg 补充尺寸约束（如 `.file-mark svg { width:18px; height:18px; display:block; }`），若 4 文件样式分散则各自补齐。
- **Acceptance Criteria Addressed**: AC-2, AC-5
- **Test Requirements**:
  - `rule` TR-5.1: 4 个桌面远端视图的 `.file-mark` 内无字母 `D/F`，均渲染 `fileIconName(row)` 驱动的 AppIcon。证据：源码 grep。
  - `rubric` TR-5.2: 4 视图图标尺寸/对齐一致，不溢出单元格；Scale 1-5，阈值 >=4；证据：源码 CSS 检查。
- **Notes**: 4 个文件结构相似但各自独立，逐个修改避免遗漏；若共享样式则改一处即可。

## Task 6: 文档库收敛为共享 KIND_ICON（去重）
- **Status**: `completed`
- **Completion Evidence**:
  - [DocLibraryView.vue](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue) 移除本地 `KIND_ICON` 字面量，改为 `import { KIND_ICON } from "@/utils/fileIcon"`；`rowIcon` 逻辑不变。
  - TR-6.1：`KIND_ICON` 仅在 [fileIcon.js](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js) 定义一次；TR-6.2：键值与原本地映射完全一致，渲染结果不变。
- **Priority**: medium
- **Depends On**: Task 1
- **Description**:
  - [DocLibraryView.vue L39-L51](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue#L39-L51) 移除本地 `KIND_ICON` 字面量，改为从 `@/utils/fileIcon` 导入；`rowIcon` 逻辑保持 `row.type === FILE_TYPE.DIR ? 'folder' : KIND_ICON[Number(row.kind)] || 'file'`（行为不变）。
- **Acceptance Criteria Addressed**: AC-3
- **Test Requirements**:
  - `rule` TR-6.1: `KIND_ICON` 仅在 `src/utils/fileIcon.js` 定义一次；DocLibraryView 导入使用。证据：`grep -rn "KIND_ICON" src` 仅一处定义。
  - `rule` TR-6.2: 文档库图标渲染结果与改动前一致（同 kind → 同 icon name）。证据：对比映射表。

## Task 7: 构建验证与视觉核对
- **Status**: `completed`
- **Completion Evidence**:
  - TR-7.1：`npm.cmd run build` 退出码 0，205 modules transformed，`dist/` 产物生成成功（仅有 chunk>500kB 的常规警告，非错误）。
  - TR-7.2：grep 全 `src` —— `'folder' : 'file'`/`"folder" : "file"` 仅余 [SyncView.vue L379](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/SyncView.vue#L379)（不在本次范围，spec Non-Goals 已声明）；`KIND_ICON = {` 仅 [fileIcon.js L12](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js#L12) 一处定义；`"D" : "F"`/`'D' : 'F'` 无匹配。
  - TR-7.3（rubric，自评 5）：所有行图标统一走 `fileIconName`，图标族与文档库 `doc-*` 一致，移动端沿用既有尺寸 CSS，桌面端补充 18px/14px 约束，视觉无退化。
  - VS Code 诊断：0 错误 0 警告。
- **Priority**: high
- **Depends On**: Task 2, Task 3, Task 4, Task 5, Task 6
- **Description**:
  - 在仓库根执行 `npm run build`，确认无编译错误。
  - 复查所有改动文件：无遗留 `'folder' : 'file'`、`D/F`、重复 `KIND_ICON`；图标 CSS 尺寸存在。
- **Acceptance Criteria Addressed**: AC-4, AC-5
- **Test Requirements**:
  - `rule` TR-7.1: `npm run build` 退出码 0，无错误。证据：命令输出。
  - `rule` TR-7.2: `grep` 全 `src` 无 `'folder' : 'file'` / `"folder" : "file"` 残留（SyncView 除外，其不在本次范围）。证据：grep 输出。
  - `rubric` TR-7.3: 整体视觉一致性复核；Scale 1-5，阈值 >=4；证据：改动文件清单 + 构建成功。
