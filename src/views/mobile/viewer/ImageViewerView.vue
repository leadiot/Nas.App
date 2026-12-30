<!--
 * 移动端图片浏览器：对齐 Nas.Android ImageViewerActivity 的交互——
 * 满屏黑底、按系统配置选择上下（默认）或左右滑动翻页、顶部文件名与「n / total」、底部上一张/下一张/旋转/分享/更多（照片信息、删除），
 * 单击切换上下工具栏，双击与捏合缩放、放大后拖拽平移；加载中给出转圈、文件名与序号提示。
 * 同目录图片列表由 common/filePreview 单例提供，返回后列表页由 KeepAlive 保留目录层级。
-->
<script setup>
import ScActionSheet from "@/components/ScActionSheet.vue";
import ScButton from "@/components/ScButton.vue";
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { localDelete, remoteDelete, systemShareFile } from "@/api";
import { shareFileViaSystem, shareLinkViaSystem } from "@/composables/useFileShare";
import { showToast, toastError } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { preferences } from "@/preferences";
import { errorText } from "@/utils/format";
import { previewFile, removePreviewEntry, setPreviewIndex } from "@/views/common/filePreview";
import FileMetaDialog from "@/views/mobile/file/FileMetaDialog.vue";
import PhotoInfoSidebar from "@/views/mobile/viewer/PhotoInfoSidebar.vue";
import { requestLocationFilter, requestPersonGroup } from "@/composables/usePhotoLibrary";

const MAX_SCALE = 8;

/** 视觉宽高在 90°/270° 时互换，返回让旋转后的图片完整落入视口所需的相对 scale（≤1）。 */
function fitScaleFor(box, view, degrees) {
  const bw = box.w;
  const bh = box.h;
  const vw = view.w;
  const vh = view.h;
  if (!bw || !bh || !vw || !vh) {
    return 1;
  }
  const rotated = Math.abs(Math.round(degrees / 90)) % 2 === 1;
  const w = rotated ? bh : bw;
  const h = rotated ? bw : bh;
  return Math.min(vw / w, vh / h, 1);
}
const SWIPE_THRESHOLD = 56;
const DOUBLE_TAP_MS = 300;
const SWIPE_ANIM_MS = 240;

const stage = ref(null);
// 加载提示延迟显示：翻页时图片常命中缓存，立即闪一行文字反而像卡顿；
// 180ms 后才出提示，重试时立即显示。
const showLoading = ref(false);
let loadingTimer = null;
const failed = ref(false);
// 点击重试时给图片地址追加时间戳，强制 WebView 重新请求（不改动当前路径本身）。
const reloadToken = ref(0);
const barsVisible = ref(true);
const confirmOpen = ref(false);
const busy = ref(false);

// 原生按 resId 在目录列表里反查当前位置；这里用打开时算好的 index。
const images = computed(() => {
  if (previewFile.entries?.length) {
    return previewFile.entries;
  }
  return previewFile.path ? [{ path: previewFile.path, name: previewFile.name }] : [];
});
const total = computed(() => images.value.length);
const index = ref(clampedIndex());
const current = computed(() => images.value[index.value] ?? null);
const indexText = computed(() => `${index.value + 1} / ${total.value}`);

function clampedIndex() {
  const at = Math.max(0, previewFile.index || 0);
  return Math.min(at, Math.max(images.value.length - 1, 0));
}

// 远端预览地址是 http(s) 直链，可直接交给 <img> 加载。
function isRemotePath(path) {
  const value = String(path ?? "");
  return /^https?:\/\//i.test(value) || /^\/?(?:Api\/)?NasFile\/(?:Vf|Df)\/\d+/i.test(value);
}

const isRemote = computed(() => isRemotePath(current.value?.path));

// 服务端删除是统一软删除接口（DELETE /Api/NasResFile?ids=...），只需 resId、不按空间分路由。
// 相册等没有 resId 的远端条目仍不显示删除按钮。
const canDeleteRemote = computed(() => {
  const item = current.value;
  return Boolean(item && !item.local && item.resId);
});
const canDelete = computed(() => canDeleteRemote.value || Boolean(current.value && !isRemote.value && current.value.path));

