# P6 图片与音视频查看实施任务

## [x] 任务 0：规格

- 明确复用本地目录浏览与 HTML5 播放方案，见 `spec.md`。

## P6.6 媒体浏览

### [x] 任务 1：资源协议配置

- 文件：`Nas.Desktop/src-tauri/tauri.conf.json`、`Cargo.toml`
- 启用 `app.security.assetProtocol` 并添加 tauri `protocol-asset` 特性，供 `convertFileSrc` 读取本地媒体。

### [x] 任务 2：共享媒体组件

- 文件：`Nas.Desktop/src/components/MediaView.vue`
- 目录浏览：路径输入、上级、刷新、文件夹导航、按扩展名过滤。
- 图片：缩放、平移、旋转、复位、上一张/下一张、全屏。
- 音频/视频：HTML5 播放器、当前文件、同目录播放列表、音频循环。

### [x] 任务 3：页面与菜单

- 文件：`src/views/ImageView.vue`、`AudioView.vue`、`VideoView.vue`、`src/menu.js`
- 「工具」分组增加三个入口。

## [x] 任务 4：构建验证

- `cargo build`、`cargo test --lib`（17 通过）、`npm run build` 通过。
- 应用启动 6 秒未崩溃，资源协议配置生效。
- 确认未修改 `Nas.Wpf` / `Nas.Net`。

## 完成标准

- [x] 本地图片可查看与缩放旋转。
- [x] 本地音频、视频可选择并播放（受系统编解码能力限制）。
- [x] 构建与单元测试通过。
