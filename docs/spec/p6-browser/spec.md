# P6 内嵌浏览器规格说明

## 目标

为 `Nas.Desktop` 增加浏览器入口：输入网址后在应用进程内打开独立浏览窗口，便于访问 NAS 管理页面或其他站点。

## 范围

- 包含：网址输入与校验、独立浏览窗口、最近访问记录、菜单入口。
- 不包含：多标签页、书签同步、下载管理、广告拦截、浏览器内核替换。

## 方案

### 后端

新增 Tauri 命令 `browser_open(url)`：

- 仅接受 `http` / `https`，缺少协议时自动补 `https://`。
- 已存在标签为 `browser` 的窗口时复用并导航，否则创建 1100×760 的独立窗口。
- 使用 `WebviewWindowBuilder` + `WebviewUrl::External`，由系统 WebView 渲染。

### 前端

- 新增 `src/views/BrowserView.vue`：
  - 地址栏输入，回车或点击「打开」调用 `browser_open`。
  - 最近访问记录保存在 `localStorage`（最多 20 条，去重、最新在前），支持单条删除与清空。
  - 错误提示（空地址、非法协议、窗口创建失败）。
- `src/menu.js`「工具」分组增加「浏览器」。
- `src/api/index.js` 增加 `browserOpen` 封装。

## 验收

- `cargo build`、`cargo test --lib`、`npm run build` 通过。
- 输入合法网址可打开浏览窗口，再次输入会复用窗口。
- 非法协议与空输入有中文提示。
- 最近访问记录可保留、删除、清空。
- 中文界面，无 emoji；未修改 `Nas.Wpf` / `Nas.Net`。