// 远端带 resId 的图片可走统一分享链路（链接 / 文件本体）；其余走系统文件分享或 Web Share 降级。
const canShareRemote = computed(() => Boolean(current.value && !current.value.local && current.value.resId));
const metaResId = computed(() => (canShareRemote.value ? String(current.value.resId) : ""));
const infoSidebarOpen = ref(false);
const remarkDialogOpen = ref(false);
const remarkVersion = ref(0);
const moreItems = computed(() => [
  ...(metaResId.value ? [{ key: "info", labelKey: "photo.action.info" }] : []),
  ...(canDelete.value
    ? [
        ...(metaResId.value ? [{ key: "more-divider", divider: true }] : []),
        { key: "delete", labelKey: "common.action.delete", danger: true, disabled: busy.value },
      ]
    : []),
]);

function onMoreSelect(key) {
  if (key === "info") {
    infoSidebarOpen.value = !infoSidebarOpen.value;
  } else if (key === "delete") {
    confirmOpen.value = true;
  }
}
const shareItems = [
  { key: "link", labelKey: "share.action.shareLink", hintKey: "share.hint.shareLinkDesc", icon: "link" },
  { key: "file", labelKey: "share.action.shareFile", hintKey: "share.hint.shareFileDesc", icon: "download" },
];
const shareOpen = ref(false);
const shareBusy = ref(false);

// http(s)/data/blob/file 直接交给 WebView；本地路径转 Tauri asset 协议。
function resolveSrc(path) {
  if (!path) {
    return "";
  }
  if (/^(https?:|data:|blob:|file:)/i.test(path)) {
    if (reloadToken.value && /^https?:\/\//i.test(path)) {
      const joiner = path.includes("?") ? "&" : "?";
      return `${path}${joiner}_reload=${reloadToken.value}`;
    }
    return path;
  }
  if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
    return path;
  }
  try {
    return convertFileSrc(path);
  } catch {
    return path;
  }
}

const src = computed(() => resolveSrc(current.value?.path));

// 预加载相邻图片：翻页动画滑入前先让 WebView 填充缓存，避免滑进来一张空白/转圈。
const preloaded = new Set();
function preloadNeighbor(at) {
  const item = images.value[at];
  const url = resolveSrc(item?.path);
  if (!url || preloaded.has(url)) {
    return;
  }
  preloaded.add(url);
  const img = new Image();
  img.src = url;
}
function preloadNeighbors() {
  preloadNeighbor(index.value - 1);
  preloadNeighbor(index.value + 1);
}
watch(index, preloadNeighbors, { immediate: true });

function setLoading(value, immediate = false) {
  if (loadingTimer) {
    clearTimeout(loadingTimer);
    loadingTimer = null;
  }
  if (!value) {
    showLoading.value = false;
    return;
  }
  // 重试时已经立即显示了，src 变化触发的 watch 不要再重启定时器造成空档。
  if (immediate || showLoading.value) {
    showLoading.value = true;
    return;
  }
  loadingTimer = setTimeout(() => {
    showLoading.value = true;
    loadingTimer = null;
  }, 180);
}

function onImageLoad() {
  setLoading(false);
  failed.value = false;
  applyFitChange();
}

function onImageError() {
  setLoading(false);
  failed.value = true;
}

watch(src, (value) => {
  setLoading(Boolean(value));
  failed.value = false;
}, { immediate: true });

function retryLoad() {
  failed.value = false;
  setLoading(Boolean(src.value), true);
  reloadToken.value += 1;
}

// KeepAlive 缓存下切换文件时重建所有浏览状态（原生每次 bind 都会 setScale(1.0)）
watch(() => previewFile.token, () => {
  index.value = clampedIndex();
  angles.value = {};
  resetTransform();
  barsVisible.value = true;
  infoSidebarOpen.value = false;
  confirmOpen.value = false;
});

