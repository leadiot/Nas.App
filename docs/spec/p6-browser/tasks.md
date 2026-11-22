# P6 内嵌浏览器实施任务

## [x] 任务 0：规格

- 明确独立浏览窗口与网址校验方案，见 `spec.md`。

## P6.7 浏览器

### [x] 任务 1：后端命令

- 文件：`Nas.Desktop/src-tauri/src/commands.rs`、`lib.rs`
- 新增 `browser_open(url)`：校验 http/https、复用 `browser` 窗口或新建窗口。
- 新增地址规范化单元测试。

### [x] 任务 2：前端页面

- 文件：`Nas.Desktop/src/views/BrowserView.vue`、`src/api/index.js`、`src/menu.js`
- 地址栏、最近访问记录、错误提示、菜单入口。

## [x] 任务 3：构建验证

- `cargo build`、`cargo test --lib`（18 通过）、`npm run build` 通过。
- 应用启动 6 秒未崩溃，确认未修改 `Nas.Wpf` / `Nas.Net`。

## 完成标准

- [x] 合法网址可打开并复用浏览窗口。
- [x] 非法输入有中文提示。
- [x] 构建与单元测试通过。
