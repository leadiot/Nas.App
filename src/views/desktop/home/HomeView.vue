<!--
 * 首页（桌面）：对齐移动端首页的信息架构——信息条轮播 → 快捷入口 → 最近文件。
 * 数据链路与移动端共用：信息条代理、访问历史、同步日志、本地访问记录、快捷入口路由表。
 * 宽屏下快捷入口与最近文件左右分栏，窄屏上下堆叠，保持与移动端一致的浏览顺序。
 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import tickerBackup from "@/assets/home/img_ticker_backup.jpg";
import tickerMedia from "@/assets/home/img_ticker_media.jpg";
import tickerXibao from "@/assets/home/img_ticker_xibao.jpg";
import AppIcon from "@/components/AppIcon.vue";
import { accessHistoryList, homeTicker, remoteDownloadUrl, remoteMediaUrl, remoteText, syncLogList, textRead } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { loadFolderMap, normalizeKind, openHomeFile, recordAccess, resolveLocalPath } from "@/views/common/openFile";
import { QUICK_ENTRIES } from "@/views/common/quickEntries";
import ImageViewerView from "@/views/desktop/viewer/ImageViewerView.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";

const DEFAULT_TICKER = [
  { image: tickerXibao, fullImage: true },
  { image: tickerBackup, fullImage: true },
  { image: tickerMedia, fullImage: true },
];

const error = ref("");
const ticker = ref([]);
const activeDot = ref(0);
const tickerTrack = ref(null);
const tab = ref("viewed");
const recent = ref([]);
const folders = ref([]);
const loading = ref(false);

// 文件预览弹层（与公共空间 PublicView 一致）：图片 / 音频 / 视频 / 文本均在此弹层打开
const mediaUrls = reactive(new Map());
const viewer = ref(null);
const opening = ref(false);
const textContent = ref("");
const textName = ref("");
const textLoading = ref(false);

const toastMode = usePageToast({ error });
const cards = computed(() => (ticker.value.length ? ticker.value : DEFAULT_TICKER));

// 桌面端入口均带 page，直接 goTo；无 page 时给出不支持提示（预留兜底）
function openQuick(entry) {
  if (entry.page) {
    goTo(entry.page);
    return;
  }
  error.value = t("home.quickUnsupported");
}

function scrollTicker(index) {
  const el = tickerTrack.value;
  if (!el || !cards.value.length) {
    return;
  }
  const next = Math.min(cards.value.length - 1, Math.max(0, index));
  activeDot.value = next;
  el.scrollTo({ left: next * el.clientWidth, behavior: "smooth" });
}

function onTickerScroll(event) {
  const el = event.currentTarget;
  const first = el.firstElementChild;
  if (!first) {
    return;
  }
  const step = first.getBoundingClientRect().width;
  activeDot.value = Math.min(cards.value.length - 1, Math.max(0, Math.round(el.scrollLeft / step)));
}

function tickerImage(path) {
  const value = String(path ?? "").trim();
  if (!value || /^(https?:|data:|blob:|file:)/i.test(value)) {
    return value;
  }
  if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
    return value;
  }
  try {
    return convertFileSrc(value);
  } catch {
    return value;
  }
}

function onTickerImageError(index) {
  const item = ticker.value[index];
  if (!item) {
    return;
  }
  ticker.value[index] = item.label || item.value
    ? { ...item, image: "" }
    : { ...DEFAULT_TICKER[index % DEFAULT_TICKER.length] };
}

async function loadTicker() {
  try {
    const items = await homeTicker();
    if (Array.isArray(items) && items.length) {
      ticker.value = items
        .filter((item) => item.label || item.value || item.image)
        .slice(0, 8)
        .map((item) => ({
          ...item,
          image: tickerImage(item.image),
          fullImage: Boolean(item.image && !item.label && !item.value),
        }));
    }
  } catch {
    // 离线时保留内置宣传图
  }
}