const scale = ref(1);
const panX = ref(0);
const panY = ref(0);
// 沿当前主轴的跟手位移（垂直=Y，水平=X）；放大态改用 panX/panY 平移。
const swipeOffset = ref(0);
const snapping = ref(false);
// 翻页动画：松手达阈值后进入，navT 从 0→1 驱动离场图滑出、入场图滑入。
const nav = ref(null);
const navT = ref(0);
const navAnimating = ref(false);
const peekFailed = ref(false);
const dragging = ref(false);
const angles = ref({});
const angle = computed(() => angles.value[current.value?.path] ?? 0);
const imageEl = ref(null);
// 图片未旋转时的布局盒与视口尺寸（均不受 transform 影响），用于旋转后重新计算适配倍率。
const box = ref({ w: 0, h: 0 });
const view = ref({ w: 0, h: 0 });
const fitScale = computed(() => fitScaleFor(box.value, view.value, angle.value));

function captureSizes() {
  view.value = {
    w: stage.value?.clientWidth || 0,
    h: stage.value?.clientHeight || 0,
  };
  box.value = {
    w: imageEl.value?.offsetWidth || 0,
    h: imageEl.value?.offsetHeight || 0,
  };
}

function clampScale(value) {
  const rounded = Number(value.toFixed(3));
  const fit = fitScale.value;
  // 适配态保留精确 fitScale，保证 scale === fitScale 的手势判断成立。
  if (rounded <= fit || Math.abs(rounded - fit) < 0.0005) {
    return fit;
  }
  return Math.min(MAX_SCALE, rounded);
}

// 视口或图片布局尺寸变化时同步适配：适应窗口态直接跟到新 fit，放大态保留相对倍率。
function applyFitChange() {
  const prev = fitScale.value;
  captureSizes();
  const next = fitScale.value;
  if (!next || Math.abs(next - prev) < 0.0005) {
    return;
  }
  const atFit = Math.abs(scale.value - prev) < 0.001;
  scale.value = clampScale(atFit ? next : (scale.value * next) / prev);
  panX.value = 0;
  panY.value = 0;
}

let resizeObserver = null;
watch(stage, (el) => {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (typeof ResizeObserver !== "undefined" && el) {
    resizeObserver = new ResizeObserver(applyFitChange);
    resizeObserver.observe(el);
  }
  captureSizes();
}, { immediate: true });

// 系统配置 ui.image_swipe：vertical（默认，上下）/ horizontal（水平），
// preferences.js 启动时载入，设置页改动后同一响应式状态立即生效。
const swipeAxis = computed(() => (preferences.imageSwipe === "horizontal" ? "x" : "y"));

function stageSize() {
  const el = stage.value;
  if (!el) {
    return 0;
  }
  return swipeAxis.value === "x" ? el.clientWidth : el.clientHeight;
}

function reduceMotion() {
  return typeof window !== "undefined" &&
    Boolean(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches);
}

// 跟手/翻页时露出的相邻图方向：上滑/左滑（位移<0）露出下一张，反之露出上一张。
const peekDir = computed(() => (nav.value ? nav.value.dir : swipeOffset.value < 0 ? 1 : -1));
const peekIndex = computed(() => index.value + peekDir.value);
const peekSrc = computed(() => resolveSrc(images.value[peekIndex.value]?.path));
const peekAngle = computed(() => angles.value[images.value[peekIndex.value]?.path] ?? 0);
watch(peekSrc, () => {
  peekFailed.value = false;
});

function mainOffset() {
  const size = stageSize();
  if (nav.value) {
    const start = swipeOffset.value;
    const end = -nav.value.dir * size;
    return start + (end - start) * navT.value;
  }
  return swipeOffset.value;
}

function peekOffset() {
  const size = stageSize();
  const dir = peekDir.value;
  if (nav.value) {
    const start = swipeOffset.value + dir * size;
    return start * (1 - navT.value);
  }
  return swipeOffset.value + dir * size;
}

