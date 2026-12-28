# 跨端网络传输层命名契约（snake_case）

> 适用范围：Nas.Net / Scm.Net 动态 WebApi 与 Nas.App（桌面 / 移动）及未来其它技术平台之间的 HTTP 网络传输。
> 约定日期：2026-12-28。与 `docs/spec/api-state-contract.md`（状态契约）、`docs/spec/api-non-null-contract.md`（非空数据契约）共同构成多端互通 API 契约；后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-03）。

## 1. 目标

网络传输层默认全部使用**小写下划线（snake_case）**命名，兼顾 .NET / Java / Go / Python / Rust / JavaScript 等不同技术平台的默认序列化习惯，避免大小写与下划线映射缺失导致字段被绑定为 `0` / 空值、或读写落到错误记录等静默故障。

## 2. 口径与边界

| 层 | 命名约定 | 示例 |
|---|---|---|
| HTTP 请求体 JSON 字段 | `snake_case` | `header_id`、`res_id`、`tag_id`、`new_name` |
| HTTP 查询参数键 | `snake_case` | `?res_id=123&tag_id=1&page=1` |
| HTTP 响应信封与 `data` 字段 | `snake_case`（信封为单字小写） | `code`、`message`、`data`、`state`、`total_items`、`shoot_time` |
| 业务状态键 | 全小写点分 `api.state.*` | `api.state.unauthorized` |
| 客户端内部边界（Tauri `#[tauri::command]` ↔ JS、Vue 组件 props/状态） | 沿用既有 `camelCase` | `resId`、`headerId`（不受网络契约约束） |

**区分网络边界与内部边界**：本契约只约束「客户端 ↔ 服务端」的 HTTP 传输；Tauri Rust ↔ JS 属于同一应用内部 IPC，继续沿用现有 camelCase 兼容策略。若服务端 snake_case DTO 直接透传给 JS（如 `FileTagRef` 的 `tag_id` / `res_id`），则连内部序列化也保持 snake_case，不要加 `rename_all = "camelCase"`。

## 3. 服务端实现

- DTO 属性、JSON 序列化与模型绑定统一 snake_case；`Scm.Net` 的 `NewtonJsonSetup` 不做 camelCase ↔ 下划线自动映射，因此**不能依赖 MVC 的大小写容错**来替代下划线命名。
- 新增 Controller 参数的查询名同步使用 snake_case，例如 `res_id`、`tag_id`、`start_date`；若参数变量仍为 camelCase，须显式声明 `[FromQuery(Name = "res_id")]`。
- 对关键写接口继续保留字段有效性校验（如 `header_id <= 0 || res_id <= 0` 直接抛状态异常），确保命名漂移不会静默写入脏数据。
- 新接口禁止在请求体或响应 `data` 中新增 camelCase 字段；存量 camelCase 字段按 IMP-03 逐模块收敛。

## 4. 客户端实现

- `src-tauri/src/api/` 下所有网络 DTO（请求体与响应）字段声明为 snake_case，**禁止**对网络 DTO 加 `#[serde(rename_all = "camelCase")]`。
- `get_query` / `post_json` / `put_json` / `delete_ok` 等统一封装的查询参数键与请求体键一律 snake_case。
- 响应反序列化为兼容旧服务端可保留 `#[serde(alias = "camelCase")]` 与 `de::text` / `de::i64_or_string`；新服务端无需 alias 即可正确解析。
- 服务端 snake_case 字段如需在 JS 侧以 camelCase 消费，转换集中在 `commands/` 或 `src/api/index.js`，不反向改写网络 DTO。

## 5. 兼容与迁移

- 查询参数由 camelCase 改为 snake_case 属于**前后端同批变更**：服务端先为对应参数补 `[FromQuery(Name = "xxx_yyy")]`（或同时接受旧名）过渡，客户端再切到 snake_case；不得单方面改一端。
- 响应侧客户端保留 alias 期间，新旧服务端可并存；alias 仅在历史接口收敛完成后移除。
- 存量迁移清单与执行顺序见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md` 的 IMP-03。

## 6. 验收要点

1. 新增或修改的跨端接口，抓包请求体与查询参数键均为 snake_case，响应 `data` 无驼峰字段。
2. 关键关联字段（`header_id`、`res_id`、`tag_id` 等）在真实调用中正确绑定，不出现 0 值静默写库。
3. 桌面端与移动端调用同一接口使用的字段口径一致；旧服务端返回 camelCase 时客户端仍能解析（过渡期）。
4. 客户端内 Rust 网络 DTO 的 `serde` 属性中不再出现 `rename_all = "camelCase"`（存量例外以 IMP-03 清单为准）。
