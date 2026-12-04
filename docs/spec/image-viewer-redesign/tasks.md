# 图片查看器改版任务清单

## T1 新增图标
- [ ] 在 `src/components/AppIcon.vue` 的 `ICONS` map 中新增 `zoom-in`、`zoom-out`、`wallpaper` 三个 Material 路径。
- [ ] 确认已有 `arrow-back`、`chevron-right`、`rotate`、`fullscreen`、`fullscreen-exit` 可用。

## T2 补齐 i18n
- [ ] `src/i18n/messages/tools/zh-CN.js`：新增 `rotateLeft`、`rotateRight`、`setWallpaper`、`setWallpaperSuccess`、`setWallpaperFailed`。
- [ ] `src/i18n/messages/tools/zh-TW.js`：同上，繁体文案。
- [ ] `src/i18n/messages/tools/en.js`：同上，英文文案。

## T3 重写 ImageViewerView.vue
- [ ] 脚本：`defineEmits` 加 `close`；`toItem` / `pageImages` 透传 `id`/`resId`/`path`/`local`。
- [ ] 新增 `toolbarVisible`、`handleBack`、`toggleToolbar`、`rotateLeft`、`rotateRight`、`zoomPercent`、`setWallpaper`。
- [ ] `onKeydown` 加 Esc → `handleBack`；viewport 点击（拖拽守卫）切换底栏。
- [ ] 模板：顶栏 / 中区（侧箭头 + 视口）/ 底栏（胶囊分组按钮 + 分隔线 + 过渡）。
- [ ] 样式：暗色全屏布局，`.image-player` 相对定位，底栏绝对定位居中，过渡动画。
- [ ] 壁纸按钮 `v-if="!isMobile"`。

## T4 Rust 命令
- [ ] `src-tauri/src/commands/remote.rs`：新增 `set_wallpaper`（`#[cfg(desktop)]`）+ Windows 版与非 Windows 版 `set_system_wallpaper`。
- [ ] `src-tauri/src/lib.rs`：invoke_handler 注册 `#[cfg(desktop)] commands::set_wallpaper,`。

## T5 调用方接入
- [ ] `src/components/FilePreviewOverlay.vue`：加 `@close`，图片时隐藏外层 `.viewer-head`。
- [ ] `src/views/desktop/doc/DocLibraryView.vue`：加 `@close="onPlayerClose"`，图片时隐藏外层 head。
- [ ] `src/views/mobile/remote/RemoteSpaceView.vue`：加 `@close="closeViewer"`，图片时隐藏 `.mr-viewer-head`。

## T6 验证
- [ ] `npm.cmd run build` 退出码 0。
- [ ] `cargo check`（src-tauri）编译通过无新增告警。
- [ ] 手工回归：布局、返回、点击切换底栏、缩放 / 旋转 / 全屏、设为壁纸、移动端无壁纸按钮。