const imageStyle = computed(() => {
  const off = mainOffset();
  const tx = panX.value + (swipeAxis.value === "x" ? off : 0);
  const ty = panY.value + (swipeAxis.value === "y" ? off : 0);
  return {
    transform: `translate3d(${tx}px, ${ty}px, 0) scale(${scale.value}) rotate(${angle.value}deg)`,
  };
});

const peekStyle = computed(() => {
  const off = peekOffset();
  const tx = swipeAxis.value === "x" ? off : 0;
  const ty = swipeAxis.value === "y" ? off : 0;
  const fit = fitScaleFor(box.value, view.value, peekAngle.value);
  return {
    transform: `translate3d(${tx}px, ${ty}px, 0) scale(${fit}) rotate(${peekAngle.value}deg)`,
  };
});

function clampPan() {
  const rotated = Math.abs(Math.round(angle.value / 90)) % 2 === 1;
  const displayedW = (rotated ? box.value.h : box.value.w) * scale.value;
  const displayedH = (rotated ? box.value.w : box.value.h) * scale.value;
  const maxX = Math.max(0, (displayedW - (stage.value?.clientWidth ?? 0)) / 2);
  const maxY = Math.max(0, (displayedH - (stage.value?.clientHeight ?? 0)) / 2);
  panX.value = Math.max(-maxX, Math.min(maxX, panX.value));
  panY.value = Math.max(-maxY, Math.min(maxY, panY.value));
}

function setScale(next) {
  scale.value = clampScale(next);
  if (scale.value === fitScale.value) {
    panX.value = 0;
    panY.value = 0;
  }
  clampPan();
}

let navTimer = null;
let snapTimer = null;

function resetTransform() {
  scale.value = fitScale.value;
  panX.value = 0;
  panY.value = 0;
  swipeOffset.value = 0;
  snapping.value = false;
  nav.value = null;
  navT.value = 0;
  navAnimating.value = false;
  dragging.value = false;
  peekFailed.value = false;
  if (navTimer) {
    clearTimeout(navTimer);
    navTimer = null;
  }
  if (snapTimer) {
    clearTimeout(snapTimer);
    snapTimer = null;
  }
}

// 未达阈值：沿主轴平滑回弹到 0，不再硬跳
function snapBack() {
  snapping.value = true;
  swipeOffset.value = 0;
  if (snapTimer) {
    clearTimeout(snapTimer);
  }
  snapTimer = setTimeout(() => {
    snapping.value = false;
    snapTimer = null;
  }, SWIPE_ANIM_MS);
}

// 达阈值：离场图沿方向滑出、入场图从对侧滑入，动画结束后才落定新索引
function startNav(dir) {
  const to = index.value + dir;
  if (to < 0 || to >= total.value) {
    snapBack();
    return;
  }
  // 先预取目标图，尽量让入场图命中缓存后再滑入
  preloadNeighbor(to);
  if (reduceMotion()) {
    index.value = to;
    setPreviewIndex(to);
    resetTransform();
    return;
  }
  nav.value = { dir, from: index.value, to };
  navT.value = 0;
  navAnimating.value = true;
  if (navTimer) {
    clearTimeout(navTimer);
  }
  // 下一帧再推进到 1，确保浏览器先绘制起始帧，transition 才会生效
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      if (nav.value) {
        navT.value = 1;
      }
    });
  });
  navTimer = setTimeout(() => {
    nav.value = null;
    navT.value = 0;
    navAnimating.value = false;
    index.value = to;
    setPreviewIndex(to);
    resetTransform();
  }, SWIPE_ANIM_MS + 20);
}

function step(delta) {
  if (nav.value) {
    return;
  }
  startNav(delta > 0 ? 1 : -1);
}

function rotate() {
  if (!current.value) {
    return;
  }
  const path = current.value.path;
  // 与原生一致：只改内存中的角度，不写回文件；旋转后回到新角度的适应窗口
  angles.value = { ...angles.value, [path]: (angle.value + 90) % 360 };
  resetTransform();
}

