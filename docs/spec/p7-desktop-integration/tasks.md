# P7 桌面集成实施任务

## [x] 任务 0：规格

- 明确托盘、单实例、自启的实现方式，更新类能力记录为待办，见 `spec.md`。

## P7.1 依赖与配置

### [x] 任务 1：插件依赖

- 文件：`Nas.Desktop/src-tauri/Cargo.toml`
- `tauri` 增加 `tray-icon` 特性；引入 `tauri-plugin-single-instance`、`tauri-plugin-autostart`。

### [x] 任务 2：托盘与单实例

- 文件：`Nas.Desktop/src-tauri/src/lib.rs`
- 单实例插件优先注册；托盘菜单「显示主界面」「退出」，左键点击恢复窗口。

### [x] 任务 3：开机自启

- 文件：`src-tauri/src/commands.rs`、`lib.rs`、`src/api/index.js`、`src/views/SettingsView.vue`
- 新增 `autostart_get` / `autostart_set`，配置页增加开关。

## [x] 任务 4：构建验证与文档

- `cargo build`、`cargo test --lib`（17 通过）、`npm run build` 通过。
- 托盘创建未导致启动失败；二次启动进程立即退出，首个实例保持运行。
- 自动更新、安装包签名记录为待办。

## 完成标准

- [x] 托盘显示/退出可用。
- [x] 单实例生效。
- [x] 开机自启开关可读写。
- [x] 构建与单元测试通过。
