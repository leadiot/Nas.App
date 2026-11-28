<!--
 * 首页（移动端）：对齐 Nas.Android HomeFragment。
 * 搜索栏 + 信息条轮播 + 快捷入口网格 + 「最近更新 / 最近看过」列表。
 * 数据来自信息条代理、同步日志与本地访问历史，打开文件时写入访问历史。
 -->
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import {
  accessHistoryList,
  homeTicker,
  syncLogList,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { formatShortTime } from "@/utils/format";
import { openDocSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";

// 原生 nas_cfg_entry 的 13 个种子入口；未实现的应用保留入口并提示。
const QUICK_ENTRIES = [
  { code: "text", icon: "file", titleKey: "quick.text", page: "docText" },
  { code: "image", icon: "file", titleKey: "quick.image", page: "docImage" },
  { code: "audio", icon: "music", titleKey: "quick.audio", page: "docAudio" },
  { code: "video", icon: "play", titleKey: "quick.video", page: "docVideo" },
  { code: "office", icon: "file", titleKey: "quick.office", page: "docOffice" },
  { code: "archive", icon: "folder", titleKey: "quick.archive", page: "docArchive" },
  { code: "notes", icon: "file", titleKey: "quick.notes", page: "notes" },
  { code: "contacts", icon: "avatar", titleKey: "quick.contacts" },
  { code: "sms", icon: "file", titleKey: "quick.sms" },
  { code: "gtd", icon: "check", titleKey: "quick.gtd", page: "gtd" },
  { code: "totp", icon: "lock", titleKey: "quick.totp" },
  { code: "music", icon: "music", titleKey: "quick.music" },
  { code: "more", icon: "more", titleKey: "quick.more" },
];

const DEFAULT_TICKER = [
  { key: "home.ticker.welcome", valueKey: "home.ticker.welcomeValue", icon: "nav-home" },
  { key: "home.ticker.storage", valueKey: "home.ticker.storageValue", icon: "folder" },
  { key: "home.ticker.sync", valueKey: "home.ticker.syncValue", icon: "refresh" },
];

const error = ref("");
const ticker = ref([]);
const activeDot = ref(0);
const tickerTrack = ref(null);
const tab = ref("saved");
const recent = ref([]);
const folders = ref([]);
const loading = ref(false);

const toastMode = usePageToast({ error });
const cards = computed(() =>
  ticker.value.length
    ? ticker.value
    : DEFAULT_TICKER.map((item) => ({
        label: t(item.key),
        value: t(item.valueKey),
        icon: item.icon,
      })),
);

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

function onTickerScroll(event) {
  const el = event.currentTarget;
  const first = el.firstElementChild;
  if (!first) {
    return;
  }
  const step = first.getBoundingClientRect().width + 12;
  activeDot.value = Math.min(cards.value.length - 1, Math.max(0, Math.round(el.scrollLeft / step)));
}

async function loadTicker() {
  try {
    const items = await homeTicker();
    if (Array.isArray(items) && items.length) {
      ticker.value = items.filter((item) => item.label || item.value || item.image).slice(0, 8);
    }
  } catch {
    // 离线时使用默认卡片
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
      <AppIcon name="file" class="search-icon" />
      <span class="search-hint">{{ $t("home.searchHint") }}</span>
    </button>

    <section class="ticker-section">
      <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
        <div v-for="(card, index) in cards" :key="index" class="ticker-card">
          <img v-if="card.image" :src="card.image" class="ticker-image" alt="" />
          <template v-else>
            <span class="ticker-icon-wrap"><AppIcon :name="card.icon || 'file'" /></span>
            <span class="ticker-copy">
              <span class="ticker-label">{{ card.label }}</span>
              <span class="ticker-value">{{ card.value }}</span>
            </span>
          </template>
        </div>
      </div>
      <div class="ticker-dots">
        <span
          v-for="(card, index) in cards"
          :key="index"
          class="ticker-dot"
          :class="{ active: index === activeDot }"
        />
      </div>
    </section>

    <section class="quick-card">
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

    <section class="recent-card">
      <div class="recent-tabs">
        <button
          type="button"
          class="recent-tab"
          :class="{ active: tab === 'saved' }"
          @click="switchTab('saved')"
        >
          {{ $t("home.tab.saved") }}
        </button>
        <button
          type="button"
          class="recent-tab"
          :class="{ active: tab === 'viewed' }"
          @click="switchTab('viewed')"
        >
          {{ $t("home.tab.viewed") }}
        </button>
      </div>

      <div v-if="recent.length" class="recent-list">
        <button
          v-for="(row, index) in recent"
          :key="row.id || index"
          type="button"
          class="recent-row"
          @click="openRecent(row)"
        >
          <span class="recent-icon"><AppIcon name="file" /></span>
          <span class="recent-copy">
            <span class="recent-name">{{ row.name }}</span>
            <span class="recent-meta">
              {{ row.displayPath || $t("files.file") }} · {{ formatShortTime(row.time) }}
            </span>
          </span>
          <AppIcon name="chevron-right" class="recent-arrow" />
        </button>
      </div>
      <p v-else class="recent-empty">{{ $t("home.recentEmpty") }}</p>
    </section>
  </div>
</template>

<style scoped>
.home {
  min-height: 100%;
  padding: 12px 14px 20px;
  background: var(--bg);
}

.search-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 38px;
  padding: 0 14px;
  border: none;
  border-radius: 19px;
  background: var(--panel);
  color: var(--muted);
  font-size: 14px;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
}

.search-icon {
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.search-hint {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ticker-section {
  margin-top: 12px;
}

.ticker-track {
  display: flex;
  gap: 12px;
  overflow-x: auto;
  scroll-snap-type: x mandatory;
  scrollbar-width: none;
}

.ticker-track::-webkit-scrollbar {
  display: none;
}

.ticker-card {
  display: flex;
  flex: none;
  align-items: center;
  gap: 12px;
  width: min(236px, 78vw);
  height: 72px;
  padding: 12px;
  overflow: hidden;
  border-radius: 12px;
  background: linear-gradient(135deg, var(--accent-soft), var(--panel));
  scroll-snap-align: start;
}

.ticker-image {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 12px;
}

.ticker-icon-wrap {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 10px;
  background: var(--panel);
  color: var(--accent);
}

.ticker-icon-wrap svg {
  width: 22px;
  height: 22px;
}

.ticker-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 4px;
}

.ticker-label {
  color: var(--muted);
  font-size: 12px;
}

.ticker-value {
  overflow: hidden;
  color: var(--text);
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ticker-dots {
  display: flex;
  justify-content: center;
  gap: 6px;
  margin-top: 8px;
}

.ticker-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border);
}

.ticker-dot.active {
  background: var(--accent);
}

.quick-card,
.recent-card {
  margin-top: 12px;
  border-radius: 12px;
  background: var(--panel);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
}

.quick-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px 4px;
  padding: 12px 8px;
}

.quick-entry {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 6px 2px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--text);
}

.quick-entry:active {
  background: var(--panel-alt);
}

.quick-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent);
}

