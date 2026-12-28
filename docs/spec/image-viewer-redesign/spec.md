# 图片查看器界面改版 + 设为壁纸 规格说明

## 背景

桌面端 `ImageViewerView.vue`（`src/views/desktop/viewer/ImageViewerView.vue`）当前为「顶栏 + 单图区」结构，所有操作按钮挤在顶部。用户提供参考图（`d:\MyDoc\Desktop\QQ_1796363976086.png`，类 Windows 照片的暗色全屏查看器），要求按该布局重做，并新增「设为壁纸」能力。

`ImageViewerView.vue` 目前被三处复用（均由调用方传入 `images` / `defaultIndex`）：桌面弹层 `FilePreviewOverlay.vue`、桌面文档库 `DocLibraryView.vue`、移动端 `RemoteSpaceView.vue`（以 `images` prop 嵌入）。原「桌面独立页签（`desktopNav.js`，无 `images` prop，从全局 `previewFile` 取数据）」用法已随图片预览统一为弹层而移除；移动端另有独立的查看器页面 `src/views/mobile/viewer/ImageViewerView.vue`（不在本次范围）。

## 目标

1. 图片查看器改为三段式暗色全屏布局：顶栏（返回 / 文件名 / 索引）、中区（上一张 / 图片 / 下一张）、底栏（缩放 / 全屏 / 左右旋转 / 设为壁纸，分组带分隔线）。
2. 点击图片切换底栏显示 / 隐藏。
3. 新增「设为壁纸」：远端文件下载到临时目录后设置 Windows 桌面壁纸；本地文件直接用路径设置。

## 范围

- 包含：`ImageViewerView.vue` 模板/脚本/样式重写；新增图标；i18n 补齐；Rust `set_wallpaper` 命令与注册；三处调用方接入 `@close` 并隐藏冗余的外层头部。
- 不包含：移动端独立页签查看器改版；macOS/Linux 壁纸实现（返回「不支持」提示）；图片裁剪/滤镜等编辑能力。

## 参考图布局结论

- 顶栏：左 `← 返回`，中左文件名，右 `当前索引 / 总数`。
- 中区：左边缘 `‹` 上一张、居中图片、右边缘 `›` 下一张（垂直居中）。
- 底栏（居中胶囊）：`缩小` · `缩放百分比` · `放大` · `全屏` · `|` · `左旋转` · `右旋转` · `|` · `设为壁纸`。
- 点击图片：仅切换底栏可见性（顶栏常驻）。

## 方案

### 1. 图标 — `src/components/ScIcon.vue`

向 `ICONS` map 新增 3 个 Material 路径：`zoom-in`、`zoom-out`、`wallpaper`。

复用已有图标，左向通过 CSS `transform: scaleX(-1)` 镜像，避免重复路径数据：
- 上一张：`chevron-right` 镜像
- 左旋转：`rotate` 镜像
- 右旋转：`rotate`
- 返回：`arrow-back`
- 全屏 / 退出全屏：`fullscreen` / `fullscreen-exit`

### 2. i18n — `src/i18n/messages/tools/{zh-CN,zh-TW,en}.js`

在 `tools.media.*` 块末尾新增（`common.back`、`tools.media.fullscreen`/`exitFullscreen`/`zoomOut`/`zoomIn`/`reset` 已存在，不重复加）：

| key | zh-CN | zh-TW | en |
| --- | --- | --- | --- |
| `tools.media.rotateLeft` | 左旋转 | 左旋轉 | Rotate left |
| `tools.media.rotateRight` | 右旋转 | 右旋轉 | Rotate right |
| `tools.media.setWallpaper` | 设为壁纸 | 設為桌布 | Set as wallpaper |
| `tools.media.setWallpaperSuccess` | 已设为壁纸 | 已設為桌布 | Wallpaper set |
| `tools.media.setWallpaperFailed` | 设置壁纸失败 | 設定桌布失敗 | Failed to set wallpaper |

