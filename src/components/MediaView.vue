<script setup>
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import PageShell from "@/components/PageShell.vue";
import { localHome, localList } from "@/api";

const props = defineProps({
  kind: {
    type: String,
    required: true,
  },
});

const KINDS = {
  image: {
    title: "tools.media.imageTitle",
    description: "tools.media.imageDescription",
    hint: "tools.media.imageHint",
    exts: ["jpg", "jpeg", "png", "bmp", "gif", "tiff", "tif", "webp", "svg", "avif"],
    empty: "tools.media.imageEmpty",
  },
  audio: {
    title: "tools.media.audioTitle",
    description: "tools.media.audioDescription",
    hint: "tools.media.audioHint",
    exts: ["mp3", "wav", "ogg", "m4a", "aac", "flac"],
    empty: "tools.media.audioEmpty",
  },
  video: {
    title: "tools.media.videoTitle",
    description: "tools.media.videoDescription",
    hint: "tools.media.videoHint",
    exts: ["mp4", "webm", "ogv", "mov", "mkv", "avi", "wmv", "flv"],
    empty: "tools.media.videoEmpty",
  },
};

const meta = computed(() => KINDS[props.kind] ?? KINDS.image);

const dir = ref("");
const parent = ref("");
const entries = ref([]);
const pathInput = ref("");
const loading = ref(false);
const error = ref("");
const selected = ref(null);

const scale = ref(1);
const rotation = ref(0);
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
const fullscreen = ref(false);
const loop = ref(false);

const viewport = ref(null);
const audioEl = ref(null);
const videoEl = ref(null);
let dragStart = null;

function extension(name) {
  const index = name.lastIndexOf(".");
  return index >= 0 ? name.slice(index + 1).toLowerCase() : "";
}

function isMedia(name) {
  return meta.value.exts.includes(extension(name));
}

const folders = computed(() => entries.value.filter((entry) => entry.isDir));
const mediaFiles = computed(() =>
  entries.value.filter((entry) => !entry.isDir && isMedia(entry.name)),
);

const mediaUrl = computed(() => {
  if (!selected.value) {
    return "";
  }

  try {
    return convertFileSrc(selected.value.path);
  } catch {
    return "";
  }
});

const imageIndex = computed(() => {
  if (!selected.value) {
    return -1;
  }

  return mediaFiles.value.findIndex((entry) => entry.path === selected.value.path);
});

