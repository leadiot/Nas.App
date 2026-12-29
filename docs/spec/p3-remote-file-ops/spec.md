# P3 远端文件操作规格

> 状态：待评审
> 日期：2026-11-22
> 范围：NAS 桌面端（Tauri 2 + Rust + Vue 3）P3「主框架与文件浏览」剩余部分

## 1. 背景与已验证事实

服务端源码位于 `D:\workspace\Scm\Scm.Com\Nas.Server`，通过 `DynamicWebApiConvention` 把 `*Service` 自动映射为控制器：

| 方法 | 动作名处理 | HTTP 动词 | 路由 |
| --- | --- | --- | --- |
| `GetPagesAsync` | 去掉 `Async`、去掉前缀 `Get` | GET | `/Api/{控制器}/Pages` |
| `AddAsync` | `add` 映射为 POST | POST | `/Api/{控制器}/Add` |
| `UpdateAsync` | `update` 映射为 PUT | PUT | `/Api/{控制器}/Update` |
| `DeleteAsync` | 去掉动词 `Delete` 后为空 | DELETE | `/Api/{控制器}` |
| `GetEditAsync` | 方法带 `[HttpGet("{id}")]` | GET | `/Api/{控制器}/Edit/{id}` |

控制器名：`NasResPublic`、`NasResDevices`、`NasResSecret`、`NasResTrash`（`NasResFileService` 子类，去掉 `Service` 后缀）。

关键结论：

1. `Pages` 是 GET 接口，参数走查询串；当前 [api.rs](../../../src-tauri/src/api.rs) 的 `list_files` 使用 POST form，需修正。
2. 新建目录只支持目录：`AddAsync` 强制 `type = Dir`，校验父目录存在且类型为目录，重名报错。
3. 重命名/移动共用 `UpdateAsync`：`dao = model.Adapt(dao)` 会用请求体覆盖整行，因此必须“先 GET Edit 拿完整 DTO，再改 `name`，最后 PUT Update”，避免 `type/kind/size/hash/ver` 被清零。
4. 删除是物理删除（`DeleteRecord` 执行 `DELETE`），删除前服务端会写操作日志；参数为逗号分隔的 `ids`。
   > **后续变更（2026-12）**：服务端 `NasResFileService.DeleteAsync` 已改为软删除（移入回收站、级联子孙），三个空间 Service 不再继承它，删除统一走 `DELETE /Api/NasResFile?ids=...`，不再按空间分路由；客户端 `remote_delete` / `delete_items` 已同步去掉 `space` 参数。下表与下方签名记录的是 p3 阶段原始实现，仅作历史参照。
5. 文件传输接口前缀是 `/Api/Nas/`（`NasEnv.FileUploadUrl` 等），下载地址为 `/Api/Nas/Df/{id}`，需要携带 `Authorization` 头。
6. 原 WPF 客户端的远端右键菜单（新建目录/新建文档/删除）方法体为空，属于未实现功能，本次为新增实现，无历史行为需要兼容。
7. 上传需要先 `POST /Api/Nas/File` 落临时文件，再通过同步接口 `PostSync(opt=Create, src=临时文件名)` 落到目标目录；该链路依赖 P4 同步引擎与目录映射，本阶段不做。

## 2. 本阶段范围

### 2.1 修正远端分页请求

`list_files` 改为 GET + 查询参数：

- 公共/设备：`GET /Api/NasResPublic/Pages?opt=1&dir_id={dir_id}&page={page}&limit={limit}`
- 私密：额外带 `secret={token}`
- 回收站：`GET /Api/NasResTrash/Pages?page={page}&limit={limit}`（不带 `opt`、`dir_id`）

### 2.2 远端目录操作（公共/设备/私密）

| 功能 | 接口 | 请求体 |
| --- | --- | --- |
| 新建文件夹 | `POST /Api/NasRes{Space}/Add` | `{ "dir_id": <number>, "name": "<名称>" }` |
| 重命名 | `GET /Api/NasRes{Space}/Edit/{id}` 后 `PUT /Api/NasRes{Space}/Update` | Edit 返回的完整 DTO，仅替换 `name` |
| 删除（批量） | `DELETE /Api/NasRes{Space}?ids=1,2` | 无 |

> **后续变更（2026-12）**：Nas.Net 服务端四个空间 Service 已不再继承 `NasResFileService`，只保留 `Pages` 等查询动作；新建与重命名也和删除一样统一收口到 `/Api/NasResFile`：`POST /Api/NasResFile`（body 含必填 `label`）、`GET /Api/NasResFile/Edit/{id}` + `PUT /Api/NasResFile`。客户端 `Space::base_path()` 已移除，`create_folder` / `rename_item` / `delete_items` 共用 `FILE_PATH`。另外服务端 `/Api/NasResFile` 在 `dir_id=0` 时回退公共根，因此桌面/移动端在设备、公共、私密空间的**首级禁用「新建文件夹」**，进入具体目录后才可新建。下表与 §3 中按空间拼写的写接口为 p3 阶段历史记录。