.quick-icon svg {
  width: 22px;
  height: 22px;
}

.quick-name {
  max-width: 100%;
  overflow: hidden;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (min-width: 600px) {
  .quick-grid {
    grid-template-columns: repeat(6, 1fr);
  }
}

@media (min-width: 840px) {
  .quick-grid {
    grid-template-columns: repeat(8, 1fr);
  }
}

.recent-tabs {
  display: flex;
  gap: 20px;
  padding: 12px 14px 0;
  border-bottom: 1px solid var(--border);
}

.recent-tab {
  position: relative;
  padding: 0 0 10px;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 14px;
}

.recent-tab.active {
  color: var(--accent);
  font-weight: 600;
}

.recent-tab.active::after {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  height: 3px;
  border-radius: 2px;
  background: var(--accent);
  content: "";
}

.recent-list {
  padding: 4px 0;
}

.recent-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 10px 14px;
  border: none;
  background: transparent;
  text-align: left;
}

.recent-row:active {
  background: var(--panel-alt);
}

.recent-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 8px;
  background: var(--panel-alt);
  color: var(--accent);
}

.recent-icon svg {
  width: 20px;
  height: 20px;
}

.recent-copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 3px;
}

.recent-name {
  overflow: hidden;
  color: var(--text);
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.recent-meta {
  overflow: hidden;
  color: var(--muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.recent-arrow {
  width: 16px;
  height: 16px;
  color: var(--muted);
}

.recent-empty {
  margin: 0;
  padding: 32px 14px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}
</style>
