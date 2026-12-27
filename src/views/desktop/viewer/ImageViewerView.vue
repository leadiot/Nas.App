/**
 * 图片播放器
 * 作为通用组件使用时传入 images / defaultIndex；
 * 作为页面打开（搜索结果/最近更新）时从全局预览请求取图片与当前索引。
 *
 * 布局：顶栏（返回 / 文件名 / 索引）、中区（上一张 / 图片 / 下一张）、
 * 底栏（缩放 / 全屏 / 左右旋转 / 设为壁纸 / 删除）；点击图片切换底栏显隐。
 * 删除：本地走 localDelete（白名单 + 幂等），远端走统一 remoteDelete（软删除），
 * 均先弹确认框；删除后从当前列表移除并向上抛 delete 事件供父层刷新数据源。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScIcon from "@/components/ScIcon.vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewFile, removePreviewEntry } from "@/views/common/filePreview";
import { localDelete, remoteDelete, setWallpaper as apiSetWallpaper, setWallpaperFromPath } from "@/api";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import { t } from "@/i18n";
import { activeTab, closeTab } from "@/tabs";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileMetaDialog from "@/views/desktop/file/FileMetaDialog.vue";
import PhotoInfoDialog from "@/views/desktop/photo/PhotoInfoDialog.vue";
import { requestCityFilter, requestPersonGroup } from "@/composables/usePhotoLibrary";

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

const emit = defineEmits(["change", "close", "delete"]);

const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const MIN_SCALE = 0.2;
const MAX_SCALE = 8;

// 未传 images（页签页面方式打开）时使用全局预览请求：同层列表为空则退化为单张打开项。
const pageImages = computed(() => {
  if (previewFile.kind !== "image") {
    return [];
  }
  if (previewFile.entries.length) {
    return previewFile.entries.map((item) => ({
      ...item,
      path: item.path,
      name: item.name,
      resId: item.resId,
      local: item.local,
    }));
  }
  return previewFile.path
    ? [{ path: previewFile.path, name: previewFile.name, resId: previewFile.resId, local: previewFile.local }]
    : [];
});

const sourceImages = computed(() => (props.images.length ? props.images : pageImages.value));
const activeIndex = computed(() => (props.images.length ? props.defaultIndex : previewFile.index));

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

// 页签复用：再次打开另一张图片时 token 变化，跟随最新请求的索引。
watch(
  () => previewFile.token,
  () => {
    if (!props.images.length) {
      index.value = clamp(previewFile.index);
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
const metaOpen = ref(false);
const photoInfoOpen = ref(false);
const deleting = ref(false);
const deleteOpen = ref(false);

const scale = ref(1);
const rotation = ref(0);
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
const fullscreen = ref(false);
const toolbarVisible = ref(true);
const viewport = ref(null);
let dragStart = null;
let pointerDown = null;

const imageStyle = computed(() => ({
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${scale.value}) rotate(${rotation.value}deg)`,
}));

const zoomPercent = computed(() => `${Math.round(scale.value * 100)}%`);

function resetTransform() {
  scale.value = 1;
  // 归到最近的整圈（视觉上等同 0°），避免复位时反向空转一整圈
  rotation.value = Math.round(rotation.value / 360) * 360;
  panX.value = 0;
  panY.value = 0;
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

  const next = scale.value * factor;
  scale.value = Math.min(MAX_SCALE, Math.max(MIN_SCALE, Number(next.toFixed(3))));
}

function onWheel(event) {
  zoom(event.deltaY < 0 ? 1.1 : 1 / 1.1);
}

// 旋转角度持续累加、不取模：取模会让 270°→360° 变成 270°→0°，过渡动画反向回绕。
function rotateLeft() {
  if (current.value) {
    rotation.value -= 90;
  }
}

function rotateRight() {
  if (current.value) {
    rotation.value += 90;
  }
}

function toggleToolbar() {
  toolbarVisible.value = !toolbarVisible.value;
}

function startDrag(event) {
  if (!current.value || scale.value <= 1) {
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
  if (props.images.length) {
    emit("close");
    return;
  }
  // 页签页面模式：关闭当前活动页签
  if (activeTab.value) {
    closeTab(activeTab.value.id);
  }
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

    // 本地隐藏 + 向上抛事件；页签页面模式再同步全局预览状态。
    const at = index.value;
    deletedKeys.value = [...deletedKeys.value, itemKey(item)];
    emit("delete", { item, index: at });
    if (!props.images.length) {
      removePreviewEntry(at);
    }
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
    <ScButton @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.space.folders") }}</ScButton>
  </div>

  <div v-else class="image-player" :class="{ fullscreen }" tabindex="0" @keydown="onKeydown">
    <div class="ip-top">
      <span class="ip-counter">（{{ index + 1 }} / {{ list.length }}）</span>
      <span class="ip-name" :title="current?.name">{{ current?.name }}</span>
      <button type="button" class="ip-close" :aria-label="$t('common.action.close')" @click="handleClose">
        <ScIcon name="close" />
      </button>
    </div>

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
          <button
            type="button"
            class="ip-zoom-level"
            :title="$t('viewer.image.reset')"
            @click="resetTransform"
          >
            {{ zoomPercent }}
          </button>
          <button
            type="button"
            class="ip-tool"
            :disabled="scale >= MAX_SCALE"
            :title="$t('viewer.image.zoomIn')"
            @click="zoom(1.2)"
          >
            <ScIcon name="zoom_in" />
          </button>
          <button
            type="button"
            class="ip-tool"
            :title="fullscreen ? $t('viewer.image.exitFullscreen') : $t('common.action.fullscreen')"
            @click="toggleFullscreen"
          >
            <ScIcon :name="fullscreen ? 'fullscreen_exit' : 'fullscreen'" />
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
          <span class="ip-sep"></span>
          <button
            type="button"
            class="ip-tool"
            :title="$t('viewer.image.setWallpaper')"
            @click="setWallpaper"
          >
            <ScIcon name="wallpaper" />
          </button>
          <button
            v-if="(fileMetaCaps.tags || fileMetaCaps.remark) && metaResId"
            type="button"
            class="ip-tool"
            :title="$t('files.meta.title')"
            @click="metaOpen = true"
          >
            <ScIcon name="label" />
          </button>
          <button
            v-if="metaResId"
            type="button"
            class="ip-tool"
            :title="$t('photo.action.info')"
            @click="photoInfoOpen = true"
          >
            <ScIcon name="info" />
          </button>
          <template v-if="canDelete">
            <span class="ip-sep"></span>
            <button
              type="button"
              class="ip-tool ip-tool-danger"
              :title="$t('common.action.delete')"
              :disabled="deleting"
              @click="deleteOpen = true"
            >
              <ScIcon name="delete" />
            </button>
          </template>
        </div>
      </div>
    </transition>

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

    <FileMetaDialog v-model:open="metaOpen" :res-ids="metaResId ? [metaResId] : []" :file-name="current?.name || ''" />
    <PhotoInfoDialog
      v-model:open="photoInfoOpen"
      :item="current"
      @view-city="(city) => { photoInfoOpen = false; requestCityFilter(city); goTo(PAGE_KEYS.photoLibrary); }"
      @view-person="() => { photoInfoOpen = false; requestPersonGroup(); goTo(PAGE_KEYS.photoLibrary); }"
      @locate-dir="() => { photoInfoOpen = false; goTo(PAGE_KEYS.devices); }"
    />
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
  position: fixed;
  inset: 0;
  z-index: 60;
  height: auto;
  min-height: 0;
  border-radius: 0;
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
  inset: 0;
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

.ip-tool:hover {
  background: rgba(255, 255, 255, 0.12);
}

.ip-tool:disabled {
  opacity: 0.35;
  cursor: not-allowed;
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
  min-width: 52px;
  padding: 4px 8px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: #cfd6e0;
  font-size: 12px;
  cursor: pointer;
}

.ip-zoom-level:hover {
  background: rgba(255, 255, 255, 0.1);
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
