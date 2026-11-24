# P8 便签数据模型与同步验收清单

## 数据与迁移

- [x] `nas_app_notes` 字段与 Android `NasAppNotesDao` 一致。
- [x] `DB_VER` 升到 12，旧库 `nas_note` 数据完成映射迁移。
- [x] 新库启动直接创建 `nas_app_notes`，无遗留 `nas_note`。

## 本地操作

- [x] 新建便签写入 `client/types/folder/source/preview` 默认值，`sync_handle = 1`。
- [x] 编辑后 `date_modified/modify_time/update_time` 更新且重置为待同步。
- [x] 未上传便签删除为物理删除；已上传便签删除只置 `row_delete = 2`。
- [x] 列表默认过滤已删除与已归档记录，置顶优先、修改时间倒序。

## 同步

- [x] push 仅处理 `sync_handle = 1` 的记录，成功后回写 `nas_id/sync_time` 并置为已完成。
- [x] NotFound 标记失败并提示「服务端返回找不到数据！」。
- [x] Rejected 使用服务端数据覆盖本地并提示「已使用服务端数据！」。
- [x] pull 以 `time` 增量、`page=1&limit=50` 循环，直到不足 50 条。
- [x] 拉取后 `notes.remote_time` 更新为最大 `sync_time`。
- [x] 本地待同步记录不会被远端旧数据覆盖（`force` 除外）。

## 界面与文案

- [x] 列表显示预览、置顶、归档、未同步标记。
- [x] 编辑器可设置文件夹、优先级、置顶、归档。
- [x] 同步结果提示上传/下载/失败数量。
- [x] 中简、中繁、英文三套文案齐全，无未翻译 key。

## 构建

- [x] `cargo check` 通过且无新增告警。
- [x] `cargo test --lib` 通过。
- [x] `npm run build` 通过。
- [ ] `npm run tauri dev` 手工回归（需在桌面环境执行）。