async function loadRecent() {
  if (loading.value) {
    return;
  }
  loading.value = true;
  try {
    if (tab.value === "viewed") {
      const rows = await accessHistoryList(30);
      recent.value = (rows ?? []).map((row) => ({
        ...row,
        time: row.createTime,
        displayPath: row.path || row.realPath,
      }));
    } else {
      // 与移动端一致：最近更新取同步成功（handle=4, result=2）的最近 10 条
      const page = await syncLogList({ handle: 4, result: 2, page: 1, limit: 10 });
      recent.value = (page?.items ?? []).map((row) => ({
        resType: 0,
        resId: "",
        kind: row.kind,
        name: row.name,
        path: row.path,
        realPath: resolveLocalPath(row.path, row.folderId, folders.value),
        time: row.modifyTime || row.createTime,
        displayPath: row.path,
      }));
    }
    error.value = "";
  } catch (e) {
    error.value = String(e);
    recent.value = [];
  } finally {
    loading.value = false;
  }
}

function switchTab(next) {
  if (tab.value === next) {
    return;
  }
  tab.value = next;
  recent.value = [];
  loadRecent();
}

function isRemote(row) {
  return Number(row.resType ?? 0) === 1 || Boolean(row.resId);
}

function entryKey(row) {
  return isRemote(row) ? `r:${row.resId}` : `l:${row.realPath || row.path || row.name || ""}`;
}

// 远端图片走流式预览地址，音视频走下载地址；本地直接用文件路径（播放器内部 convertFileSrc）
async function ensureUrl(row, kind) {
  const key = `${entryKey(row)}:${kind}`;
  if (mediaUrls.has(key)) {
    return mediaUrls.get(key);
  }
  let url = "";
  try {
    if (isRemote(row) && row.resId) {
      url = kind === "image"
        ? await remoteMediaUrl(String(row.resId))
        : await remoteDownloadUrl(String(row.resId));
    } else {
      url = String(row.realPath || row.path || "");
    }
  } catch {
    url = "";
  }
  mediaUrls.set(key, url);
  return url;
}

const viewerImages = computed(() => {
  if (viewer.value?.kind !== "image") {
    return [];
  }
  return viewer.value.rows.map((row) => {
    const url = mediaUrls.get(`${entryKey(row)}:image`) || "";
    return isRemote(row) ? { name: row.name, url } : { name: row.name, path: url };
  });
});

const viewerSrc = computed(() => {
  const row = viewer.value?.rows[viewer.value?.index];
  if (!row) {
    return "";
  }
  return mediaUrls.get(`${entryKey(row)}:${viewer.value?.kind}`) || "";
});

async function loadText(row) {
  textLoading.value = true;
  textContent.value = "";
  textName.value = row.name;
  try {
    if (isRemote(row) && row.resId) {
      textContent.value = await remoteText(String(row.resId));
    } else {
      const file = await textRead(String(row.realPath || row.path));
      textContent.value = file?.content ?? "";
    }
  } catch (e) {
    error.value = String(e);
  } finally {
    textLoading.value = false;
  }
}

async function openMedia(row) {
  const kind = normalizeKind(row.kind, row.name);
  if (!kind) {
    return false;
  }
  if (opening.value) {
    return true;
  }
  opening.value = true;
  error.value = "";
  try {
    if (kind === "text") {
      viewer.value = { kind, rows: [row], index: 0 };
      await loadText(row);
      await recordAccess(row);
      return true;
    }

    if (kind === "image") {
      // 图片：兄弟列表取当前「最近」列表中的全部图片，支持弹层内翻页
      const rows = recent.value.filter((item) => normalizeKind(item.kind, item.name) === "image");
      const siblings = rows.length ? rows : [row];
      await Promise.all(siblings.map((item) => ensureUrl(item, "image")));
      const key = entryKey(row);
      const index = Math.max(0, siblings.findIndex((item) => entryKey(item) === key));
      viewer.value = { kind, rows: siblings, index };
    } else {
      // 音视频：弹层仅播放当前项，无需预取兄弟列表
      await ensureUrl(row, kind);
      viewer.value = { kind, rows: [row], index: 0 };
    }
    await recordAccess(row);
    return true;
  } catch (e) {
    error.value = String(e);
    viewer.value = null;
    return false;
  } finally {
    opening.value = false;
  }
}

