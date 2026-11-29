<!--
 * 首页（移动端）：对齐 Nas.Android HomeFragment / fragment_home。
 * 搜索栏 + 信息条轮播 + 快捷入口网格 + 「最近看过 / 最近更新」列表。
 * 数据来自信息条代理、同步日志与本地访问历史，打开文件时写入访问历史。
 -->
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import tickerBackup from "@/assets/home/img_ticker_backup.jpg";
import tickerMedia from "@/assets/home/img_ticker_media.jpg";
import tickerXibao from "@/assets/home/img_ticker_xibao.jpg";
import AppIcon from "@/components/AppIcon.vue";
import {
  accessHistoryList,
  homeTicker,
  syncLogList,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { formatShortTime } from "@/utils/format";
import { openDocSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";
import { QUICK_ENTRIES } from "@/views/common/quickEntries";

const DEFAULT_TICKER = [
  { image: tickerXibao, fullImage: true },
  { image: tickerBackup, fullImage: true },
  { image: tickerMedia, fullImage: true },
];
const RECENT_ICONS = {
  [FILE_KIND.IMAGE]: "image",
  [FILE_KIND.AUDIO]: "doc-audio",
  [FILE_KIND.VIDEO]: "doc-video",
  [FILE_KIND.OFFICE]: "office",
};

const error = ref("");
const ticker = ref([]);
const activeDot = ref(0);
const tickerTrack = ref(null);
const tab = ref("viewed");
const recent = ref([]);
const folders = ref([]);
const loading = ref(false);

const toastMode = usePageToast({ error });
const cards = computed(() => ticker.value.length ? ticker.value : DEFAULT_TICKER);

// 首页搜索不限制分类（原生搜索页默认全部）
function openSearch() {
  openDocSearch(0);
  goTo("search");
}

function openQuick(entry) {
  if (entry.page) {
    goTo(entry.page);
    return;
  }
  error.value = t("home.quickUnsupported");
}

function recentIcon(row) {
  return RECENT_ICONS[Number(row.kind)] || "file";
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
          // Rust 缓存后返回本地绝对路径，Android WebView 必须转为 asset 协议。
          image: tickerImage(item.image),
          fullImage: Boolean(item.image && !item.label && !item.value),
        }));
    }
  } catch {
    // 离线时使用原生内置宣传图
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
      const page = await syncLogList({
        handle: 4,
        result: 2,
        page: 1,
        limit: 10,
      });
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

async function openRecent(row) {
  await openHomeFile(row, folders.value);
  if (tab.value === "viewed") {
    loadRecent();
  }
}

onMounted(async () => {
  folders.value = await loadFolderMap();
  loadTicker();
  loadRecent();
});

// KeepAlive 下每次回到首页刷新最近列表，保证外部打开的文件即时可见
onActivated(loadRecent);
</script>

<template>
  <div class="home">
    <button type="button" class="search-bar" @click="openSearch">
      <AppIcon name="search" class="search-icon" />
      <span class="search-hint">{{ $t("home.searchHint") }}</span>
    </button>

    <section class="ticker-panel home-card">
      <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
        <div v-for="(card, index) in cards" :key="index" class="ticker-card">
          <img
            v-if="card.image"
            :src="card.image"
            class="ticker-image"
            alt=""
            @error="onTickerImageError(index)"
          />
          <div v-if="!card.fullImage" class="ticker-content">
            <span class="ticker-icon-wrap"><AppIcon :name="card.icon || 'file'" /></span>
            <span class="ticker-copy">
              <span class="ticker-label">{{ card.label }}</span>
              <span class="ticker-value">{{ card.value }}</span>
            </span>
          </div>
        </div>
      </div>
      <div v-if="cards.length > 1" class="ticker-dots" aria-hidden="true">
        <span
          v-for="(card, index) in cards"
          :key="index"
          class="ticker-dot"
          :class="{ active: index === activeDot }"
        />
      </div>
    </section>

    <section class="quick-card home-card">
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

    <div class="recent-tabs">
      <button
        type="button"
        class="recent-tab"
        :class="{ active: tab === 'viewed' }"
        @click="switchTab('viewed')"
      >
        <span class="recent-tab-label">{{ $t("home.tab.viewed") }}</span>
        <span class="recent-tab-indicator" />
      </button>
      <button
        type="button"
        class="recent-tab"
        :class="{ active: tab === 'saved' }"
        @click="switchTab('saved')"
      >
        <span class="recent-tab-label">{{ $t("home.tab.saved") }}</span>
        <span class="recent-tab-indicator" />
      </button>
    </div>

    <section v-if="recent.length" class="recent-card home-card">
      <div class="recent-list">
        <button
          v-for="(row, index) in recent"
          :key="row.id || index"
          type="button"
          class="recent-row"
          @click="openRecent(row)"
        >
          <span class="recent-icon"><AppIcon :name="recentIcon(row)" /></span>
          <span class="recent-copy">
            <span class="recent-name">{{ row.name }}</span>
            <span class="recent-time">{{ formatShortTime(row.time) }}</span>
          </span>
          <AppIcon name="chevron-right" class="recent-arrow" />
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.home {
  --home-bg: #f7f7f7;
  --home-surface: #ffffff;
  --home-text: #525252;
  --home-secondary: #838383;
  --home-border: #e5e5e5;
  --home-primary: #1a68b8;
  --home-primary-50: #e0edf8;
  --home-primary-100: #b3d1ec;
  --home-pressed: rgba(26, 104, 184, 0.08);
  --home-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
  min-height: 100%;
  padding: 16px 16px 40px;
  background: var(--home-bg);
  color: var(--home-text);
}

/* 必须把整条选择器放进 :global，否则 scoped 编译会丢掉 .home，
   深色变量会落到 :root 上，被 .home 自身的浅色声明覆盖。 */
:global(:root[data-theme="dark"] .home) {
  --home-bg: #121212;
  --home-surface: #1e1e1e;
  --home-text: #e5e5e5;
  --home-secondary: #a3a3a3;
  --home-border: #404040;
  --home-pressed: rgba(255, 255, 255, 0.08);
  --home-shadow: 0 1px 3px rgba(0, 0, 0, 0.36);
}

.home-card,
.search-bar {
  border: 0;
  border-radius: 4px;
  background: var(--home-surface);
  box-shadow: var(--home-shadow);
}

.search-bar {
  display: flex;
  align-items: center;
  gap: 4px;
  width: 100%;
  height: 36px;
  margin-bottom: 8px;
  padding: 0 4px 0 8px;
  border-radius: 24px;
  color: var(--home-secondary);
  cursor: pointer;
  text-align: left;
}

.search-icon {
  flex: none;
  width: 24px;
  height: 24px;
}

.search-hint {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 14px;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ticker-panel {
  margin-bottom: 8px;
  padding: 8px;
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
  height: 72px;
  overflow: hidden;
  border-radius: 12px;
  background: var(--home-surface);
  scroll-snap-align: start;
}

.ticker-image {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.ticker-content {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  height: 100%;
  padding: 8px;
}

.ticker-icon-wrap {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 4px;
  border-radius: 8px;
  background: var(--home-primary-50);
  color: var(--home-primary);
}

.ticker-icon-wrap svg {
  width: 32px;
  height: 32px;
}

.ticker-copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  margin-left: 8px;
}

.ticker-label {
  color: var(--home-secondary);
  font-size: 10px;
  line-height: 14px;
  white-space: nowrap;
}

.ticker-value {
  overflow: hidden;
  color: var(--home-text);
  font-size: 14px;
  font-weight: 700;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ticker-dots {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 6px;
  margin-top: 8px;
}

.ticker-dot {
  width: 6px;
  height: 6px;
  margin: 0 4px;
  border-radius: 50%;
  background: var(--home-border);
}

.ticker-dot.active {
  background: var(--home-primary);
}

.quick-card {
  margin-bottom: 8px;
  padding: 8px;
}

.quick-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.quick-entry {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: center;
  padding: 4px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--home-text);
  cursor: pointer;
}

.quick-entry:active,
.recent-row:active {
  background: var(--home-pressed);
}

.quick-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 4px;
  border-radius: 12px;
  background: linear-gradient(135deg, var(--home-primary-50), var(--home-primary-100));
  color: var(--home-primary);
}

.quick-icon svg {
  width: 32px;
  height: 32px;
}

.quick-name {
  max-width: 100%;
  margin-top: 2px;
  overflow: hidden;
  font-size: 12px;
  line-height: 18px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (min-width: 600px) {
  .quick-grid {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }
}

@media (min-width: 840px) {
  .quick-grid {
    grid-template-columns: repeat(8, minmax(0, 1fr));
  }
}

.recent-tabs {
  display: flex;
  margin-bottom: 8px;
}

.recent-tab {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  align-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--home-secondary);
  cursor: pointer;
}

.recent-tab-label {
  padding: 8px 16px 4px;
  font-size: 14px;
  line-height: 21px;
  white-space: nowrap;
}

.recent-tab.active {
  color: var(--home-primary);
  font-weight: 700;
}

.recent-tab-indicator {
  width: 24px;
  height: 3px;
  margin-bottom: 4px;
  border-radius: 24px;
  background: var(--home-primary);
  visibility: hidden;
}

.recent-tab.active .recent-tab-indicator {
  visibility: visible;
}

.recent-list {
  overflow: hidden;
  border-radius: 4px;
}

.recent-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 52px;
  padding: 8px;
  border: 0;
  background: transparent;
  color: var(--home-text);
  cursor: pointer;
  text-align: left;
}

.recent-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 4px;
  border-radius: 8px;
  background: var(--home-primary-50);
  color: var(--home-primary);
}

.recent-icon svg {
  width: 28px;
  height: 28px;
}

.recent-copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
}

.recent-name,
.recent-time {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.recent-name {
  color: var(--home-text);
  font-size: 14px;
  line-height: 20px;
}

.recent-time {
  color: var(--home-secondary);
  font-size: 10px;
  line-height: 15px;
}

.recent-arrow {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--home-secondary);
}
</style>
