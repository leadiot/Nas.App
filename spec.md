# 动态口令（TOTP）参照原生重新迁移

## 1. 目标

把 `Nas.App` 的动态口令功能从「`app.totp.entries` 设置项 + 通用 `syncPull/Push`」改为与 `Nas.Android` 一致：
本机 SQLite 表 + 增量同步 + 列表/详情/编辑/链接四页界面，布局尺寸按原生 dp/sp 对齐。

## 2. 现状（已核实）

- 前端 `src/views/mobile/app/otp/AppTotpView.vue`：单文件承载列表/详情/编辑 + 弹窗，数据存 `settings` 的 `app.totp.entries`，同步走 `syncPull("Otp")`；列表项不显示验证码（与原生一致），详情页才显示。
- `src/views/mobile/app/otp/totp.js`：WebCrypto 生成验证码、`remainingSeconds`、`parseOtpAuthUri`、`base32Decode` 已具备，但缺少 `formatCode`（原生详情页验证码中间插空格）、链接未校验 `totp` 类型。
- `src/api/index.js`：无 `otp_*` 封装。
- 后端：`src-tauri/src/{db,api,commands}` 下无 `otp.rs`；`commands/app.rs` 等沿用 `{ input }` / `{ ids }` 参数约定。
- 原生参考（`D:\workspace\Git\Nas.Android`）：
  - `views/app/otp/AppTotpActivity.java`、`AppTotpInfoActivity.java`、`AppTotpEditActivity.java`、`AppTotpUriActivity.java`、`AppTotpAdapter.java`
  - `res/layout/{activity_app_totp,item_app_totp,activity_app_totp_info,activity_app_totp_edit,activity_app_totp_uri}.xml`
  - `res/values/strings.xml` 671–717 行、`menu/menu_app_totp.xml`、`menu/menu_app_totp_detail.xml`
  - `utils/TotpUtils.java`、`dba/NasAppTotpManager.java`、`dvo/app/NasAppOtpDvo.java`

## 3. 数据层

### 3.1 表结构（`src-tauri/src/db/schema.rs`，DB_VER 升到 18）

`nas_app_otp`：`id INTEGER PK AUTOINCREMENT`、`nas_id INTEGER`（默认 0）、`issuer TEXT`、`account TEXT`、`secret TEXT`、`secret_alg INTEGER`、`algorithm INTEGER`（1 SHA1 / 2 SHA256 / 3 SHA512）、`digits INTEGER`（4/6/8）、`period INTEGER`（默认 30）、`row_status`、`row_delete`、`sync_handle`、`create_time`、`modify_time`、`remote_time`。索引：`nas_id`、`secret`。

与原生 `NasAppOtpDao` 字段对齐；排序 `modify_time DESC, id DESC`（`NasAppTotpManager.listTotpDao`）。

### 3.2 命令契约（前端唯一依赖）

| 命令 | 入参 | 出参 |
| --- | --- | --- |
| `otp_list` | 无 | `OtpItem[]` |
| `otp_get` | `{ id }` | `OtpItem \| null` |
| `otp_save` | `{ input }` | `OtpItem` |
| `otp_delete` | `{ ids: string[] }` | `number`（删除条数） |
| `otp_import` | `{ inputs: object[] }` | `number`（导入条数） |
| `otp_sync` | 无 | 同步结果（`{ pushed, pulled }` 或布尔，前端只判异常） |

`OtpItem`（camelCase）：`id`/`nasId` 字符串；`issuer`、`account`、`secret`、`algorithm`、`digits`、`period` 数值；附带 `syncHandle`、`modifyTime` 等同步基线。