function close() {
  // 与原生 btnBack → finish 一致：返回键一次离开查看器。
  if (!goBack()) {
    goTo(PAGE_KEYS.sync);
  }
}

// —— 手势：按配置主轴翻页 / 单击工具栏 / 双击缩放 / 捏合缩放 / 放大平移 ——
let gesture = null;
let pinch = null;
let lastTap = 0;
let tapTimer = null;

function touchDistance(a, b) {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}

function onTouchStart(event) {
  if (confirmOpen.value || nav.value) {
    return;
  }
  if (snapping.value) {
    resetTransform();
  }
  const touches = event.touches;
  if (touches.length >= 2) {
    pinch = { distance: touchDistance(touches[0], touches[1]), scale: scale.value };
    gesture = null;
    return;
  }
  if (touches.length === 1) {
    gesture = {
      x: touches[0].clientX,
      y: touches[0].clientY,
      panX: panX.value,
      panY: panY.value,
      moved: false,
      axis: null,
    };
    dragging.value = scale.value > fitScale.value;
  }
}

function onTouchMove(event) {
  const touches = event.touches;
  if (pinch && touches.length >= 2) {
    const distance = touchDistance(touches[0], touches[1]);
    if (pinch.distance > 0) {
      setScale((pinch.scale * distance) / pinch.distance);
    }
    return;
  }
  if (!gesture || touches.length !== 1) {
    return;
  }

  const dx = touches[0].clientX - gesture.x;
  const dy = touches[0].clientY - gesture.y;
  // 首次超过阈值时锁主轴：仅当手势主导方向与配置一致才算翻页，
  // 否则记为 moved 但不产生位移（垂直/水平方向互不干扰，也不会误触发单击）。
  if (!gesture.axis && (Math.abs(dx) > 6 || Math.abs(dy) > 6)) {
    const dominant = Math.abs(dx) > Math.abs(dy) ? "x" : "y";
    gesture.axis = dominant === swipeAxis.value ? swipeAxis.value : "none";
    gesture.moved = true;
  }
  if (scale.value > fitScale.value) {
    panX.value = gesture.panX + dx;
    panY.value = gesture.panY + dy;
    clampPan();
  } else if (gesture.axis === swipeAxis.value) {
    // 沿主轴跟手：垂直取 dy、水平取 dx，松手时据此决定顺势滑出还是回弹。
    swipeOffset.value = swipeAxis.value === "x" ? dx : dy;
  }
}

function toggleZoom() {
  setScale(scale.value > fitScale.value ? fitScale.value : fitScale.value * 2.5);
}

function onTouchEnd(event) {
  if (pinch) {
    if (event.touches.length < 2) {
      pinch = null;
      gesture = null;
      if (scale.value === fitScale.value) {
        resetTransform();
      }
    }
    return;
  }
  if (!gesture) {
    return;
  }

  const moved = gesture.moved;
  const axis = gesture.axis;
  gesture = null;
  dragging.value = false;

  if (moved) {
    if (scale.value === fitScale.value && axis === swipeAxis.value) {
      const delta = swipeOffset.value;
      // 左滑 / 上滑（delta < 0）切到下一张，右滑 / 下滑回到上一张。
      if (Math.abs(delta) > SWIPE_THRESHOLD) {
        startNav(delta < 0 ? 1 : -1);
      } else {
        snapBack();
      }
    } else {
      // 放大态平移或锁定为另一主轴时，只清可能残留的跟手偏移，不动缩放/平移
      swipeOffset.value = 0;
    }
    return;
  }

  const now = Date.now();
  if (now - lastTap < DOUBLE_TAP_MS) {
    if (tapTimer) {
      clearTimeout(tapTimer);
      tapTimer = null;
    }
    lastTap = 0;
    toggleZoom();
    return;
  }
  lastTap = now;
  tapTimer = setTimeout(() => {
    barsVisible.value = !barsVisible.value;
    lastTap = 0;
    tapTimer = null;
  }, DOUBLE_TAP_MS);
}

