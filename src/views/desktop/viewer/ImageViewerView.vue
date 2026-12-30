/**
 * 图片播放器（桌面端预览弹层内部组件）：由调用方传入 images / defaultIndex。
 *
 * 布局：顶栏（返回 / 文件名 / 索引）、中区（上一张 / 图片 / 下一张）、
 * 底栏（缩放 / 实际比例读数 / 1:1 实际大小与适应窗口切换 / 左右旋转 / 分享 / 更多：全屏、壁纸、信息、删除）；点击图片切换底栏显隐。
 * 删除：本地走 localDelete（白名单 + 幂等），远端走统一 remoteDelete（软删除），
 * 均先弹确认框；删除后从当前列表移除并向上抛 delete 事件供父层刷新数据源。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScIcon from "@/components/ScIcon.vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { localDelete, remoteDelete, setWallpaper as apiSetWallpaper, setWallpaperFromPath } from "@/api";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import { t } from "@/i18n";
import FileMetaDialog from "@/views/desktop/file/FileMetaDialog.vue";
import FileShareDialog from "@/views/common/FileShareDialog.vue";
import PhotoInfoSidebar from "@/views/desktop/viewer/PhotoInfoSidebar.vue";
import { requestLocationFilter, requestPersonGroup } from "@/composables/usePhotoLibrary";

const props = defineProps({
  // 图片列表：字符串路径/URL，或 { path | url | src, name, id?, resId?, local? }
  images: {
    type: Array,
    default: () => [],
  },
  // 默认显示的图片索引
  defaultIndex: {
    type: Number,
    default: 0,
  },
  // 是否显示删除按钮（回收站预览等场景可关闭）
  deletable: {
    type: Boolean,
    default: true,
  },
});

const emit = defineEmits(["change", "close", "delete", "metaChanged"]);

const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const MIN_SCALE = 0.2;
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

const sourceImages = computed(() => props.images);
const activeIndex = computed(() => props.defaultIndex);

function baseName(path) {
  return String(path).split(/[\\/]/).pop() || String(path);
}

function toItem(raw) {
  if (typeof raw === "string") {
    let src = raw;
    if (!EXTERNAL.test(raw)) {
      try {
        src = convertFileSrc(raw);
      } catch {
        src = raw;
      }
    }
    return { name: baseName(raw), src, path: raw, local: true, id: "", resId: "" };
  }

  const path = raw?.path ?? raw?.url ?? raw?.src ?? "";
  let src = path;
  if (path && !EXTERNAL.test(path)) {
    try {
      src = convertFileSrc(path);
    } catch {
      src = path;
    }
  }
  return {
    // 保留后台解析字段（exifJson / shootTime / city / faceCount 等），供照片信息弹窗展示
    ...raw,
    name: raw?.name || baseName(path),
    src,
    path,
    id: raw?.id ?? "",
    resId: raw?.resId ?? "",
    local: Boolean(raw?.local),
  };
}

// 删除成功后本地先隐藏该项（props.images 是父层数据，此处不可直接改写），
// 同时向上抛 delete 事件让父层刷新数据源；下次打开弹层才不会重现已删文件。
const deletedKeys = ref([]);
function itemKey(item) {
  return item.resId ? `r:${item.resId}` : `l:${item.path}`;
}

const list = computed(() =>
  sourceImages.value.map(toItem).filter((item) => !deletedKeys.value.includes(itemKey(item))),
);
const hasImages = computed(() => list.value.length > 0);

function clamp(value) {
  if (list.value.length === 0) {
    return 0;
  }
  return Math.min(list.value.length - 1, Math.max(0, value));
}

const index = ref(clamp(activeIndex.value));

// 打开另一张图片（activeIndex 变化）时按目标索引定位。
watch(activeIndex, (value) => {
  index.value = clamp(value);
});

// 列表长度变化分两种：删除项要保留当前索引（让后续图片顶上来），
// 只有首次从空列表加载出图片时才按打开时的目标索引定位；越界时收敛到新末位。
watch(
  () => list.value.length,
  (length, prev) => {
    if (prev === 0 && length > 0) {
      index.value = clamp(activeIndex.value);
    } else if (index.value > length - 1) {
      index.value = Math.max(0, length - 1);
    }
  },
);

const current = computed(() => list.value[index.value] ?? null);

// 加载提示延迟显示：翻页时图片常命中缓存，立即闪一行文字反而像卡顿；180ms 后才出提示，重试时立即显示。
// 与移动端查看器保持一致。
const showLoading = ref(false);
let loadingTimer = null;
const failed = ref(false);
// 点击重试时给远端 http(s) 地址追加时间戳，强制重新请求（本地 asset 协议无需）。
const reloadToken = ref(0);

const currentSrc = computed(() => {
  const src = current.value?.src || "";
  if (reloadToken.value && /^https?:\/\//i.test(src)) {
    const joiner = src.includes("?") ? "&" : "?";
    return `${src}${joiner}_reload=${reloadToken.value}`;
  }
  return src;
});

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

watch(currentSrc, (value) => {
  setLoading(Boolean(value));
  failed.value = false;
}, { immediate: true });

function retryLoad() {
  failed.value = false;
  setLoading(Boolean(currentSrc.value), true);
  reloadToken.value += 1;
}

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (loadingTimer) {
    clearTimeout(loadingTimer);
    loadingTimer = null;
  }
});

// 删除：本地文件走白名单 + 幂等删除；远端走统一软删除接口（只需 resId，不按空间路由）。
// 相册等没有 resId 的远端条目不显示删除按钮，避免误删。
const canDeleteRemote = computed(() => {
  const item = current.value;
  return Boolean(props.deletable && item && !item.local && item.resId);
});
const canDeleteLocal = computed(() => {
  const item = current.value;
  return Boolean(props.deletable && item && item.local && item.path);
});
const canDelete = computed(() => canDeleteRemote.value || canDeleteLocal.value);
const metaResId = computed(() => {
  const item = current.value;
  return item && !item.local && item.resId ? String(item.resId) : "";
});
const infoSidebarOpen = ref(false);
const remarkDialogOpen = ref(false);
const remarkVersion = ref(0);
const deleting = ref(false);
const deleteOpen = ref(false);
const shareOpen = ref(false);
const shareTarget = ref(null);
// 桌面端分享复用公共 FileShareDialog（与桌面相册/文件列表一致），仅远端带 resId 的照片可用。
const canShareRemote = computed(() => {
  const item = current.value;
  return Boolean(item && !item.local && item.resId);
});
const moreItems = computed(() => [
  { key: "fullscreen", labelKey: fullscreen.value ? "viewer.image.exitFullscreen" : "common.action.fullscreen" },
  { key: "more-divider", divider: true },
  { key: "wallpaper", labelKey: "viewer.image.setWallpaper" },
  ...(metaResId.value ? [{ key: "info", labelKey: "photo.action.info" }] : []),
  ...(canDelete.value
    ? [{ key: "delete-divider", divider: true }, { key: "delete", labelKey: "common.action.delete", danger: true, disabled: deleting.value }]
    : []),
]);

function openShare() {
  const item = current.value;
  if (!canShareRemote.value) {
    return;
  }
  shareTarget.value = { id: String(item.resId), name: item.name || "" };
  shareOpen.value = true;
}

function onMoreSelect(key) {
  if (key === "fullscreen") {
    toggleFullscreen();
  } else if (key === "wallpaper") {
    setWallpaper();
  } else if (key === "info") {
    infoSidebarOpen.value = !infoSidebarOpen.value;
  } else if (key === "delete") {
    deleteOpen.value = true;
  }
}

const scale = ref(1);
const rotation = ref(0);
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
const fullscreen = ref(false);
const toolbarVisible = ref(true);
const viewport = ref(null);
const imageEl = ref(null);
// 图片未旋转时的布局盒、视口尺寸与原图像素尺寸（均不受 transform 影响）。
const box = ref({ w: 0, h: 0 });
const view = ref({ w: 0, h: 0 });
const natural = ref({ w: 0, h: 0 });
let dragStart = null;
let pointerDown = null;

const fitScale = computed(() => fitScaleFor(box.value, view.value, rotation.value));
// scale=1 时 CSS 布局盒相对原图像素的比例（contain 保持长宽比，取较大值避开另一边取整误差）。
// 旋转 90°/270° 视觉宽高互换但该比值不变，因此 100% 恒等于 1 原图像素对应 1 CSS 像素。
const pixelRatio = computed(() => {
  const { w: nw, h: nh } = natural.value;
  const { w: bw, h: bh } = box.value;
  if (!nw || !nh || !bw || !bh) {
    return 1;
  }
  return Math.min(1, Math.max(bw / nw, bh / nh));
});
// 大图需放宽倍率上限才能放大到 1:1（另留 50% 余量）；小图仍保留至少 MAX_SCALE 倍放大。
const maxScale = computed(() => Math.max(MAX_SCALE, Math.min(100, Math.ceil(1.5 / pixelRatio.value))));

function captureSizes() {
  view.value = {
    w: viewport.value?.clientWidth || 0,
    h: viewport.value?.clientHeight || 0,
  };
  box.value = {
    w: imageEl.value?.offsetWidth || 0,
    h: imageEl.value?.offsetHeight || 0,
  };
  natural.value = {
    w: imageEl.value?.naturalWidth || 0,
    h: imageEl.value?.naturalHeight || 0,
  };
}

function clampScale(value) {
  const rounded = Number(value.toFixed(3));
  // 适配态保留精确 fitScale，避免四舍五入误差影响「是否处于适应窗口态」的判断。
  if (Math.abs(rounded - fitScale.value) < 0.0005) {
    return fitScale.value;
  }
  return Math.min(maxScale.value, Math.max(MIN_SCALE, rounded));
}

// 视口（全屏 / 侧栏开合 / 窗口缩放）或图片布局尺寸变化时同步适配：
// 处于适应窗口态则直接跟到新 fit，已放大则保留相对放大倍率。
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
watch(viewport, (el) => {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (typeof ResizeObserver !== "undefined" && el) {
    resizeObserver = new ResizeObserver(applyFitChange);
    resizeObserver.observe(el);
  }
  captureSizes();
}, { immediate: true });

const imageStyle = computed(() => ({
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${scale.value}) rotate(${rotation.value}deg)`,
}));

// 显示实际像素比例：100% = 原图 1:1；未加载出自然尺寸时暂按相对适应窗口的倍率显示。
const zoomPercent = computed(() => `${Math.round(scale.value * pixelRatio.value * 100)}%`);
const atActualSize = computed(() => Math.abs(scale.value * pixelRatio.value - 1) < 0.005);

// 回到当前角度的适应窗口，保留旋转角度，避免切换 1:1 时把用户调好的角度转回去。
function fitToWindow() {
  scale.value = fitScale.value;
  panX.value = 0;
  panY.value = 0;
}

function resetTransform() {
  // 归到最近的整圈（视觉上等同 0°），避免复位时反向空转一整圈
  rotation.value = Math.round(rotation.value / 360) * 360;
  fitToWindow();
}

function showActualSize() {
  if (!current.value) {
    return;
  }
  scale.value = clampScale(1 / pixelRatio.value);
  panX.value = 0;
  panY.value = 0;
}

function toggleActualSize() {
  if (atActualSize.value) {
    fitToWindow();
  } else {
    showActualSize();
  }
}

watch(index, resetTransform);

function step(delta) {
  const total = list.value.length;
  if (total === 0) {
    return;
  }

  index.value = (index.value + delta + total) % total;
  emit("change", index.value, list.value[index.value]);
}

function zoom(factor) {
  if (!current.value) {
    return;
  }

  scale.value = clampScale(scale.value * factor);
}

function onWheel(event) {
  zoom(event.deltaY < 0 ? 1.1 : 1 / 1.1);
}

// 旋转角度持续累加、不取模：取模会让 270°→360° 变成 270°→0°，过渡动画反向回绕。
// 旋转 90°/270° 后长宽互换，按新旧 fit 比例同步缩放，避免长图只露出一部分。
function rotateBy(delta) {
  if (!current.value) {
    return;
  }
  const prevFit = fitScale.value;
  rotation.value += delta;
  const nextFit = fitScale.value;
  scale.value = clampScale(prevFit && nextFit ? (scale.value * nextFit) / prevFit : scale.value);
  panX.value = 0;
  panY.value = 0;
}

function rotateLeft() {
  rotateBy(-90);
}

function rotateRight() {
  rotateBy(90);
}

function toggleToolbar() {
  toolbarVisible.value = !toolbarVisible.value;
}

function startDrag(event) {
  if (!current.value || scale.value <= fitScale.value) {
    return;
  }

  dragging.value = true;
  dragStart = { x: event.clientX - panX.value, y: event.clientY - panY.value };
  viewport.value?.setPointerCapture?.(event.pointerId);
}

function moveDrag(event) {
  if (!dragging.value || !dragStart) {
    return;
  }

  panX.value = event.clientX - dragStart.x;
  panY.value = event.clientY - dragStart.y;
}

function endDrag(event) {
  dragging.value = false;
  dragStart = null;
  viewport.value?.releasePointerCapture?.(event.pointerId);
}

// 记录指针按下位置，位移超过阈值视为拖拽，pointerup 时仅对「点击」切换底栏，避免拖拽误触发。
function onPointerDown(event) {
  pointerDown = { x: event.clientX, y: event.clientY, moved: false };
  startDrag(event);
}

function onPointerMove(event) {
  if (pointerDown) {
    const dx = event.clientX - pointerDown.x;
    const dy = event.clientY - pointerDown.y;
    if (dx * dx + dy * dy > 25) {
      pointerDown.moved = true;
    }
  }
  moveDrag(event);
}

function onPointerUp(event) {
  endDrag(event);
  const pos = pointerDown;
  pointerDown = null;
  if (pos && !pos.moved) {
    toggleToolbar();
  }
}

function handleClose() {
  emit("close");
}

/** 侧栏联动跳转：先关闭预览弹层，避免遮罩挡住目标页。 */
function jumpTo(pageKey) {
  infoSidebarOpen.value = false;
  emit("close");
  goTo(pageKey);
}

