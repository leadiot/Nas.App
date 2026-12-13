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
import ScCard from "@/components/ScCard.vue";
import ScIcon from "@/components/ScIcon.vue";
import {
  accessHistoryList,
  homeTicker,
  syncLogList,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText, formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { openDocSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";
import { QUICK_ENTRIES } from "@/views/common/quickEntries";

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

usePageToast({ error });
const cards = computed(() => ticker.value.length ? ticker.value : DEFAULT_TICKER);

// 首页搜索不限制分类（原生搜索页默认全部）
function openSearch() {
  openDocSearch(0);
  goTo(PAGE_KEYS.search);
}

function openQuick(entry) {
  if (entry.page) {
    goTo(entry.page);
    return;
  }
  error.value = t("home.quickUnsupported");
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
    error.value = errorText(e);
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
  <div class="mobile-page home">
    <button type="button" class="search-bar" @click="openSearch">
      <ScIcon name="search" class="search-icon" />
      <span class="search-hint">{{ $t("home.searchHint") }}</span>
    </button>

    <ScCard flush class="ticker-panel">
      <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
        <div v-for="(card, index) in cards" :key="index" class="ticker-card">
          <img v-if="card.image" :src="card.image" class="ticker-image" alt="" @error="onTickerImageError(index)" />
          <div v-if="!card.fullImage" class="ticker-content">
            <span class="ticker-icon-wrap">
              <ScIcon :name="card.icon || 'file'" />
            </span>
            <span class="ticker-copy">
              <span class="ticker-label">{{ card.label }}</span>
              <span class="ticker-value">{{ card.value }}</span>
            </span>
          </div>
        </div>
      </div>
      <div v-if="cards.length > 1" class="ticker-dots" aria-hidden="true">
        <span v-for="(card, index) in cards" :key="index" class="ticker-dot" :class="{ active: index === activeDot }" />
      </div>
    </ScCard>

    <ScCard flush class="quick-card">
      <div class="quick-grid">
        <button v-for="entry in QUICK_ENTRIES" :key="entry.code" type="button" class="quick-entry"
          @click="openQuick(entry)">
          <span class="quick-icon">
            <ScIcon :name="entry.icon" />
          </span>
          <span class="quick-name">{{ $t(entry.titleKey) }}</span>
        </button>
      </div>
    </ScCard>

    <div class="recent-tabs">
      <button type="button" class="recent-tab" :class="{ active: tab === 'viewed' }" @click="switchTab('viewed')">
        <span class="recent-tab-label">{{ $t("home.tab.viewed") }}</span>
        <span class="recent-tab-indicator" />
      </button>
      <button type="button" class="recent-tab" :class="{ active: tab === 'saved' }" @click="switchTab('saved')">
        <span class="recent-tab-label">{{ $t("home.tab.saved") }}</span>
        <span class="recent-tab-indicator" />
      </button>
    </div>

    <ScCard v-if="recent.length" flush class="recent-card">
      <div class="recent-list">
        <button v-for="(row, index) in recent" :key="row.id || index" type="button" class="recent-row"
          @click="openRecent(row)">
          <span class="cell-icon">
            <ScIcon :name="fileIconName(row)" />
          </span>
          <span class="cell-body">
            <span class="cell-title">{{ row.name }}</span>
            <span class="cell-sub">{{ formatShortTime(row.time) }}</span>
          </span>
          <ScIcon name="chevron-right" class="ap-arrow" />
        </button>
      </div>
    </ScCard>
  </div>
</template>

<style scoped>
.home {
  padding: 16px 16px;
}

.home-card,
.search-bar {
  border: 0;
  border-radius: 4px;
  background: var(--panel);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
}

/* 深色下只需加深阴影，其余取值由全局变量按主题解析 */
:global(:root[data-theme="dark"] .home) .home-card,
:global(:root[data-theme="dark"] .home) .search-bar {
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.36);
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
  color: var(--text-soft);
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

/* ScCard flush 会把 padding 置 0，这里用 .home 前缀提高优先级，
   让面板保留原有的 8px 内边距（与 ScCard 的 scoped 规则解耦，不依赖 CSS 顺序）。 */
.home .ticker-panel {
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
  background: var(--panel);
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
  background: var(--accent-soft);
  color: var(--accent);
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
  color: var(--text-soft);
  font-size: 10px;
  line-height: 14px;
  white-space: nowrap;
}

.ticker-value {
  overflow: hidden;
  color: var(--text);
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
  background: var(--border);
}

.ticker-dot.active {
  background: var(--accent);
}

.home .quick-card {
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
  color: var(--text);
  cursor: pointer;
}

.quick-entry:active,
.recent-row:active {
  background: var(--hover);
}

.quick-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 4px;
  border-radius: 12px;
  background: linear-gradient(135deg, var(--accent-soft), var(--accent-border));
  color: var(--accent);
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
  color: var(--text-soft);
  cursor: pointer;
}

.recent-tab-label {
  padding: 8px 16px 4px;
  font-size: 14px;
  line-height: 21px;
  white-space: nowrap;
}

.recent-tab.active {
  color: var(--accent);
  font-weight: 700;
}

.recent-tab-indicator {
  width: 24px;
  height: 3px;
  margin-bottom: 4px;
  border-radius: 24px;
  background: var(--accent);
  visibility: hidden;
}

.recent-tab.active .recent-tab-indicator {
  visibility: visible;
}

.home .recent-card {
  padding: 8px;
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
  color: var(--text);
  cursor: pointer;
  text-align: left;
}
</style>