### 3. 组件重写 — `src/views/desktop/viewer/ImageViewerView.vue`

#### 脚本

- `defineEmits` 增加 `close`（原有 `change` 保留）。
- `toItem(raw)` 返回对象增加 `id`、`resId`、`path`、`local` 字段（原值被丢弃，壁纸需要透传）。
- `sourceImages` 直接取 `props.images`（页签模式 `pageImages` / `previewFile` 已移除）。
- 新增 `toolbarVisible = ref(true)`。
- `handleClose()` → `emit('close')`；侧栏联动跳转通过 `jumpTo()` 先 `emit('close')` 再 `goTo()`。
- `toggleToolbar()`：切换 `toolbarVisible`。
- 点击切换底栏：在 viewport 的 `pointerdown` 记录起点，`pointermove` 位移 > 5px 标记为拖拽，`pointerup` 时若非拖拽则 `toggleToolbar()`（不依赖 `@click`，避免拖拽后误触发）。
- `rotateLeft()`（rotation −90）、`rotateRight()`（rotation +90），替换原有单一 `rotate`。
- `zoomPercent` computed：`Math.round(scale * 100) + '%'`；点击百分比复位到 100%（调 `resetTransform`）。
- `setWallpaper()`：`current.local` 为真 → `setWallpaperFromPath(current.path, current.name)`；否则取 `current.id || current.resId` → `setWallpaper(id, name)`；成功 `toastSuccess`，失败 `toastError(errorText(e))`。
- `onKeydown` 增加 `Escape` → `handleClose()`（与外层 Esc 监听互补，幂等）。
- 壁纸按钮在移动端隐藏：`v-if="!isMobile"`（`@/platform` 导出 `isMobile`），因移动端不注册 `set_wallpaper` 命令。
- `defineExpose` 保持 `{ step, resetTransform }` 不变。

#### 模板

```
.image-player (flex column, position relative, dark bg)
  .ip-top          ← 返回 | 文件名 | index/total
  .ip-stage        (flex:1, relative)
    button.ip-nav-prev   ‹
    .ip-viewport         图片（pointer 事件 + 点击切换底栏）
    button.ip-nav-next   ›
  transition → .ip-bottom (v-show="toolbarVisible")
    .ip-toolbar (居中胶囊)
      zoom-out | zoomPercent | zoom-in | fullscreen | sep | rotate-left | rotate-right | sep | wallpaper
```

无图片时仍渲染 `<MediaView kind="image" />`（保持原行为）。

#### 样式

- `.image-player`：`height:100%`、`background:#111418`、`color:#fff`、`position:relative`、`overflow:hidden`；`.fullscreen` 时 `position:fixed; inset:0; z-index:60`。
- `.ip-top`：高 52px，半透明深色背景；返回按钮为图标 + 文案；文件名 flex:1 省略号；计数器右侧。
- `.ip-stage` flex:1 居中；`.ip-viewport` 绝对定位填满，`cursor:grab`，图片 `object-fit:contain`。
- `.ip-nav`：圆形半透明按钮，垂直居中贴左右边缘；disabled 半透明。
- `.ip-bottom`：绝对定位底部居中，`pointer-events:none`；内部 `.ip-toolbar` 胶囊 `pointer-events:auto`、毛玻璃背景；分隔线 `.ip-sep` 为 1px 竖线。
- 底栏显隐用 `<transition name="ip-fade">`，opacity + translateY 过渡。

### 4. Rust 命令 — `src-tauri/src/commands/remote.rs`

`windows` crate v0.62 已在 `Cargo.toml` 启用 `Win32_UI_WindowsAndMessaging` 特性（见 `startup.rs` 已有 `MessageBoxW` 用法），无需新增依赖。复用同文件已有的 `save_remote_file`、`temp_name`、`require_terminal`、`parse_i64`。