function mimeOf(name) {
  const ext = String(name ?? "").split(".").pop()?.toLowerCase() ?? "";
  const types = {
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    png: "image/png",
    gif: "image/gif",
    webp: "image/webp",
    bmp: "image/bmp",
    wbmp: "image/vnd.wap.wbmp",
  };
  return types[ext] ?? "image/jpeg";
}

function openShare() {
  if (!current.value || !src.value) return;
  if (canShareRemote.value) {
    shareOpen.value = true;
    return;
  }
  share();
}

async function onShareChoice(key) {
  const item = current.value;
  if (!item || shareBusy.value) return;
  shareBusy.value = true;
  try {
    if (key === "link") {
      await shareLinkViaSystem({ id: item.resId, name: item.name });
    } else if (key === "file") {
      await shareFileViaSystem({ id: item.resId, name: item.name });
    }
    shareOpen.value = false;
  } catch (error) {
    toastError(errorText(error));
    shareOpen.value = false;
  } finally {
    shareBusy.value = false;
  }
}

async function share() {
  if (!current.value || !src.value) {
    return;
  }
  const name = current.value.name || "image.jpg";
  // 本地图片优先走原生系统分享面板；FileProvider 路径受限时由 SharePlugin 兜底复制到 cache。
  if (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    current.value.path &&
    !isRemote.value
  ) {
    try {
      if (await systemShareFile(name, current.value.path)) return;
    } catch {
      // 原生桥不可用时降级 Web Share
    }
  }
  try {
    // asset 协议返回的本地文件在 WebView 中可直接 fetch 成 Blob，再交给系统分享
    const response = await fetch(src.value);
    if (!response.ok) {
      throw new Error(String(response.status));
    }
    const blob = await response.blob();
    const file = new File([blob], name, {
      type: blob.type || mimeOf(current.value.name),
    });
    if (!navigator.canShare?.({ files: [file] })) {
      showToast(t("viewer.image.shareUnsupported"));
      return;
    }
    await navigator.share({ files: [file], title: name });
  } catch (error) {
    if (error?.name !== "AbortError") {
      showToast(t("viewer.image.shareFailed"));
    }
  }
}

async function removeCurrent() {
  if (!current.value || busy.value || !canDelete.value) {
    return;
  }
  busy.value = true;
  const item = current.value;
  const path = item.path;
  try {
    if (canDeleteRemote.value) {
      // 远端走统一软删除接口（移入回收站），本地走 checked_path 白名单删除。
      await remoteDelete([String(item.resId)]);
    } else {
      await localDelete(path);
    }
    confirmOpen.value = false;
    showToast(t("viewer.image.deleted"));

    const at = index.value;
    const hasMore = removePreviewEntry(at);
    const anglesCopy = { ...angles.value };
    delete anglesCopy[path];
    angles.value = anglesCopy;
    if (!hasMore) {
      close();
      return;
    }
    // 保持当前索引不动，让原本的下一张顶上来继续展示；删到末尾没有后续才回退到新末位。
    index.value = Math.min(at, images.value.length - 1);
    resetTransform();
  } catch (error) {
    showToast(errorText(error));
  } finally {
    busy.value = false;
  }
}

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (tapTimer) {
    clearTimeout(tapTimer);
    tapTimer = null;
  }
  if (loadingTimer) {
    clearTimeout(loadingTimer);
    loadingTimer = null;
  }
  resetTransform();
});
</script>

