import { reactive, readonly } from "vue";

// 同步文件页点击文件后写入，移动端四类独立查看器读取。
// 与 folderFiles / logFilter 同放 common，避免移动端页面互相直接依赖；
// token 用于 KeepAlive 缓存下区分「打开了另一个文件」与「切回同一个文件」。

// mediaKind → 移动端查看器页面键；统一在 pageKeys.js 声明，此处保留导出兼容调用方。
export { VIEWER_PAGE_KEYS, VIEWER_KEYS } from "@/pageKeys";

const state = reactive({
  kind: "",
  path: "",
  name: "",
  // 远端文本查看器用：经 Rust 代理按 resId 取内容（WebView 直连有鉴权问题），本地文本为空
  resId: "",
  // 私密文件读取短票，仅内存透传
  ticket: "",
  // 文本查看器用：本地文件可编辑保存，远端文件只读（不依赖 path 是否为空）
  local: false,
  // 图片/音频共用：当前目录下同类文件列表与点击项索引（对齐原生按 resId 反查位置）
  entries: [],
  index: 0,
  token: 0,
});

// 查看器只读：所有写入统一走本文件的 openFilePreview / setPreviewIndex / removePreviewEntry
export const previewFile = readonly(state);

/** 打开预览：唯一的写入入口，调用方只提供目标文件与同目录列表。 */
export function openFilePreview(file, entries = []) {
  state.kind = file?.kind ?? "";
  state.path = file?.path ?? "";
  state.name = file?.name ?? "";
  state.resId = file?.resId ? String(file.resId) : "";
  state.ticket = file?.ticket ? String(file.ticket) : "";
  state.local = Boolean(file?.local);
  // 未传同目录列表但有可预览地址时（如首页/搜索单文件打开），保留目标行完整字段供信息侧栏展示。
  const list = Array.isArray(entries) ? entries.map((item) => ({ ...item })) : [];
  state.entries = list.length ? list : state.path ? [{ ...file }] : [];
  state.index = Math.max(
    0,
    state.entries.findIndex((item) => item.path === state.path),
  );
  state.token += 1;
}

/** 查看器激活时取一次快照，避免 KeepAlive 失活期间被其它查看器改写。 */
export function previewRequest() {
  return {
    kind: state.kind,
    path: state.path,
    name: state.name,
    resId: state.resId,
    ticket: state.ticket,
    local: state.local,
    entries: state.entries.map((item) => ({ ...item })),
    index: state.index,
    token: state.token,
  };
}

/** 图片查看器翻页后回写当前序号。 */
export function setPreviewIndex(at) {
  if (!state.entries.length) {
    state.index = 0;
    return;
  }
  state.index = Math.max(0, Math.min(Number(at) || 0, state.entries.length - 1));
}

/** 图片查看器删除本地文件后从列表移除并顺延；返回是否还有剩余项。 */
export function removePreviewEntry(at) {
  if (!state.entries.length) {
    return false;
  }
  const index = Math.max(0, Math.min(Number(at) || 0, state.entries.length - 1));
  state.entries.splice(index, 1);
  if (!state.entries.length) {
    state.index = 0;
    state.path = "";
    state.name = "";
    return false;
  }
  const next = Math.min(index, state.entries.length - 1);
  state.index = next;
  state.path = state.entries[next].path;
  state.name = state.entries[next].name;
  return true;
}