const imageStyle = computed(() => ({
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${scale.value}) rotate(${rotation.value}deg)`,
}));

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function formatSize(bytes) {
  const value = Number(bytes ?? 0);
  if (!value) {
    return "";
  }
  if (value < 1024) {
    return `${value} B`;
  }
  if (value < 1024 * 1024) {
    return `${(value / 1024).toFixed(1)} KB`;
  }
  return `${(value / 1024 / 1024).toFixed(1)} MB`;
}

function resetTransform() {
  scale.value = 1;
  rotation.value = 0;
  panX.value = 0;
  panY.value = 0;
}

async function loadDir(path = "") {
  loading.value = true;
  error.value = "";
  selected.value = null;
  resetTransform();

  try {
    const result = await localList(path);
    dir.value = result.path;
    parent.value = result.parent;
    pathInput.value = result.path;
    entries.value = result.entries ?? [];

    if (props.kind === "image" && mediaFiles.value.length > 0) {
      openMedia(mediaFiles.value[0]);
    }
  } catch (e) {
    error.value = errorText(e);
    entries.value = [];
  } finally {
    loading.value = false;
  }
}

function openFolder(entry) {
  loadDir(entry.path);
}

function goUp() {
  if (parent.value) {
    loadDir(parent.value);
  }
}

function refresh() {
  loadDir(dir.value);
}

function openMedia(entry) {
  if (selected.value?.path === entry.path) {
    return;
  }

  selected.value = entry;
  resetTransform();
}

function stepImage(delta) {
  const list = mediaFiles.value;
  if (list.length === 0) {
    return;
  }

  const index = imageIndex.value;
  const next = (index + delta + list.length) % list.length;
  openMedia(list[next]);
}

function zoom(event) {
  if (!selected.value) {
    return;
  }

  const next = event.deltaY < 0 ? scale.value * 1.1 : scale.value / 1.1;
  scale.value = Math.min(8, Math.max(0.2, Number(next.toFixed(3))));
}

function startDrag(event) {
  if (!selected.value || scale.value <= 1) {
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

function rotate() {
  rotation.value = (rotation.value + 90) % 360;
}

function toggleFullscreen() {
  fullscreen.value = !fullscreen.value;
}

async function playCurrent() {
  await nextTick();
  const element = props.kind === "audio" ? audioEl.value : videoEl.value;
  if (element) {
    element.play().catch(() => {});
  }
}

watch(mediaUrl, (value) => {
  if (value) {
    playCurrent();
  }
});

onMounted(async () => {
  let home = "";
  try {
    home = await localHome();
  } catch {
    home = "";
  }

  await loadDir(home);
});
</script>

<template>
  <PageShell :title="$t(meta.title)" :description="$t(meta.description)">
    <template #actions>
      <button type="button" class="btn" :disabled="!parent" @click="goUp">{{ $t("common.up") }}</button>
      <button type="button" class="btn" :disabled="loading" @click="refresh">{{ $t("common.refresh") }}</button>
    </template>

    <div class="media-toolbar">
      <input
        v-model="pathInput"
        class="input"
        :placeholder="$t('tools.media.pathPlaceholder')"
        @keyup.enter="loadDir(pathInput)"
      />
      <button type="button" class="btn" :disabled="loading" @click="loadDir(pathInput)">{{ $t("common.open") }}</button>
      <span class="media-hint">{{ $t(meta.hint) }}</span>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>

    <div class="media-layout">
      <aside class="media-side">
        <p v-if="loading" class="media-empty">{{ $t("common.loading") }}</p>
        <p v-else-if="folders.length === 0 && mediaFiles.length === 0" class="media-empty">
          {{ $t("tools.media.emptyDir") }}
        </p>
        <template v-else>
          <button
            v-for="entry in folders"
            :key="entry.path"
            type="button"
            class="media-item folder"
            @click="openFolder(entry)"
          >
            <span class="media-name">{{ entry.name }}</span>
            <span class="media-size">{{ $t("tools.media.folder") }}</span>
          </button>
          <button
            v-for="entry in mediaFiles"
            :key="entry.path"
            type="button"
            class="media-item"
            :class="{ active: selected?.path === entry.path }"
            @click="openMedia(entry)"
          >
            <span class="media-name">{{ entry.name }}</span>
            <span class="media-size">{{ formatSize(entry.size) }}</span>
          </button>
        </template>
        <p class="media-count">{{ $t("tools.media.count", { dirs: folders.length, files: mediaFiles.length }) }}</p>
      </aside>

      <section class="media-stage" :class="{ fullscreen }">
        <div class="stage-head">
          <span class="stage-title">{{ selected?.name || $t(meta.empty) }}</span>
          <div class="stage-actions">
            <template v-if="props.kind === 'image'">
              <button type="button" class="btn" :disabled="mediaFiles.length < 2" @click="stepImage(-1)">
                {{ $t("tools.media.prev") }}
              </button>
              <button type="button" class="btn" :disabled="mediaFiles.length < 2" @click="stepImage(1)">
                {{ $t("tools.media.next") }}
              </button>
              <button type="button" class="btn" :disabled="!selected" @click="scale = Math.max(0.2, scale / 1.2)">
                {{ $t("tools.media.zoomOut") }}
              </button>
              <button type="button" class="btn" :disabled="!selected" @click="scale = Math.min(8, scale * 1.2)">
                {{ $t("tools.media.zoomIn") }}
              </button>
              <button type="button" class="btn" :disabled="!selected" @click="rotate">{{ $t("tools.media.rotate") }}</button>
              <button type="button" class="btn" :disabled="!selected" @click="resetTransform">{{ $t("tools.media.reset") }}</button>
              <button type="button" class="btn" @click="toggleFullscreen">
                {{ fullscreen ? $t("tools.media.exitFullscreen") : $t("tools.media.fullscreen") }}
              </button>
            </template>
            <label v-else-if="props.kind === 'audio'" class="media-loop">
              <input v-model="loop" type="checkbox" />
              {{ $t("tools.media.loop") }}
            </label>
          </div>
        </div>

        <div
          v-if="props.kind === 'image'"
          ref="viewport"
          class="image-viewport"
          :class="{ dragging }"
          @wheel.prevent="zoom"
          @pointerdown="startDrag"
          @pointermove="moveDrag"
          @pointerup="endDrag"
          @pointercancel="endDrag"
        >
          <img
            v-if="selected"
            :src="mediaUrl"
            :style="imageStyle"
            :alt="selected.name"
            draggable="false"
            @dragstart.prevent
          />
          <p v-else class="stage-empty">{{ $t(meta.empty) }}</p>
        </div>

        <div v-else class="player">
          <template v-if="selected">
            <audio v-if="props.kind === 'audio'" ref="audioEl" :src="mediaUrl" :loop="loop" controls />
            <video v-else ref="videoEl" :src="mediaUrl" controls />
          </template>
          <p v-else class="stage-empty">{{ $t(meta.empty) }}</p>
        </div>
      </section>
    </div>
  </PageShell>
</template>

<style scoped>
.media-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
}

.media-toolbar .input {
  flex: 1;
  min-width: 0;
}

.media-hint {
  flex: none;
  font-size: 12px;
  color: var(--muted);
}

.media-layout {
  display: flex;
  gap: 16px;
  height: calc(100vh - 250px);
  min-height: 380px;
}

.media-side {
  display: flex;
  flex-direction: column;
  width: 300px;
  flex: none;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow-y: auto;
}

.media-empty {
  padding: 32px 12px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.media-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  width: 100%;
  padding: 9px 12px;
  border: none;
  border-bottom: 1px solid var(--border);
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.media-item:hover {
  background: #eef1f6;
}

.media-item.active {
  background: var(--accent-soft);
}

.media-item.folder .media-name {
  color: var(--accent);
}

.media-name {
  overflow: hidden;
  font-size: 13px;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.media-size {
  flex: none;
  font-size: 11px;
  color: var(--muted);
}

.media-count {
  margin-top: auto;
  padding: 8px 12px;
  border-top: 1px solid var(--border);
  color: var(--muted);
  font-size: 12px;
}

.media-stage {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
}

.media-stage.fullscreen {
  position: fixed;
  inset: 0;
  z-index: 60;
  border: none;
  border-radius: 0;
}

.stage-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  flex-wrap: wrap;
}

.stage-title {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.stage-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.media-loop {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text-soft);
}

.image-viewport {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
  background: #1f2430;
  overflow: hidden;
  touch-action: none;
  cursor: grab;
}

.image-viewport.dragging {
  cursor: grabbing;
}

.image-viewport img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transition: transform 0.12s ease-out;
}

.player {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
  padding: 16px;
  background: #1f2430;
}

.player audio {
  width: 100%;
  max-width: 520px;
}

.player video {
  width: 100%;
  max-height: 100%;
  background: #000000;
}

.stage-empty {
  color: #b9c0cc;
  font-size: 13px;
}
</style>