function closeViewer() {
  viewer.value = null;
  textContent.value = "";
  textName.value = "";
  textLoading.value = false;
}

function onViewerKeydown(event) {
  if (event.key === "Escape" && viewer.value) {
    closeViewer();
  }
}

async function openRecent(row) {
  const previewed = await openMedia(row);
  if (!previewed) {
    await openHomeFile(row, folders.value);
  }
  if (tab.value === "viewed") {
    loadRecent();
  }
}

onMounted(async () => {
  document.addEventListener("keydown", onViewerKeydown);
  folders.value = await loadFolderMap();
  loadTicker();
  loadRecent();
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onViewerKeydown);
});

// KeepAlive 下每次回到首页刷新最近列表，保证外部打开的文件即时可见
onActivated(loadRecent);
</script>

<template>
  <div class="home">
    <section class="ticker-panel" :aria-label="$t('home.section.ticker')">
        <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
          <div v-for="(card, index) in cards" :key="index" class="ticker-card">
            <img
              v-if="card.image"
              :src="card.image"
              class="ticker-image"
              alt=""
              @error="onTickerImageError(index)"
            />
            <div v-if="card.image" class="ticker-shade" />
            <div v-if="!card.fullImage" class="ticker-content" :class="{ 'on-image': card.image }">
              <span class="ticker-icon-wrap"><AppIcon :name="card.icon || 'file'" /></span>
              <span class="ticker-copy">
                <span v-if="card.label" class="ticker-label">{{ card.label }}</span>
                <span v-if="card.value" class="ticker-value">{{ card.value }}</span>
              </span>
            </div>
          </div>
        </div>
        <div v-if="cards.length > 1" class="ticker-controls">
          <button
            type="button"
            class="ticker-arrow"
            :aria-label="$t('home.ticker.prev')"
            @click="scrollTicker(activeDot - 1)"
          >
            <AppIcon name="chevron-right" class="arrow-left" />
          </button>
          <div class="ticker-dots" aria-hidden="true">
            <button
              v-for="(_, index) in cards"
              :key="index"
              type="button"
              class="ticker-dot"
              :class="{ active: index === activeDot }"
              :aria-label="$t('home.ticker.go', { index: index + 1 })"
              @click="scrollTicker(index)"
            />
          </div>
          <button
            type="button"
            class="ticker-arrow"
            :aria-label="$t('home.ticker.next')"
            @click="scrollTicker(activeDot + 1)"
          >
            <AppIcon name="chevron-right" />
          </button>
        </div>
      </section>

      <div class="home-grid">
        <section class="panel quick-panel">
          <header class="panel-head">
            <h2>{{ $t("home.quick") }}</h2>
          </header>
          <div class="quick-grid">
            <button
              v-for="entry in QUICK_ENTRIES"
              :key="entry.code"
              type="button"
              class="quick-entry"
              @click="openQuick(entry)"
            >
              <span class="quick-icon"><AppIcon :name="entry.icon" /></span>
              <span class="quick-name">{{ $t(entry.titleKey) }}</span>
            </button>
          </div>
        </section>

        <section class="panel recent-panel">
          <header class="panel-head recent-head">
            <div>
              <h2>{{ $t("home.section.recent") }}</h2>
              <p>{{ $t("home.recent.hint") }}</p>
            </div>
            <div class="recent-tabs" role="tablist">
              <button
                type="button"
                role="tab"
                class="recent-tab"
                :class="{ active: tab === 'viewed' }"
                :aria-selected="tab === 'viewed'"
                @click="switchTab('viewed')"
              >
                {{ $t("home.tab.viewed") }}
              </button>
              <button
                type="button"
                role="tab"
                class="recent-tab"
                :class="{ active: tab === 'saved' }"
                :aria-selected="tab === 'saved'"
                @click="switchTab('saved')"
              >
                {{ $t("home.tab.saved") }}
              </button>
            </div>
          </header>

          <div v-if="!toastMode && error" class="notice">{{ error }}</div>

          <div v-if="loading" class="recent-placeholder">{{ $t("home.recent.loading") }}</div>
          <div v-else-if="!recent.length" class="recent-placeholder">
            <AppIcon name="file" class="placeholder-icon" />
            <p>{{ $t("home.recent.empty") }}</p>
          </div>
          <div v-else class="recent-list">
            <button
              v-for="(row, index) in recent"
              :key="row.id || index"
              type="button"
              class="recent-row"
              @click="openRecent(row)"
            >
              <span class="recent-icon"><AppIcon :name="fileIconName(row)" /></span>
              <span class="recent-copy">
                <span class="recent-name">{{ row.name }}</span>
                <span class="recent-path">{{ row.displayPath }}</span>
              </span>
              <span class="recent-time">{{ formatShortTime(row.time) }}</span>
              <AppIcon name="chevron-right" class="recent-arrow" />
            </button>
          </div>
        </section>
      </div>

      <div v-if="viewer" class="viewer-mask" @click.self="closeViewer">
        <div class="viewer-box">
          <div class="viewer-head">
            <!-- 图片查看器与文本查看器已内置文件名与工具栏，这里不再重复展示 -->
            <span v-if="viewer.kind !== 'image' && viewer.kind !== 'text'" class="viewer-title"
              :title="viewer.rows[viewer.index]?.name">
              {{ viewer.rows[viewer.index]?.name }}
            </span>
            <span v-else class="viewer-title"></span>
            <button type="button" class="btn" @click="closeViewer">
              {{ $t("common.close") }}
            </button>
          </div>

          <ImageViewerView v-if="viewer.kind === 'image'" class="viewer-player" :images="viewerImages"
            :default-index="viewer.index" />
          <div v-else-if="viewer.kind === 'text'" class="viewer-player text-stage">
            <p v-if="textLoading" class="viewer-loading">{{ $t("common.loading") }}</p>
            <TextViewerView v-else :text="textContent" :name="textName" />
          </div>
          <AudioPlayerView v-else-if="viewer.kind === 'audio'" class="viewer-player" :src="viewerSrc"
            :name="viewer.rows[viewer.index]?.name" />
          <VideoPlayerView v-else class="viewer-player" :src="viewerSrc"
            :name="viewer.rows[viewer.index]?.name" />
        </div>
      </div>
  </div>
