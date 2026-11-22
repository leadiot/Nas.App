# P6 图片与音视频查看迁移规格说明

## 目标

将旧版 `Nas.Net/Image`、`Nas.Net/Audio`、`Nas.Net/Video` 的本地媒体浏览与播放能力迁移到 `Nas.Desktop`（Tauri 2 + Vue 3），媒体渲染优先使用 WebView 原生 HTML5 能力。

## 范围

- 包含：本地目录浏览、图片查看、音频播放、视频播放、菜单与 API 接入、Tauri 资源协议配置。
- 不包含：远端 NAS 在线播放、图片编辑/另存/翻转、音频封面与歌词、定时关闭、播放器内核替换（libmpv）。

## 方案

### 文件浏览

复用现有 `local_list` 命令（返回目录路径、上级路径、目录与文件条目），页面内实现路径输入、上级、刷新与文件夹导航。仅展示受支持扩展名的媒体文件，文件夹始终展示。

### 媒体渲染

- 图片：`<img>` 展示，支持滚轮缩放、拖拽平移、旋转 90 度、复位、上一张/下一张、全屏。
- 音频：`<audio controls>` 播放，页面展示当前文件与同目录播放列表，支持循环开关。
- 视频：`<video controls>` 播放，页面展示当前文件与同目录播放列表。
- 本地文件通过 `convertFileSrc` 转为资源 URL，需在 `tauri.conf.json` 启用 `app.security.assetProtocol`。

### 支持格式

| 类型 | 扩展名 |
| --- | --- |
| 图片 | jpg、jpeg、png、bmp、gif、tiff、webp、svg、avif |
| 音频 | mp3、wav、ogg、m4a、aac、flac |
| 视频 | mp4、webm、ogv、mov、mkv、avi、wmv、flv |

WebView 实际可解码的格式取决于系统编解码能力；无法解码时由浏览器原生错误提示，不额外引入播放内核。

## 前端

- 新增共享组件 `src/components/MediaView.vue`，通过 `kind` 区分 image / audio / video。
- 新增三个页面壳：`src/views/ImageView.vue`、`src/views/AudioView.vue`、`src/views/VideoView.vue`。
- `src/menu.js`「工具」分组增加「图片查看」「音频播放」「视频播放」。
- 不新增 Rust 命令，复用 `local_home`、`local_list`。

## 配置

`src-tauri/tauri.conf.json`：

```json
"security": {
  "csp": null,
  "assetProtocol": {
    "enable": true,
    "scope": ["**"]
  }
}
```

## 验收

- `cargo build`、`cargo test --lib`、`npm run build` 通过。
- 应用可启动，本地目录可浏览，图片可查看与缩放旋转，音频/视频可选择并播放。
- 中文界面，无 emoji。
- 未修改 `Nas.Wpf` / `Nas.Net`。