<template>
  <div class="image-viewer" :class="{ 'bars-hidden': !barsVisible }">
    <div class="iv-main">
    <div
      ref="stage"
      class="stage"
      @touchstart="onTouchStart"
      @touchmove.prevent="onTouchMove"
      @touchend="onTouchEnd"
      @touchcancel="onTouchEnd"
    >
      <img
        v-if="peekSrc && !peekFailed && (nav || swipeOffset !== 0 || snapping)"
        class="image image-peek"
        :class="{ 'image-navigating': navAnimating, 'image-snapping': snapping }"
        :src="peekSrc"
        alt=""
        :style="peekStyle"
        draggable="false"
        @error="peekFailed = true"
      />
      <img
        v-if="src && !failed"
        ref="imageEl"
        class="image"
        :class="{ 'image-loading': showLoading, 'image-snapping': snapping, 'image-navigating': navAnimating }"
        :src="src"
        :alt="current?.name || ''"
        :style="imageStyle"
        draggable="false"
        @load="onImageLoad"
        @error="onImageError"
      />
      <div v-if="!nav && showLoading" class="state state-loading">
        <span class="loading-spinner" aria-hidden="true"></span>
        <span>{{ $t("viewer.image.loading") }}</span>
        <span v-if="current?.name" class="state-name" :title="current.name">{{ current.name }}</span>
        <span v-if="total > 1" class="state-index">{{ indexText }}</span>
      </div>
      <div v-else-if="!nav && failed" class="state state-error">
        <ScIcon name="error" :size="40" color="var(--sc-on-surface-hint)" />
        <span>{{ $t("viewer.image.loadFailed") }}</span>
        <span v-if="current?.name" class="state-name" :title="current.name">{{ current.name }}</span>
        <ScButton round class="retry-btn" @click="retryLoad">
          {{ $t("common.action.retry") }}
        </ScButton>
      </div>
      <div v-else-if="!nav && !src" class="state">{{ $t("files.preview.noFile") }}</div>
    </div>

    <div class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.action.back')" @click="close">
        <ScIcon name="arrow_back" />
      </button>
      <span class="iv-name" :title="current?.name || ''">{{ current?.name || "" }}</span>
      <span v-if="total > 1" class="counter">{{ indexText }}</span>
    </div>

    <div class="bottom-bar">
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('common.action.prev')"
        :disabled="index <= 0"
        @click="step(-1)"
      >
        <ScIcon name="skip_previous" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('common.action.next')"
        :disabled="index >= total - 1"
        @click="step(1)"
      >
        <ScIcon name="skip_next" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('viewer.image.rotate')" @click="rotate">
        <ScIcon name="rotate_right" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('common.action.share')" @click="openShare">
        <ScIcon name="share" />
      </button>
      <ScPopupMenu
        v-if="moreItems.length"
        :items="moreItems"
        align="end"
        placement="top"
        :aria-label="$t('common.field.actions')"
        @select="onMoreSelect"
      >
        <template #trigger="{ bind }">
          <button
            type="button"
            class="bar-btn"
            :class="{ active: infoSidebarOpen }"
            v-bind="bind"
          >
            <ScIcon name="more_vert" />
          </button>
        </template>
      </ScPopupMenu>
    </div>
    </div>

    <PhotoInfoSidebar
      :open="infoSidebarOpen"
      :item="current"
      :res-id="metaResId"
      :remark-version="remarkVersion"
      @close="infoSidebarOpen = false"
      @edit-remark="remarkDialogOpen = true"
      @view-location="(payload) => { infoSidebarOpen = false; requestLocationFilter(payload?.location, payload?.locationId); goTo(PAGE_KEYS.photoLibrary); }"
      @view-person="() => { infoSidebarOpen = false; requestPersonGroup(); goTo(PAGE_KEYS.photoLibrary); }"
      @locate-dir="() => { infoSidebarOpen = false; goTo(PAGE_KEYS.devices); }"
    />

    <FileMetaDialog
      v-model:open="remarkDialogOpen"
      mode="remark"
      :res-ids="metaResId ? [metaResId] : []"
      @changed="remarkVersion += 1"
    />

    <ScDialog v-model:open="confirmOpen" :title="$t('common.action.delete')">
      <p class="iv-confirm-text">
        {{ $t("viewer.image.deleteConfirm", { name: current?.name || "" }) }}
      </p>
      <template #actions>
        <ScButton @click="confirmOpen = false">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="removeCurrent">
          {{ $t("common.action.delete") }}
        </ScButton>
      </template>
    </ScDialog>

    <ScActionSheet
      v-model:open="shareOpen"
      :title="$t('share.title')"
      :subtitle="current?.name || ''"
      :items="shareItems"
      :busy="shareBusy"
      :busy-text="$t('share.hint.preparing')"
      @select="onShareChoice"
    />

  </div>