function toggleFullscreen() {
  fullscreen.value = !fullscreen.value;
}

async function setWallpaper() {
  const c = current.value;
  if (!c) {
    return;
  }
  try {
    if (c.local) {
      await setWallpaperFromPath(c.path || "", c.name || "");
    } else {
      const id = c.resId || c.id;
      if (!id) {
        throw new Error(t("viewer.image.setWallpaperFailed"));
      }
      await apiSetWallpaper(id, c.name || "");
    }
    toastSuccess(t("viewer.image.setWallpaperSuccess"));
  } catch (e) {
    toastError(errorText(e) || t("viewer.image.setWallpaperFailed"));
  }
}

async function removeCurrent() {
  const item = current.value;
  if (!item || deleting.value || !canDelete.value) {
    return;
  }
  deleting.value = true;
  try {
    if (canDeleteRemote.value) {
      await remoteDelete([String(item.resId)]);
    } else {
      await localDelete(item.path);
    }
    deleteOpen.value = false;
    toastSuccess(t("viewer.image.deleted"));

    // 本地隐藏 + 向上抛事件，供父层刷新数据源。
    const at = index.value;
    deletedKeys.value = [...deletedKeys.value, itemKey(item)];
    emit("delete", { item, index: at });
    if (!list.value.length) {
      handleClose();
      return;
    }
    // 保持当前索引不动，让原本的下一张顶上来继续展示；删到末尾没有后续才回退到新末位。
    // watch(index) 会自动复位变换。
    index.value = Math.min(index.value, list.value.length - 1);
  } catch (e) {
    toastError(errorText(e));
  } finally {
    deleting.value = false;
  }
}