业务规则：
- `otp_save`：`account` 非空、`secret` 非空且 Base32 可解码（空字节视为非法）、新增时按 `secret` 去重（已删除记录不参与）；更新时置 `sync_handle = HandleTodo`；`secret` 统一 `trim + to_uppercase + 去掉空白`。
- `otp_delete`：软删除（`row_delete = Yes`、`sync_handle = Todo`、更新 `modify_time`）。
- `otp_sync`：与原生 `NasTotpSync` 一致——先 push 本地待同步，再按 `time` 基线分页 pull（每页 50），落库去重键 `nas_id`，成功后回写基线与 `sync_handle = Done`；远端 `/NasSyncOtp/Pull|Push`。

### 3.3 注册

`src-tauri/src/lib.rs` 的 `invoke_handler` 增加 `otp_list/otp_get/otp_save/otp_delete/otp_import/otp_sync`，并保持 `mod` 顺序整洁（`commands.rs`、`db.rs`、`api.rs` 内 `mod otp;`）。

## 4. 前端

### 4.1 `src/api/index.js`

新增 `otpList()`、`otpGet(id)`、`otpSave(input)`、`otpDelete(ids)`、`otpImport(inputs)`、`otpSync()`，与现有 `note*/contact*` 风格一致。

### 4.2 `src/views/mobile/app/otp/totp.js`

- 新增 `formatCode(code)`：长度 ≥4 时中间插一个空格（`"123456" → "123 456"`），与 `TotpUtils.formatCode` 一致。
- `parseOtpAuthUri`：`host` 存在且不等于 `totp` 时返回 `null`；`secret` 统一大写去空白；`digits` 仅接受 6/8；`period` < 1 回落 30。
- 新增 `isValidSecret(text)`：按 RFC4648 过滤后能解出非空字节。

### 4.3 `AppTotpView.vue`（重写为四页，`view: list | info | edit | uri`）

布局数值全部来自原生 XML：

**列表**
- 容器：`padding-top 4`、`padding-bottom 80`；每项外边距 `12px 4px`。
- 卡片：圆角 8、`elevation 1`、`0.5px` 描边 `divider`、背景 `background_surface`、内边距 12。
- 头像 40×40 圆形，`primary_500` 底、白字 18sp 粗体（`list_item_avatar_text_size`），取发行方/账号首字母，否则 `#`。
- 发行方 15sp 粗体 `text_primary`，左距 12，单行省略；账号 12sp `text_secondary`，上距 2；无发行方显示「未命名」。
- 尾部箭头 20×20、`text_hint` 着色。
- 点击进详情；Java 端无长按删除外的额外行为——保留长按（600ms）弹删除确认，文案「确定要删除「{标题}」吗？」。
- 空态：整页居中，16sp 主题色「暂无令牌，点击添加」，可点击打开添加选择。
- FAB 右下（`right 16`、`bottom 80 + inset`）。
- 顶栏菜单仅「同步令牌」，点击调 `otpSync()` 后重载。

**详情**
- 卡片 `margin 16px 16px 0`、内边距 `20px 24px`、圆角 8、描边 0.5。
- 头像 80×80、首字母 36sp；发行方 20sp 粗体上距 12；账号 14sp `text_hint` 上距 2。
- 验证码 40sp 等宽粗体 `primary_700`、`letter-spacing .15`、上距 20、居中，取 `formatCode`。
- 倒计时 13sp `text_secondary`、上距 8，「%d 秒后刷新」。
- 进度条高 6、上距 12、主题色，最大值为 `period`，进度为剩余秒数。
- 提示 12sp `text_hint` 居中，左右 24、上 24。
- 底部操作栏：白底、内边距 `16px 8px`，两个等高 48 按钮「复制验证码」「删除」（删除用错误色）。
- 每秒刷新验证码/倒计时，离开页面停止定时器。
- 顶栏标题用显示标题（发行方 (账号)），右侧编辑按钮。
- 删除后回到列表并重载。