</template>

<style scoped>
.image-viewer {
  position: relative;
  display: flex;
  flex-direction: row;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: #000000;
}

.iv-main {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  height: 100%;
  overflow: hidden;
}

.stage {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  overflow: hidden;
  touch-action: none;
}

.image {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  margin: auto;
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transform-origin: center center;
  will-change: transform;
  transition: opacity 0.18s ease;
}

/* 入场图垫在离场图下方，滑入时不覆盖当前图 */
.image-peek {
  z-index: 0;
}

.image:not(.image-peek) {
  z-index: 1;
}

/* 未达阈值的平滑回弹、达阈值的方向性滑出/滑入；跟手阶段不加 transition 保持即时跟手 */
.image-snapping,
.image-navigating {
  transition: transform 0.24s cubic-bezier(0.22, 0.61, 0.36, 1), opacity 0.18s ease;
}

@media (prefers-reduced-motion: reduce) {
  .image-snapping,
  .image-navigating {
    transition: opacity 0.18s ease;
  }
}

/* 加载提示出现时压暗尚未替换的旧图，避免新旧图与提示叠在一起看不清 */
.image-loading {
  opacity: 0.32;
}

.state {
  position: absolute;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  max-width: 82%;
  padding: 0 24px;
  color: #b9c0cc;
  font-size: 14px;
  text-align: center;
}

.state-loading,
.state-error {
  /* @compat[webview83] flex gap polyfill 需跨规则识别 flex 容器 */
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.loading-spinner {
  width: 34px;
  height: 34px;
  border: 3px solid rgba(255, 255, 255, 0.2);
  border-top-color: #ffffff;
  border-radius: 50%;
  animation: iv-spin 0.8s linear infinite;
}

@keyframes iv-spin {
  to { transform: rotate(360deg); }
}

.state-name {
  max-width: 100%;
  overflow: hidden;
  color: #8f97a5;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.state-index {
  color: #8f97a5;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}


.retry-btn {
  padding: 0 16px;
  border-color: rgba(255, 255, 255, 0.35);
  background: transparent;
  color: #ffffff;
  font-size: 13px;
}

.retry-btn:not(:disabled):hover,
.retry-btn:not(:disabled):active {
  border-color: rgba(255, 255, 255, 0.75);
  background: rgba(255, 255, 255, 0.12);
  color: #ffffff;
}

.top-bar,
.bottom-bar {
  position: absolute;
  right: 0;
  left: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  transition: opacity 0.2s ease;
}

.top-bar {
  top: 0;
  gap: 4px;
  padding: calc(var(--inset-top) + 4px) 12px 12px 8px;
  background: linear-gradient(to bottom, rgba(0, 0, 0, 0.54), rgba(0, 0, 0, 0));
}

.bottom-bar {
  bottom: 0;
  justify-content: space-around;
  padding: 12px 8px;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.65), rgba(0, 0, 0, 0));
}

.bars-hidden .top-bar,
.bars-hidden .bottom-bar {
  opacity: 0;
  pointer-events: none;
}

.bar-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.bar-btn:active,
.bar-btn.active {
  background: rgba(255, 255, 255, 0.16);
}

.bar-btn:disabled {
  opacity: 0.35;
}

.bar-btn svg {
  width: 24px;
  height: 24px;
}

.danger {
  color: #ff6b6b;
}

/* 不复用全局 .file-name：列表样式会把名字限制在 44vw 内，计数器就无法贴住窗口右侧。 */
.iv-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.counter {
  flex: none;
  color: #ffffff;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}

.iv-confirm-text {
  margin: 0;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
</style>
