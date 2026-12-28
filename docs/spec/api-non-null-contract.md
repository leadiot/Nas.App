# 跨端 API 非空数据契约

> 适用范围：Nas.Net / Scm.Net 动态 WebApi 与 Nas.App（桌面 / 移动）及未来其它端之间互通的调用。
> 约定日期：2026-12-27。与 `docs/spec/api-state-contract.md`（错误语义契约）、`docs/spec/api-snake-case-contract.md`（网络传输层命名契约）配套使用；后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-02）。

## 1. 目标

多端互通调用的成功响应中，`data` **尽可能不返回 `null`**，用类型稳定、语义明确的非空值表达「无内容 / 无结果」，避免各端对 `null` 的解析差异（Rust `Option<T>`、JS `null`/`undefined`、C# 引用类型）导致空引用、误判失败或额外判空分支。

## 2. 返回值口径

| 场景 | 约定返回 | 禁止 |
|---|---|---|
| 写操作（新增 / 修改 / 删除 / 加入 / 移出 / 状态变更）且无业务返回值 | `{}`（空 JSON 对象） | `data: null` |
| 写操作需要客户端回写标识或结果 | 结构化对象，如 `{ "id": "...", "affected": 1 }` | 只报成功、返回 `null` |
| 集合 / 分页查询 | 空数组 `[]`；分页为 `items: []`、`totalItems: "0"` | `null` / 省略集合字段 |
| 单对象查询无匹配 | 优先返回字段为默认值的空对象（如 `id: "0"`），或按业务语义抛 `BusinessException(NasApiState.NotFound)` | `data: null` |
| 计数 / 布尔类结果 | `0` / `false`（服务端布尔按 `ScmBoolEnum` 数值 `1`=False、`2`=True） | `null` |
| 业务失败 | 按 `api-state-contract.md`：`code = 1000` + `state` 状态键；错误响应不携带 `null` data | `data: null` |

补充：写接口若客户端需要判断「本次是否实际发生变更」（例如幂等加入是否新建），应在 `data` 中给出显式字段（如 `created = 1`、`affected = 0`），而不是用 `null` 与对象区分。

## 3. 例外（不受本约定约束）

- 服务端内部辅助方法、DAO、缓存、第三方适配器可返回 `null`，不对外暴露；
- 文件 / 二进制流响应（`FileResult`、`Vf` / `Vt` 缩略图）与 HTTP 204 无正文响应；
- 明确标注「允许无结果」的历史兼容接口（对应客户端 `read_envelope_opt`），改造前保持原行为，待逐接口收敛。

## 4. 服务端实现

`Scm.Net/Scm.Core/Configure/Filters/AopActionFilter.cs` 在统一包装成功响应时归一化：

```csharp
if (isObject && !SkipJsonResult(context))
{
    // 跨端契约：无业务返回值的接口统一给 {}，不下发 data: null
    actionResult.Result = new JsonResult(ServerUtils.Success(actionData ?? new Dictionary<string, object>()));
}
```

- 一处归一化覆盖所有走 `AopActionFilter` 的动态 WebApi，无需逐接口改返回类型；旧客户端忽略 `data`，完全兼容。
- 新写接口如需返回新记录 ID、影响行数或幂等结果，直接返回对应 DTO / 匿名对象，不要为了「只报成功」而返回 `void` + `null`。
- 业务异常由 `GlobalExceptionFilter` 输出 `ScmApiResponse`（无 `Data` 字段），不产生 `data: null`。

## 5. 客户端实现

- `src-tauri/src/api.rs::unwrap_envelope`：`data` 缺失或为 `null` 视为服务端契约违约，返回 `AppError::Api("api.state.response.data_missing")`，不再下发中文「接口未返回数据」；
- `response_ok` / `post_json_ok` / `put_json_ok` / `delete_ok` 只校验信封成功与否、忽略 `data`，新旧服务端均兼容；
- `read_envelope_opt` 仅限明确允许「无结果」的历史接口，新接口不得使用；
- Tauri `#[tauri::command]` 返回 `AppResult<()>` 时，跨 Rust → JS 边界会得到 `null`；这属于客户端内部边界，不是多端互通 API。新命令若 JS 侧需要对象，优先返回具体 DTO，或在 `src/api/index.js` 统一归一化。

## 6. 兼容与迁移

- 服务端归一化 `null → {}` 对旧客户端无破坏（旧客户端读 `code` 与 `state`，忽略 `data`）；
- 存量 `data: null` 接口按模块逐步补结构化返回值（如受影响数量、新记录 ID），不随框架归一化一次性全量改写；
- 验收要点：
  1. 任意跨端成功接口响应中 `data` 不为 JSON `null`（写操作为 `{}`，集合为 `[]`）；
  2. 多端（桌面 / 移动）调用同一写接口后，`data` 类型一致，无需 `null` 特判；
  3. 旧版服务端返回 `data: null` 时，客户端仍按既有逻辑工作，缺数据错误以状态键呈现、无中文文本。