校验规则：

- 名称 `trim` 后不能为空，不能包含 `/`、`\`。
- `dir_id`、`id` 必须是合法 i64（雪花 id 以字符串从服务端下发）。
- 删除时 ids 至少一个，去重后提交。
- 回收站空间不提供上述操作（已有恢复/清空）。

### 2.3 单文件下载

- 下载地址： `/Api/Nas/Df/{id}`。
- 请求带 `Authorization: Terminal base64(...)`（复用 `api::build_authorization`）。
- 保存目录：`%USERPROFILE%\Downloads`，不存在时退回用户主目录。
- 文件名：取远端 `name` 的纯文件名部分（去掉路径分隔符）；若已存在则追加 ` (1)`、` (2)`。
- 流式写入（`response.chunk()` + `tokio::fs`），失败时删除半成品并返回错误。
- 返回保存后的绝对路径，前端提示用户。

## 3. 代码改动

### 3.1 `src-tauri/src/api.rs`

新增/修改：

```rust
async fn get_query<T>(http, url, query: &[(&str, String)], auth) -> AppResult<T>
async fn get_json_value(http, url, auth) -> AppResult<serde_json::Value>
async fn put_json_ok<B: Serialize>(http, url, body, auth) -> AppResult<()>
async fn delete_ok(http, url, auth) -> AppResult<()>

impl Space {
    fn base_path(self) -> &'static str // "/NasResPublic" ...
}

pub async fn create_folder(http, info, space, dir_id: i64, name: &str) -> AppResult<()>
pub async fn rename_item(http, info, space, id: &str, name: &str) -> AppResult<()>
pub async fn delete_items(http, info, space, ids: &[String]) -> AppResult<()>
pub fn download_url(info: &TerminalInfo, id: &str, large: bool) -> String
```

`list_files` 内部改为构造 `Vec<(&str, String)>` 并调用 `get_query`。`post_form` 仍保留给 `/NasResSecret/Status`。

### 3.2 `src-tauri/src/commands.rs`

新增命令：

```rust
remote_create_folder(space, dir_id: String, name: String) -> AppResult<()>
remote_rename(space, id: String, name: String) -> AppResult<()>
remote_delete(space, ids: Vec<String>) -> AppResult<()>
remote_download(id: String, name: String, size: i64) -> AppResult<String>
```

复用 `require_terminal`；新增私有 `parse_i64(text, label)` 与 `safe_file_name(name)`。

### 3.3 `src-tauri/src/lib.rs`

注册以上 4 个命令。

### 3.4 `src/api/index.js`

新增导出：`remoteCreateFolder`、`remoteRename`、`remoteDelete`、`remoteDownload`。

### 3.5 `src/components/RemoteBrowser.vue`

- `selectedId` 改为 `selectedIds`（数组），行首增加复选框；单击切换选中，双击目录进入。
- 工具栏按钮：`新建文件夹`、`重命名`（仅单选）、`删除`（多选）、`下载`（仅单选文件）。
- 新增内联弹窗组件（不使用 `window.prompt`，保证 WebView2/WKWebView 一致）：
  - 输入弹窗用于新建/重命名；
  - 确认弹窗用于删除；
  - 操作成功后 `load()` 刷新并清空选择。
- 下载成功后展示保存路径；失败展示错误。
- `space === "trash"` 时隐藏操作按钮。

## 4. 明确不做（本阶段）

- 上传：依赖 P4 同步引擎与目录映射，且服务端 `/Api/Nas/File` 只落临时目录。
- 移动/复制到其他目录：UI 未设计目录树，留待 P4。
- 大文件分片/断点续传：P4 统一实现。
- 本地目录 ↔ 远端目录映射（`nas_cfg_folder` 启停）：按计划在 P4/P5 处理。

## 5. 验收

1. `cargo check` 在 `Nas.App/src-tauri` 通过，无新增警告。
2. `npm run build` 在 `Nas.App` 通过。
3. 真实服务端手工冒烟：
   - 公共空间分页正常加载（GET 生效），翻页与进入子目录正常。
   - 新建文件夹后当前页可见；重名时报服务端错误。
   - 重命名后名称更新且类型/大小/时间未被清空。
   - 删除后列表不再出现。
   - 下载小文件与大文件各一次，文件落在 Downloads 且可打开。
   - 私密空间解锁后分页与操作正常（`secret` 参数随查询串传递）。
4. 回归：回收站恢复/清空、本地目录浏览不受影响。

## 6. 需要确认

- 是否同意本阶段暂缓“上传”，先完成分页修正、新建/重命名/删除、下载四项？
- 下载默认保存到 `Downloads`（无系统选择框），是否可接受？
