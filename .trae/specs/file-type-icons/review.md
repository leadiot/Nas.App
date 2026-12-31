# 文件类型图标统一 - Independent Review

- [x] CP-R1: 同步日志（移动 + 桌面）按文件类型显示对应图标
  - **Type**: `rule`
  - **Covers**: AC-1, FR-2, FR-4
  - **Result**: `pass`
  - **Evidence**: 移动 [LogsView L215-217](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/LogsView.vue#L215-L217) `rowIconName→fileIconName`、模板 L530 未变；桌面 [LogsView L531](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue#L531) `#cell-type` 改 AppIcon 且移除 `typeText`；映射见 [fileIcon.js L12-21](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js#L12-L21)，与 AC-1 完全一致；grep 确认两文件无 `'folder' : 'file'` / `D/F` 残留。

- [x] CP-R2: 远端空间（移动 RemoteSpace/Trash + 桌面 Public/Device/Secret/Trash）按文件类型显示对应图标
  - **Type**: `rule`
  - **Covers**: AC-2, FR-3, FR-5
  - **Result**: `pass`
  - **Evidence**: 6 视图均用 `fileIconName(row)`：[RemoteSpaceView L447](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/RemoteSpaceView.vue#L447)、[TrashView L197](file:///d:/workspace/Git/Nas.App/src/views/mobile/remote/TrashView.vue#L197)、[PublicView L260](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/PublicView.vue#L260)、[DeviceView L115](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/DeviceView.vue#L115)、[SecretView L138](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/SecretView.vue#L138)、[TrashView L225](file:///d:/workspace/Git/Nas.App/src/views/desktop/remote/TrashView.vue#L225)；移动 Public/Device/Secret 委托 RemoteSpaceView 已覆盖；全仓仅余 [SyncView L379](file:///d:/workspace/Git/Nas.App/src/views/mobile/local/SyncView.vue#L379)（spec Non-Goals 排除）。

- [x] CP-R3: `KIND_ICON` 映射单一来源，文档库已收敛
  - **Type**: `rule`
  - **Covers**: AC-3, FR-6
  - **Result**: `pass`
  - **Evidence**: `KIND_ICON` 仅 [fileIcon.js L12](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js#L12) 定义一次；[DocLibraryView L12/L40-42](file:///d:/workspace/Git/Nas.App/src/views/mobile/doc/DocLibraryView.vue#L40-L42) 导入复用，本地字面量已移除，`rowIcon` 逻辑不变；键值与原映射 `{30/31/32→doc-text, 41→doc-image, 42→doc-audio, 43→doc-video, 50→doc-office, 60→doc-archive}` 逐字一致。

- [x] CP-R4: 前端 `npm run build` 通过，无编译错误
  - **Type**: `rule`
  - **Covers**: AC-4, NFR-1
  - **Result**: `pass`
  - **Evidence**: 审查者独立执行 `npm.cmd run build`（仓库根）→ 退出码 0，205 modules transformed，`dist/` 产物生成成功，仅 chunk>500kB 常规警告（非错误）。

- [x] CP-U1: 图标视觉一致性（族、尺寸、对齐、配色不退化）
  - **Type**: `rubric`
  - **Covers**: AC-5, NFR-2
  - **Scale**: 1-5
  - **Anchors**: 1 = 图标缺失/变形/溢出或与文档库族不一致；3 = 显示正确但某端尺寸/对齐明显失调；5 = 与文档库 `doc-*` 完全一致，两端自然
  - **Pass Threshold**: >= 4
  - **Result**: `pass`; Score **5/5**
  - **Evidence**: 所有 `doc-*` 图标名在 [AppIcon.vue L62-86](file:///d:/workspace/Git/Nas.App/src/components/AppIcon.vue#L62-L86) 存在；移动端 `.ml-icon/.mr-icon/.mt-icon svg` 22px 尺寸与 dir/doc 配色类保留；桌面 `.type-icon svg` 18px（[LogsView L827-831](file:///d:/workspace/Git/Nas.App/src/views/desktop/local/LogsView.vue#L827-L831)）居中跟随 typeColor；远端 `.file-mark` 20×20 徽标 inline-flex 居中 + 新增 `.file-mark svg` 14px（[main.css L701-705](file:///d:/workspace/Git/Nas.App/src/styles/main.css#L701-L705)），4 视图共享一致，无溢出退化。

## Review History

### Review R1
- **Result**: `pass`
- **Evidence**: 由独立只读审查员（全新上下文）亲自读源码核对全部 5 个检查点 + 独立复跑 `npm run build`；所有 CP 通过，CP-U1 5/5。无 actionable 发现。
- **Advisory 发现（不阻塞）**: [fileIcon.js](file:///d:/workspace/Git/Nas.App/src/utils/fileIcon.js) 扩展名兜底（仅 `kind` 缺失/为 0 时走）与后端 `filter.rs::kind_of` 非 100% 对齐——`media.js` 缺少数图片/音频/视频扩展名，`kind=0` 的历史行会回退通用 `file`；而 `.js/.py` 等前端经 `mediaKind` 增强为 doc-text。主路径（服务端带 `kind`）完全正确，不影响任一 AC；注释「与 filter.rs 保持一致」略有夸大，可后续按需对齐或修正注释。