function onKeydown(event) {
  if (event.key === "ArrowLeft") {
    event.preventDefault();
    step(-1);
  } else if (event.key === "ArrowRight") {
    event.preventDefault();
    step(1);
  } else if (event.key === "+" || event.key === "=") {
    zoom(1.2);
  } else if (event.key === "-") {
    zoom(1 / 1.2);
  } else if (event.key === "Escape") {
    event.preventDefault();
    handleClose();
  }
}

defineExpose({ step, resetTransform });
</script>

<template>
  <div v-if="!hasImages" class="viewer-empty-page">
    <p>{{ $t("files.preview.noFile") }}</p>
  </div>

  <div v-else class="image-player" :class="{ fullscreen }" tabindex="0" @keydown="onKeydown">
    <div class="ip-top">
      <span class="ip-counter">（{{ index + 1 }} / {{ list.length }}）</span>
      <span class="ip-name" :title="current?.name">{{ current?.name }}</span>
      <button type="button" class="ip-close" :aria-label="$t('common.action.close')" @click="handleClose">
        <ScIcon name="close" />
      </button>
    </div>

    <div class="ip-body">
    <div class="ip-main">
    <div class="ip-stage">
      <button
        type="button"
        class="ip-nav ip-nav-prev"
        :disabled="list.length < 2"
        :title="$t('common.action.prev')"
        @click="step(-1)"
      >
        <ScIcon name="chevron_right" style="transform: scaleX(-1)" />
      </button>

      <div
        ref="viewport"
        class="ip-viewport"
        :class="{ dragging }"
        @wheel.prevent="onWheel"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
      >
        <img
          v-if="currentSrc && !failed"
          :key="currentSrc"
          ref="imageEl"
          class="ip-image"
          :src="currentSrc"
          :class="{ 'image-loading': showLoading }"
          :style="imageStyle"
          :alt="current?.name"
          draggable="false"
          @dragstart.prevent
          @load="onImageLoad"
          @error="onImageError"
        />
        <div v-if="showLoading" class="ip-state ip-state-loading">
          <span class="loading-spinner" aria-hidden="true"></span>
          <span>{{ $t("viewer.image.loading") }}</span>
          <span v-if="current?.name" class="ip-state-name" :title="current.name">{{ current.name }}</span>
          <span v-if="list.length > 1" class="ip-state-index">{{ index + 1 }} / {{ list.length }}</span>
        </div>
        <div v-else-if="failed" class="ip-state ip-state-error">
          <ScIcon name="error" :size="40" color="var(--sc-on-surface-hint)" />
          <span>{{ $t("viewer.image.loadFailed") }}</span>
          <span v-if="current?.name" class="ip-state-name" :title="current.name">{{ current.name }}</span>
          <ScButton round class="retry-btn" @click="retryLoad">
            {{ $t("common.action.retry") }}
          </ScButton>
        </div>
        <p v-else-if="!currentSrc" class="stage-empty">{{ $t("viewer.image.empty") }}</p>
      </div>

      <button
        type="button"
        class="ip-nav ip-nav-next"
        :disabled="list.length < 2"
        :title="$t('common.action.next')"
        @click="step(1)"
      >
        <ScIcon name="chevron_right" />
      </button>
    </div>

    <transition name="ip-fade">
      <div v-show="toolbarVisible" class="ip-bottom">
        <div class="ip-toolbar">
          <button
            type="button"
            class="ip-tool"
            :disabled="scale <= MIN_SCALE"
            :title="$t('viewer.image.zoomOut')"
            @click="zoom(1 / 1.2)"
          >
            <ScIcon name="zoom_out" />
          </button>
          <span class="ip-zoom-level" aria-live="polite">{{ zoomPercent }}</span>
          <button
            type="button"
            class="ip-tool"
            :disabled="scale >= maxScale"
            :title="$t('viewer.image.zoomIn')"
            @click="zoom(1.2)"
          >
            <ScIcon name="zoom_in" />
          </button>
          <button
            type="button"
            class="ip-tool ip-tool-text"
            :class="{ 'is-active': atActualSize }"
            :title="atActualSize ? $t('viewer.image.fitWindow') : $t('viewer.image.actualSize')"
            :aria-label="atActualSize ? $t('viewer.image.fitWindow') : $t('viewer.image.actualSize')"
            :aria-pressed="atActualSize"
            @click="toggleActualSize"
          >
            1:1
          </button>
          <span class="ip-sep"></span>
          <button
            type="button"
            class="ip-tool"
            :title="$t('viewer.image.rotateLeft')"
            @click="rotateLeft"
          >
            <ScIcon name="rotate_left" />
          </button>
          <button
            type="button"
            class="ip-tool"
            :title="$t('viewer.image.rotateRight')"
            @click="rotateRight"
          >
            <ScIcon name="rotate_right" />
          </button>
          <template v-if="canShareRemote">
            <span class="ip-sep"></span>
            <button
              type="button"
              class="ip-tool"
              :title="$t('common.action.share')"
              :aria-label="$t('common.action.share')"
              @click="openShare"
            >
              <ScIcon name="share" />
            </button>
          </template>
          <span class="ip-sep"></span>
          <ScPopupMenu
            :items="moreItems"
            align="end"
            placement="top"
            :aria-label="$t('common.field.actions')"
            @select="onMoreSelect"
          >
            <template #trigger="{ bind }">
              <button
                type="button"
                class="ip-tool"
                :class="{ 'is-active': infoSidebarOpen }"
                v-bind="bind"
              >
                <ScIcon name="more_vert" />
              </button>
            </template>
          </ScPopupMenu>
        </div>
      </div>
    </transition>
    </div>

    <PhotoInfoSidebar
      v-if="infoSidebarOpen"
      :item="current"
      :res-id="metaResId"
      :remark-version="remarkVersion"
      @edit-remark="remarkDialogOpen = true"
      @view-location="(payload) => { requestLocationFilter(payload?.location, payload?.locationId); jumpTo(PAGE_KEYS.photoLibrary); }"
      @view-person="() => { requestPersonGroup(); jumpTo(PAGE_KEYS.photoLibrary); }"
      @locate-dir="() => jumpTo(PAGE_KEYS.devices)"
    />
    </div>

    <FileMetaDialog
      v-model:open="remarkDialogOpen"
      mode="remark"
      :res-ids="metaResId ? [metaResId] : []"
      @changed="remarkVersion += 1; emit('metaChanged')"
    />

    <FileShareDialog v-model:open="shareOpen" :file="shareTarget" />

    <ScDialog v-model:open="deleteOpen" :title="$t('common.action.delete')">
      <p class="ip-delete-text">
        {{ $t("viewer.image.deleteConfirm", { name: current?.name || "" }) }}
      </p>
      <template #actions>
        <ScButton @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" :disabled="deleting" :loading="deleting" @click="removeCurrent">
          {{ $t("common.action.delete") }}
        </ScButton>
      </template>
    </ScDialog>
  </div>
