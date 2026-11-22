# P3 远端文件操作任务清单

> 对应规格：[spec.md](./spec.md)
> 状态：已实现，待真实服务端冒烟

## [x] T1 修正远端分页为 GET

- 文件：`Nas.Desktop/src-tauri/src/api.rs`
- 改动：
  - 新增 `get_query<T>` 辅助函数（GET + `.query(...)` + 鉴权头 + 信封校验）。
  - `list_files` 改为构造查询参数并调用 `get_query`；回收站不带 `opt/dir_id`，私密空间带 `secret`。
- 验收：`cargo check` 通过；真实服务端公共/私密/回收站分页均可加载。

## [x] T2 补充远端目录操作 API

- 文件：`Nas.Desktop/src-tauri/src/api.rs`
- 改动：
  - `Space::base_path()` 返回 `/NasResPublic`、`/NasResDevices`、`/NasResSecret`、`/NasResTrash`。
  - `create_folder`：`POST {base}/Add`，JSON `{ dir_id, name }`。
  - `rename_item`：`GET {base}/Edit/{id}` 取完整 DTO，替换 `name` 后 `PUT {base}/Update`。
  - `delete_items`：`DELETE {base}?ids=1,2`。
  - 新增 `get_json_value`、`put_json_ok`、`response_ok` 辅助函数。
- 验收：三个新函数可编译；服务端返回非 200 时错误信息可读。

## [x] T3 新增 Tauri 命令

- 文件：`Nas.Desktop/src-tauri/src/commands.rs`、`Nas.Desktop/src-tauri/src/lib.rs`
- 改动：
  - 命令 `remote_create_folder`、`remote_rename`、`remote_delete`，内部统一 `require_terminal` 并校验名称（非空、不含 `/\`）。
  - 命令 `remote_download`：选择 `Ds/Dl` 地址，流式写入 Downloads（重名追加序号），返回保存路径。
  - 在 `lib.rs` 的 `generate_handler!` 注册 4 个命令。
- 验收：`cargo check` 通过；命令名与前端调用一致。

## [x] T4 前端 API 封装

- 文件：`Nas.Desktop/src/api/index.js`
- 改动：导出 `remoteCreateFolder`、`remoteRename`、`remoteDelete`、`remoteDownload`。
- 验收：`npm run build` 通过。

## [x] T5 远端浏览页操作栏与弹窗

- 文件：`Nas.Desktop/src/components/RemoteBrowser.vue`
- 改动：
  - `selectedId` 改为 `selectedIds`，增加复选框列；单击切换选中，双击目录进入。
  - 工具栏新增：新建文件夹、重命名（单选）、删除（多选）、下载（单选文件）。
  - 内联输入弹窗与确认弹窗，替代 `window.prompt/confirm`。
  - 操作成功后刷新列表并清空选择；下载成功提示保存路径。
  - `space === "trash"` 隐藏操作按钮。
- 验收：`npm run build` 通过；手工冒烟四项操作可用。

## [x] T6 构建与冒烟验证

- 后端：`cd Nas.Desktop/src-tauri; cargo check`
- 前端：`cd Nas.Desktop; npm run build`
- 手工（真实服务端，需先退出正在运行的 `nas-desktop.exe`）：
  1. 公共空间分页、翻页、进入子目录。
  2. 新建文件夹 → 刷新可见；重名报错。
  3. 重命名 → 名称变化，类型/大小/时间不变。
  4. 多选删除 → 列表移除。
  5. 下载小文件、大文件各一次 → 文件在 Downloads 且可打开。
  6. 私密空间解锁后重复 1-3。
  7. 回收站恢复/清空、本地目录浏览回归正常。

> 已完成：`cargo check` 通过（仅剩既有的 `session.rs::is_expires` 未使用警告），`npm run build` 通过。
> 待人工执行：上述真实服务端冒烟。
