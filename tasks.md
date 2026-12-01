# 任务清单：TOTP 参照原生迁移

已按顺序完成并勾选，保留为验收记录。

## T1 审查后端数据层（后台代理产出）

- [x] 阅读 `src-tauri/src/db/otp.rs`、`src-tauri/src/api/otp.rs`、`src-tauri/src/commands/otp.rs`、`src-tauri/src/db/entities.rs`、`src-tauri/src/db/schema.rs`
- [x] 对照 `NasAppTotpManager` / `NasAppOtpDao` / `NasTotpSync` 校对：字段映射、`modify_time DESC, id DESC` 排序、`sync_handle` 状态流转、`remote_time` 基线键、push→pull 顺序、每页 50
- [x] 校对 `otp_save` 校验（账号/密钥非空、Base32、新增按 secret 去重）与 `otp_delete` 软删除
- [x] 修正偏差；确认 `secret` 大写入库、返回 `id`/`nasId` 为字符串

## T2 注册命令与编译

- [x] `src-tauri/src/lib.rs`：`invoke_handler` 增加 `otp_list/otp_get/otp_save/otp_delete/otp_import/otp_sync`
- [x] 确认 `db.rs`/`api.rs`/`commands.rs` 的 `mod otp;` 顺序与现有模块一致
- [x] `cargo check --manifest-path src-tauri/Cargo.toml --lib`
- [x] `cargo test --manifest-path src-tauri/Cargo.toml --lib`
- [x] `rustfmt --edition 2021` 仅改动文件

## T3 前端 API 封装

- [x] `src/api/index.js` 增加 `otpList/otpGet/otpSave/otpDelete/otpImport/otpSync`（参数形状与 Rust 命令一致）
- [x] 移除 `AppTotpView.vue` 对 `getSetting/setSetting/syncPull/syncPush` 的依赖

## T4 TOTP 工具函数

- [x] `src/views/mobile/app/otp/totp.js` 增加 `formatCode`
- [x] `parseOtpAuthUri`：校验 host 为 `totp`；secret 大写去空白；digits 仅 6/8；period < 1 回落 30
- [x] 增加 `isValidSecret`（Base32 解码后非空）

## T5 重写 AppTotpView.vue

- [x] 列表页：4/80 padding、卡片 12/4 外边距与 0.5 描边、40 头像、15sp 粗体发行方、12sp 账号、20 箭头、空态可点、FAB、顶栏「同步令牌」
- [x] 长按删除确认（带显示标题）
- [x] 添加选择弹窗：扫码（提示不支持）/快速添加/手动输入
- [x] 详情页：80 头像、36sp 首字母、20sp 发行方、14sp 账号、40sp 验证码（中间空格）、13sp 倒计时、6 进度条、提示文案、底部 48 复制/删除
- [x] 详情页顶栏显示标题 + 编辑按钮；删除后回列表
- [x] 编辑页：整页表单 + 底部 48「保存」，字段顺序与占位/helper 文案、算法/位数/周期、四类校验
- [x] 链接页：多行输入 + 剪贴板预填 + helper + 底部「添加」
- [x] 每秒刷新（仅详情页），离页清理定时器；`onActivated` 重载列表
- [x] 旧 `app.totp.entries` 一次性迁移（`otpImport` + `app.totp.migrated` 标记）

## T6 i18n

- [x] `zh-CN.js`、`zh-TW.js`、`en.js` 补齐 `app.totp.*`（见 spec 4.5）
- [x] 删除无引用的旧键（`addChoice`、`syncHint` 等）

## T7 验证与收尾

- [x] `npm run build`
- [x] `git diff --check`
- [x] `git status --short` 确认仅预期文件变更（`spec.md`/`tasks.md` 为本次规划产物）
- [x] 汇总：数据层、四页布局、验证结果；不宣称真机验证
