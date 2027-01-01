# API 多语言状态返回契约

> 适用范围：Nas.Net / Scm.Net 动态 WebApi 与 Nas.App（Tauri Rust + Vue 3）之间的业务错误返回。
> 约定日期：2026-12-27。后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-01）。
> 配套契约：成功响应的 `data` 非空口径见 `docs/spec/api-non-null-contract.md`（IMP-02）、网络传输层 snake_case 命名见 `docs/spec/api-snake-case-contract.md`（IMP-03）；三者共同构成多端互通 API 契约。

## 1. 目标

在多语言场景下，服务端**不返回面向用户的中文提示文本**，只返回机器可读状态；客户端按当前语种渲染文案。

## 2. 响应契约分层

统一响应信封 `{ code, message, data, state? }`，三层各司其职：

| 层 | 定位 | 取值 |
|---|---|---|
| HTTP 状态 | 传输层结果 | 业务异常仍为 `200`（统一信封成功受理）；鉴权中间件/网关失败可为 `401/403/500` |
| `code` | **业务成功/失败标记（二元语义）** | `200` 成功；失败统一 `1000`（`ResultCodeEnum.BusinessError`），不再按 1001/1003 等细分类 |
| `state` | **唯一业务语义载体** | `api.state.{模块}.{对象}.{原因}`，含鉴权等流程控制保留键 |
| `message` | 兼容字段 / 日志 | 状态异常时与 `state` 一致（旧 DLL 下仅 `message` 承载状态键）；历史中文异常保持原样，供旧客户端回退 |

`code` 与 HTTP 状态数值范围重叠但语义独立，不冲突：客户端先判 HTTP 2xx，再判信封 `code == 200`，最后按 `state` 决定业务结果与错误类别。

## 3. 状态键规范

- 前缀固定 `api.state.`，格式 `api.state.{module}.{object}.{reason}`，全小写点分；
- 集中定义在 `Nas.Net/Nas.Common/NasApiState.cs`，禁止在业务代码里散落字符串字面量；
- `api.state.response.data_missing`：客户端收到成功信封但 `data` 缺失或为 `null` 时的契约违约状态键（见 `docs/spec/api-non-null-contract.md`）；
- **保留的流程控制键**（客户端硬编码识别为鉴权失效，映射 `AppError::Unauthorized` 以触发刷新令牌/重新绑定）：
  - `api.state.unauthorized`
  - `api.state.forbidden`
  - `api.state.secret.locked`（私密解锁令牌失效，客户端据此重新锁定私密目录）
- 动态值（文件名、ID、数量、路径）**不得拼进状态键**，以免状态键爆炸；需要时通过响应 `data` 或前端文案插值传递。
- 每个状态键必须在 `Nas.App/src/i18n/messages/common/{zh-CN,zh-TW,en}.js` 补齐三语文案；服务端常量与三语包需保持一一对应。

## 4. 服务端实现

### 4.1 异常类型（已合并）

不设独立状态异常子类。`Scm.Net/Scm.Common/Exceptions/ApiException.cs` 的 `BusinessException` 统一承担：

```csharp
public class BusinessException : ApiException
{
    public string State { get; }   // message 以 "api.state." 开头时自动填充，否则为 null

    public BusinessException(string message) : base(message, ResultCodeEnum.BusinessError) { ... }
    public BusinessException(string message, int code) : base(message, code) { ... }
}
```

`Scm.Net/Scm.Core/Configure/Filters/GlobalExceptionFilter.cs` 的单一分支：

```csharp
else if (context.Exception is BusinessException e)
{
    result.Code = e.Code;
    result.State = e.State;
    result.Message = e.State ?? e.Message;
}
```

业务代码统一写法（无需传第二个 `code` 参数）：

```csharp
throw new BusinessException(NasApiState.PhotoAlbumDuplicate);
```

### 4.2 DLL 对齐现状

`Nas.Net/Libs` 已同步 Scm.Net 最新程序集：`BusinessException` 带 `State` 属性、`ScmApiResponse` 带 `state` 字段，Nas.Net 直接下发 `{ code: 1000, state: "api.state.xxx", message: null }`；`SyncResult` 等自定义结构同样带 `state`，`message` 仅作兜底。客户端 `extract_state` 仍兼容从 `message` 提取状态键，用于对接更早的服务端版本。

## 5. 客户端实现

- `src-tauri/src/api.rs`：`ApiEnvelope.state` 接收状态键；`extract_state` 优先取 `state`、兼容 `message` 中的 `api.state.*`；`envelope_error` 按**保留键**判定 `AppError::Unauthorized`，其余状态键归 `AppError::Api`；旧服务端 `code = 401/403` 仅在无状态键时作兼容回退。
- `src-tauri/src/error.rs`：`AppError` 序列化 `{ code, message, state }`，`state()` 返回状态键。
- `src/utils/format.js::errorText`：优先按 `error.state` 查三语 i18n，未命中回退原文以兼容旧服务端中文错误；非调试模式（`debugMode` 关闭）下 `network` / `http` 传输层异常隐藏原始请求信息（URL、参数、响应原文），按超时 / 连接失败 / 请求异常返回通用网络提醒，调试模式下仍展示原始信息便于排查。
- Rust 侧本地校验（如 `api/photo.rs::validate_name`）一律返回 `AppError::Api("api.state.common.invalid_name")`，不写中文文案。
- 无业务模块归属的错误统一收敛到 `api.state.common.*`（`invalid_param` / `duplicate` / `not_found` / `business_error` / `invalid_name` / `upload.*`），与 Scm.Net 的 `ScmApiState` 保持同一规则。

## 6. 兼容与迁移

- 旧服务端仍可能返回 `1001/1003/401/403` 与中文 `message`：客户端只判 `code != 200` 即失败，状态键优先，未命中则原样展示中文，行为不变。
- 历史中文异常按模块逐步改造，不随单次改动全量迁移；**新代码禁止新增面向用户的中文异常文本**。
- 验收要点：
  1. 业务失败时 HTTP 200、`code = 1000`，`state` 或 `message` 为 `api.state.*`，响应中无中文用户文案；
  2. 简/繁/英三语下同一状态键渲染对应本地化文案，无串语言；
  3. `api.state.unauthorized` / `api.state.forbidden` 能触发客户端鉴权失效流程；
  4. `NasApiState` 常量与三语 i18n 键集合零缺失、零多余。
