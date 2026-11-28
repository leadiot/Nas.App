import { reactive } from "vue";

// 同步文件页点击文件后写入，移动端四类独立查看器读取。
// 与 folderFiles / logFilter 同放 common，避免移动端页面互相直接依赖；
// token 用于 KeepAlive 缓存下区分「打开了另一个文件」与「切回同一个文件」。

// mediaKind → 移动端查看器页面键；查看器各自作为独立二级页压栈，不再经过分发壳。
export const VIEWER_PAGE_KEYS = Object.freeze({
  image: "imageViewer",
  text: "textViewer",
  audio: "audioPlayer",
  video: "videoPlayer",
});

// 供导航层识别「查看器」二级页（沉浸布局 / 返回行为）。
export const VIEWER_KEYS = new Set(Object.values(VIEWER_PAGE_KEYS));
export const previewFile = reactive({
  kind: "",
  path: "",
  name: "",
  // 远端文本用 Rust 代理取回内容，直接交给文本查看器，避免 WebView 直连的鉴权问题
  content: "",
  // 文本查看器用：本地文件可编辑保存，远端文件只读（不依赖 path 是否为空）
  local: false,
  // 图片/音频共用：当前目录下同类文件列表与点击项索引（对齐原生按 resId 反查位置）
  entries: [],
  index: 0,
  token: 0,
});

export function openFilePreview(file, entries = []) {
  previewFile.kind = file?.kind ?? "";
  previewFile.path = file?.path ?? "";
  previewFile.name = file?.name ?? "";
  previewFile.content = file?.content ?? "";
  previewFile.local = Boolean(file?.local);
  previewFile.entries = Array.isArray(entries) ? entries.map((item) => ({ ...item })) : [];
  previewFile.index = Math.max(
    0,
    previewFile.entries.findIndex((item) => item.path === previewFile.path),
  );
  previewFile.token += 1;
}