</template>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

/* 通用面板 */
.panel,
.ticker-panel {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  overflow: hidden;
}

/* 信息条轮播：桌面加高，控制条沿用移动端的 dots 并补左右箭头 */
.ticker-panel {
  display: flex;
  flex-direction: column;
}

.ticker-track {
  display: flex;
  overflow-x: auto;
  overscroll-behavior-x: contain;
  scroll-snap-type: x mandatory;
  scrollbar-width: none;
}

.ticker-track::-webkit-scrollbar {
  display: none;
}

.ticker-card {
  position: relative;
  flex: 0 0 100%;
  height: 200px;
  overflow: hidden;
  background: var(--panel-alt);
  scroll-snap-align: start;
}

.ticker-image {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.ticker-shade {
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, transparent 30%, rgba(10, 16, 28, 0.55));
}

.ticker-content {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 14px;
  height: 100%;
  padding: 24px;
}

.ticker-content.on-image {
  align-items: flex-end;
  color: #fff;
}

.ticker-icon-wrap {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 52px;
  height: 52px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent);
}

.ticker-content.on-image .ticker-icon-wrap {
  background: rgba(255, 255, 255, 0.18);
  color: #fff;
}

.ticker-icon-wrap svg {
  width: 30px;
  height: 30px;
}

.ticker-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 4px;
}

.ticker-label {
  font-size: 12px;
  opacity: 0.85;
}

.ticker-value {
  overflow: hidden;
  font-size: 20px;
  font-weight: 700;
  line-height: 1.3;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ticker-controls {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 10px;
  border-top: 1px solid var(--border);
}

.ticker-arrow {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border: 1px solid var(--border);
  border-radius: 50%;
  background: var(--panel);
  color: var(--text-soft);
  cursor: pointer;
  transition: color 150ms ease, border-color 150ms ease;
}

.ticker-arrow:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.ticker-arrow svg {
  width: 16px;
  height: 16px;
}

.arrow-left {
  transform: rotate(180deg);
}

.ticker-dots {
  display: flex;
  align-items: center;
  gap: 6px;
}

.ticker-dot {
  width: 7px;
  height: 7px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--border);
  cursor: pointer;
  transition: background 150ms ease, transform 150ms ease;
}