```rust
#[cfg(desktop)]
#[tauri::command]
pub async fn set_wallpaper(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    path: String,
) -> AppResult<()> {
    let target = if !path.trim().is_empty() {
        let p = std::path::PathBuf::from(path.trim());
        if !p.exists() {
            return Err(AppError::Api("文件不存在".to_string()));
        }
        p
    } else {
        let info = require_terminal(state.inner())?;
        let id = id.trim();
        parse_i64(id, "文件编号")?;
        let dir = std::env::temp_dir().join("nas-wallpaper");
        tokio::fs::create_dir_all(&dir).await
            .map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
        let target = dir.join(format!("{id}-{}", temp_name(&name)));
        let cached = tokio::fs::metadata(&target).await
            .map(|m| m.len() > 0).unwrap_or(false);
        if !cached {
            save_remote_file(state.inner(), &info, id, &target).await?;
        }
        target
    };
    set_system_wallpaper(&target)
}

#[cfg(target_os = "windows")]
fn set_system_wallpaper(path: &std::path::Path) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };
    let wide: Vec<u16> = std::ffi::OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|e| AppError::Api(format!("设置壁纸失败：{e}")))
}

#[cfg(all(desktop, not(target_os = "windows")))]
fn set_system_wallpaper(_path: &std::path::Path) -> AppResult<()> {
    Err(AppError::Api("当前系统暂不支持设置壁纸".to_string()))
}
```

### 5. 注册命令 — `src-tauri/src/lib.rs`

在 `invoke_handler` 的 `commands::remote_open`（约 215 行）旁新增：

```rust
#[cfg(desktop)]
commands::set_wallpaper,
```

### 6. 调用方接入

- `src/components/FilePreviewOverlay.vue`：`<ImageViewerView>` 增加 `@close="emit('close')"`；`.viewer-head` 外层用 `v-if="viewer.kind !== 'image'"` 整体隐藏（图片已有内置顶栏与返回，避免重复）。
- `src/views/desktop/doc/DocLibraryView.vue`：`<ImageViewerView>` 增加 `@close="onPlayerClose"`；`.viewer-head` 用 `v-if="viewerState.kind !== 'image'"` 隐藏。
- `src/views/mobile/remote/RemoteSpaceView.vue`：`<ImageViewerView>` 增加 `@close="closeViewer"`；`.mr-viewer-head` 用 `v-if="viewer.kind !== 'image'"` 隐藏（查看器内置返回会触发 `closeViewer`）。

`useFilePreview.js` 的 `viewerImages`（已在前期会话改好）已透传 `id`/`resId`/`local`；`DocLibraryView.vue` 的 `viewerImages`（已改好）已带 `id`。本次不再改动这两处。

## 验收 / 验证

1. 前端：`npm.cmd run build`（cwd `d:\workspace\Git\Nas.App`）退出码 0（大 chunk 警告为既有、可忽略）。
2. 后端：`cargo check`（cwd `d:\workspace\Git\Nas.App\src-tauri`）编译通过、无新增告警。
3. 手工（`npm run tauri dev`）：
   - 桌面远端 / 文档库 / 本地双击图片 → 新布局顶栏、侧箭头、底栏正确显示。
   - 顶栏返回 / Esc → 关闭弹层；信息侧栏跳转地点 / 人像 / 目录 → 先关闭弹层再进目标页。
   - 点击图片 → 底栏隐藏；再点 → 显示；拖拽平移不误触发。
   - 缩放百分比随缩放更新；点击百分比复位 100%。
   - 左 / 右旋转生效且切换图片复位。
   - 全屏切换正常。
   - 设为壁纸（远端 + 本地）→ Windows 桌面壁纸变更，成功 toast；移动端不显示该按钮。
   - i18n 三套文案无缺失 key 报错。
4. 不引入未使用变量；保持 `<style scoped>` 与 `:root` 变量优先（暗色背景为既有 `#1f2430` 系列，属查看器专属可接受）。
