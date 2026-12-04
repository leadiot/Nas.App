---
name: wire-file-preview
description: 为文件浏览页接入复用的预览弹层（useFilePreview + FilePreviewOverlay）。当用户要求给某个页面添加或同步图片/音频/视频/文本预览、双击打开预览、或复用预览逻辑时使用。不适用于移动端页面导航式查看器。
---

# 接入文件预览弹层

把「图片 / 音频 / 视频 / 文本」预览弹层接入一个文件浏览页，全部走已有的复用层，避免在页面内联重复代码。

## 0. 确认复用层存在

- 逻辑层：`src/composables/useFilePreview.js`
- 展示层：`src/components/FilePreviewOverlay.vue`

两者都存在再继续；若任一缺失，先按末尾「复用层契约」补齐（通常本仓库已具备，无需新建）。

## 1. 判断页面类型，选定 options

| 页面类型 | 典型页面 | 行标识 | 取址 / 文本 | 类型判定 | 不支持类型兜底 |
|---|---|---|---|---|---|
| 远端空间（行带 `id`） | PublicView / DeviceView / SecretView | `row.id` | `remoteMediaUrl(row.id)` / `remoteText(row.id)` | `mediaKind(row.name)` | 弹「用系统打开」对话框 → `remoteOpen` |
| 本地 / 历史 / 搜索（行可能带 `resType`/`resId` 或本地 `realPath`） | HomeView / SearchView | 默认 `rowEntryKey` | 用默认 `defaultResolveUrl` / `defaultLoadText` | 默认 `normalizeKind` | `openHomeFile(row, folders)` |

行为必须与该页面既有实现一致，做最小 diff，不要顺手改无关逻辑。

## 2. 脚本改动

### 导入
```js
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import { useFilePreview } from "@/composables/useFilePreview";
```
按 options 需要再导入：`remoteMediaUrl` / `remoteText` / `remoteOpen`（`@/api`）、`mediaKind`（`@/utils/media`）、`errorText`（`@/utils/format`）、`normalizeKind` / `recordAccess` / `openHomeFile`（`@/views/common/openFile`）。

**删除**页面里旧的内联实现：`mediaUrls` / `viewer` / `opening` / `textContent` / `textName` / `textLoading` 状态，以及 `ensureUrl` / `viewerImages` / `viewerSrc` / `loadText` / `openMedia` / `closeViewer` 函数，还有 4 个 viewer 子组件的导入。

### 调用 composable（远端空间示例）
```js
const {
  viewer, viewerImages, viewerSrc,
  textContent, textName, textLoading,
  openMedia, closeViewer,
} = useFilePreview({
  rowKey: (row) => row.id,
  resolveUrl: async (row) => remoteMediaUrl(row.id),
  loadTextContent: async (row) => remoteText(row.id),
  kindOf: (row) => mediaKind(row.name),
  getSiblings: (row, kind) =>
    items.value.filter((item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind),
  onError: (message) => { error.value = message; },
});
```

本地 / 历史 / 搜索页只用默认值，注入差异点即可：
```js
} = useFilePreview({
  getSiblings: (row, kind) => recent.value.filter((item) => normalizeKind(item.kind, item.name) === kind),
  onOpened: async (row) => { await recordAccess(row); },
  onError: (message) => { error.value = message; },
});
```

### 双击处理器
```js
async function onRowDblclick(row) {
  if (row.type === FILE_TYPE.DIR) { enter(row); return; }
  const opened = await openMedia(row);
  if (!opened) { /* 页面自己的兜底：unknown 对话框 或 openHomeFile */ }
}
```
把模板里 `@row-dblclick` 指向它。

### ⚠️ Esc 监听去重
composable 内部在 `onMounted` / `onBeforeUnmount` 自己注册了 Esc → `closeViewer`。调用方必须删掉自己的 `onKeydown` Esc 分支及其 `addEventListener` / `removeEventListener`，否则会重复触发。

例外：SearchView 还有 ↑↓ / Enter 的结果导航，保留那个 `onKeydown`，只删掉其中的 Esc 分支。

## 3. 模板改动

把内联的 `<div v-if="viewer" class="viewer-mask">…</div>` 整块替换为：
```html
<FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-src="viewerSrc"
  :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer" />
```

SecretView 等带锁定态的页面，把 overlay 与兜底对话框放进已解锁的 `v-else` 模板块内。

## 4. 样式改动

删除页面 `<style scoped>` 里的 `.viewer-mask` / `.viewer-box` / `.viewer-head` / `.viewer-title` / `.viewer-player` / `.text-stage` / `.viewer-loading` 规则——它们已迁入 `FilePreviewOverlay.vue`。对话框（`.dialog-mask` / `.dialog`）是全局样式，不要删。

## 5. 验证

运行 `npm.cmd run build`（Windows PowerShell 5 下 `.ps1` 被禁用，必须用 `npm.cmd`），退出码 0 即通过。大 chunk 警告是既有项，可忽略。

然后 grep 确认：`src/views/desktop` 下除 `FilePreviewOverlay.vue` 外，不应再有 `viewer-mask` / `mediaUrls` 内联定义。

## 复用层契约（缺失时补齐）

`useFilePreview(options)` 返回：
`{ viewer, viewerImages, viewerSrc, textContent, textName, textLoading, openMedia, closeViewer }`
- `openMedia(row)` 返回 `Promise<boolean>`：`true` 已在弹层打开，`false` 不支持的类型（调用方决定兜底）。
- options（均可选）：`getSiblings`、`rowKey`、`resolveUrl`、`loadTextContent`、`kindOf`、`onOpened`、`onError`。默认值见 `useFilePreview.js` 顶部导出的 `defaultResolveUrl` / `defaultLoadText` / `rowEntryKey` / `isRemoteRow`。

`FilePreviewOverlay.vue` props：`viewer` / `viewerImages` / `viewerSrc` / `textContent` / `textName` / `textLoading`；emit `close`。模板与样式与原 PublicView 的 `viewer-mask` 块逐字一致。