.ticker-dot.active {
  background: var(--accent);
  transform: scale(1.25);
}

/* 快捷入口 + 最近文件：宽屏左右分栏，窄屏堆叠（与移动端浏览顺序一致） */
.home-grid {
  display: grid;
  grid-template-columns: minmax(300px, 0.85fr) minmax(0, 1.15fr);
  gap: 16px;
  align-items: start;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 18px;
  border-bottom: 1px solid var(--border);
}

.panel-head h2 {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.panel-head p {
  margin: 2px 0 0;
  color: var(--text-soft);
  font-size: 12px;
}

/* 快捷入口：复用移动端扁平 QUICK_ENTRIES，桌面按容器宽度自适应列数 */
.quick-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
  gap: 8px;
  padding: 14px;
}

.quick-entry {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 12px 6px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--text);
  cursor: pointer;
  transition: background 150ms ease, border-color 150ms ease, transform 150ms ease;
}

.quick-entry:hover {
  background: var(--hover);
  border-color: var(--accent-border);
  transform: translateY(-1px);
}

.quick-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: linear-gradient(135deg, var(--accent-soft), var(--accent-border));
  color: var(--accent);
}

.quick-icon svg {
  width: 26px;
  height: 26px;
}

.quick-name {
  max-width: 100%;
  overflow: hidden;
  font-size: 12px;
  line-height: 1.4;
  text-align: center;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 最近文件 */
.recent-head {
  align-items: center;
}

.recent-tabs {
  display: flex;
  gap: 4px;
  padding: 3px;
  border-radius: 6px;
  background: var(--panel-alt);
}

.recent-tab {
  padding: 5px 12px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text-soft);
  cursor: pointer;
  font-size: 12px;
  white-space: nowrap;
  transition: background 150ms ease, color 150ms ease;
}

.recent-tab.active {
  background: var(--panel);
  color: var(--accent);
  font-weight: 600;
}

.recent-list {
  max-height: 460px;
  overflow-y: auto;
}

.recent-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 54px;
  padding: 8px 18px;
  border: 0;
  background: transparent;
  color: var(--text);
  cursor: pointer;
  text-align: left;
  transition: background 150ms ease;
}

.recent-row + .recent-row {
  border-top: 1px solid var(--border);
}

.recent-row:hover {
  background: var(--hover);
}

.recent-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border-radius: 6px;
  background: var(--accent-soft);
  color: var(--accent);
}

.recent-icon svg {
  width: 20px;
  height: 20px;
}

.recent-copy {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  gap: 1px;
}

.recent-name,
.recent-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.recent-name {
  font-size: 13px;
}

.recent-path {
  color: var(--text-soft);
  font-size: 11px;
}

.recent-time {
  flex: none;
  color: var(--muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.recent-arrow {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--muted);
}

.recent-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 180px;
  padding: 24px;
  color: var(--text-soft);
  font-size: 13px;
}

.recent-placeholder p {
  margin: 0;
}

.placeholder-icon {
  width: 32px;
  height: 32px;
  color: var(--muted);
}

button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

@media (max-width: 1000px) {
  .home-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}

@media (prefers-reduced-motion: reduce) {
  .ticker-arrow,
  .ticker-dot,
  .quick-entry,
  .recent-tab,
  .recent-row {
    transition: none;
  }

  .ticker-track {
    scroll-behavior: auto;
  }
}

/* 图片预览弹层：与公共空间 PublicView 保持一致 */
.viewer-mask {
  position: fixed;
  inset: 0;
  z-index: 55;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.55);
}

.viewer-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: min(1100px, 94vw);
  height: min(820px, 88vh);
}

.viewer-head {
  display: flex;
  align-items: center;
  gap: 12px;
}

.viewer-title {
  flex: 1;
  overflow: hidden;
  color: #fff;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.viewer-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.text-stage {
  background: var(--panel);
  border-radius: 8px;
}

.viewer-loading {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 13px;
}
</style>