</template>

<style scoped>
.image-player {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 320px;
  background: var(--sc-immersive-bg);
  color: #fff;
  overflow: hidden;
  outline: none;
  border: 1px solid var(--border);
  border-radius: 8px;
}

.image-player.fullscreen {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 60;
  height: auto;
  min-height: 0;
  border-radius: 0;
}

/* 顶栏横跨全宽，图片区与信息侧栏在下方并排，共用一个关闭按钮。 */
.ip-body {
  display: flex;
  flex: 1;
  flex-direction: row;
  min-width: 0;
  min-height: 0;
}

.ip-main {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.ip-top {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: none;
  height: 52px;
  padding: 0 16px;
  background: rgba(20, 22, 28, 0.9);
}

.ip-close {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #e6e9ef;
  cursor: pointer;
}

.ip-close:hover {
  background: rgba(255, 255, 255, 0.12);
}

.ip-close :deep(svg) {
  width: 18px;
  height: 18px;
}

.ip-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ip-counter {
  flex: none;
  font-size: 12px;
  color: #b9c0cc;
}

.ip-stage {
  position: relative;
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.ip-viewport {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  touch-action: none;
  cursor: grab;
}

.ip-viewport.dragging {
  cursor: grabbing;
}

.ip-viewport img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transition: transform 0.12s ease-out, opacity 0.18s ease;
}

/* 翻页时 img 随 :key 重建以播放淡入，规避浏览器直接换 src 的硬切。 */
.ip-image {
  animation: ip-fade-in 0.18s ease-out;
}

@keyframes ip-fade-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

/* 加载提示出现时压暗尚未替换的旧图，避免新旧图与提示叠在一起看不清 */
.image-loading {
  opacity: 0.32;
}

.ip-state {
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
  pointer-events: none;
}

.ip-state-loading,
.ip-state-error {
  /* @compat[webview83] flex gap polyfill 需跨规则识别 flex 容器 */
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ip-state-error {
  pointer-events: auto;
}

.loading-spinner {
  width: 34px;
  height: 34px;
  border: 3px solid rgba(255, 255, 255, 0.2);
  border-top-color: #ffffff;
  border-radius: 50%;
  animation: ip-spin 0.8s linear infinite;
}

@keyframes ip-spin {
  to {
    transform: rotate(360deg);
  }
}

.ip-state-name {
  max-width: 100%;
  overflow: hidden;
  color: #8f97a5;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ip-state-index {
  color: #8f97a5;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.ip-state-error .retry-btn {
  pointer-events: auto;
}

.stage-empty {
  color: #b9c0cc;
  font-size: 13px;
}

.ip-nav {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  display: flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border: none;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.35);
  color: #fff;
  cursor: pointer;
  z-index: 2;
  transition: background 0.15s;
}

.ip-nav:hover {
  background: rgba(0, 0, 0, 0.6);
}

.ip-nav:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.ip-nav :deep(svg) {
  width: 22px;
  height: 22px;
}

.ip-nav-prev {
  left: 16px;
}

.ip-nav-next {
  right: 16px;
}

.ip-bottom {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  display: flex;
  justify-content: center;
  padding: 12px;
  pointer-events: none;
  z-index: 3;
}

.ip-toolbar {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 6px 8px;
  border-radius: 24px;
  background: rgba(20, 22, 28, 0.92);
  backdrop-filter: blur(6px);
  pointer-events: auto;
}

.ip-tool {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #e6e9ef;
  cursor: pointer;
  transition: background 0.15s;
}

.ip-tool:hover,
.ip-tool.is-active {
  background: rgba(255, 255, 255, 0.18);
}

.ip-tool:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.ip-tool-text {
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.02em;
  font-variant-numeric: tabular-nums;
}

.ip-tool-danger {
  color: #ff8a8a;
}

.ip-tool-danger:hover {
  background: rgba(255, 90, 90, 0.16);
}

.ip-tool :deep(svg) {
  width: 18px;
  height: 18px;
}

.ip-delete-text {
  margin: 0;
  padding: 8px 0 4px;
  color: var(--sc-on-surface);
  font-size: 14px;
  line-height: 1.6;
  word-break: break-all;
}

.ip-zoom-level {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 52px;
  padding: 4px 8px;
  color: #cfd6e0;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  user-select: none;
}

.ip-sep {
  width: 1px;
  height: 20px;
  margin: 0 6px;
  background: rgba(255, 255, 255, 0.15);
}

.ip-fade-enter-active,
.ip-fade-leave-active {
  transition: opacity 0.2s ease, transform 0.2s ease;
}

.ip-fade-enter-from,
.ip-fade-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