**编辑**
- 整页表单，内容区 `padding 16`，底部通栏 48px「保存」，外边距 16。
- 字段顺序：发行方（可选，占位「如 Google、GitHub」）→ 账号（占位「如 user@example.com」，必填）→ 密钥（标签用错误色 `secondary_500`，占位「Base32 密钥（A-Z、2-7）」，helper「支持 A-Z 与 2-7 的 Base32 字符，自动转大写」，自动大写、去空格、最多 128）→ 算法下拉（SHA1/SHA256/SHA512 → 1/2/3）→ 位数下拉（4/6/8）→ 周期（数字，默认 30，范围 1–999，越界回落 30）。
- 校验提示：账号空 →「账号不能为空」；密钥空 →「密钥不能为空」；Base32 非法 →「密钥格式不正确」；新增重复 →「该令牌已存在」。
- 保存成功 toast「令牌已保存」/「令牌已添加」，返回上一页并重载。
- 标题：新增「添加令牌」/ 编辑「编辑令牌」。

**链接添加**
- 整页：标签「OTP 链接」，多行输入（≥4 行，等宽可滚动），占位「粘贴 otpauth:// 链接」，helper「支持 otpauth:// 链接，可从二维码页面复制或手动粘贴」，底部通栏 48px「添加」。
- 打开时读剪贴板：仅当内容能被 `parseOtpAuthUri` 解析才预填。
- 添加：空/解析失败 →「无法识别的令牌链接」；重复 →「该令牌已存在」；成功 toast「令牌已添加」并返回列表。
- 标题「添加令牌」。

**添加选择**
- 点击 FAB/空态弹出：标题「添加令牌」，三项「扫码添加」「快速添加」「手动输入」。
- 扫码：Web 无扫码桥，提示「当前环境不支持扫码，可复制 otpauth:// 链接后用快速添加」。

### 4.4 旧数据迁移

首次进入列表时，若设置项 `app.totp.entries` 有内容且未迁移（`app.totp.migrated` 未置位），解析后调 `otpImport`，成功后写入标记；失败只提示不阻塞页面。

### 4.5 i18n

`src/i18n/messages/app/{zh-CN,zh-TW,en}.js` 补齐/更新 `app.totp.*`：

`title`、`addTitle`(添加令牌)、`editTitle`(编辑令牌)、`add`、`uri`(快速添加)、`manual`(手动输入)、`scan`(扫码添加)、`scanUnsupported`、`issuer`、`issuerHint`、`account`、`accountHint`、`accountRequired`、`secret`、`secretHint`、`secretHelper`、`secretRequired`、`secretInvalid`(密钥格式不正确)、`algorithm`、`digits`、`period`、`periodHint`、`untitled`(未命名)、`empty`(暂无令牌，点击添加)、`copy`(复制验证码)、`copied`、`deleteConfirm`(带标题)、`invalidUri`(无法识别的令牌链接)、`duplicate`(该令牌已存在)、`notFound`(令牌不存在)、`codeError`、`remaining`、`uriLabel`、`uriHint`、`uriHelper`、`detailTip`、`saved`(令牌已保存)、`added`(令牌已添加)、`sync`(同步令牌)、`syncDone`(令牌同步完成)、`syncFailed`(令牌同步失败，请稍后重试)、`syncUnbound`(请先绑定设备后再同步令牌)。

旧键 `addChoice`、`syncHint` 若无引用则删除。

## 5. 验证

1. `cargo check --manifest-path src-tauri/Cargo.toml --lib`
2. `cargo test --manifest-path src-tauri/Cargo.toml --lib`
3. 仅格式化改动文件：`rustfmt --edition 2021 src-tauri/src/db/otp.rs src-tauri/src/api/otp.rs src-tauri/src/commands/otp.rs`
4. `npm run build`
5. `git diff --check`、`git status --short` 复核无多余文件

不宣称真机验证；浏览器预览无 Tauri 运行时，仅做构建校验。

## 6. 不做

- 不实现扫码（Web 无相机桥，只提示）。
- 不引入新的全局样式类，页面私有样式写在组件 `scoped` 内；公共可用类复用 `app.css`。
- 不改动联系人/短信/待办等其它模块。
