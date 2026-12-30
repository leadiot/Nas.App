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
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import {
  accessHistoryList,
  homeTicker,
  syncLogList,
} from "@/api";
import { useQuickEntries } from "@/composables/useQuickEntries";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText, formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { openDocSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";
import { MORE_ENTRY } from "@/views/common/appCatalog";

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

// 最近看过 / 最近更新：ScSegmented 只管显示与选中，切换后的重新加载留在页面
const tabs = [
  { key: "viewed", labelKey: "home.tab.viewed" },
  { key: "saved", labelKey: "home.tab.saved" },
];

usePageToast({ error });
const cards = computed(() => ticker.value.length ? ticker.value : DEFAULT_TICKER);

// 快捷入口个性化：排序与管理统一收敛到「全部应用」页；首页仅展示前 12 项
const { load: loadQuick, resolveEntries } = useQuickEntries();
const quickEntries = computed(() => resolveEntries());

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
  error.value = t("home.search.quickUnsupported");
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

// ScSegmented 的 @change 仅在实际切换时触发（同项不触发），此时 v-model 已更新 tab
function onTabChange() {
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
  loadQuick();
});

// KeepAlive 下每次回到首页刷新最近列表与快捷入口频次
onActivated(() => {
  loadRecent();
  loadQuick(true);
});
</script>

<template>
  <div class="home-page">
    <button type="button" class="search-bar" @click="openSearch">
      <ScIcon name="search" :size="24" />
      <span class="search-hint">{{ $t("home.search.hint") }}</span>
    </button>

    <ScCard flush class="ticker-panel">
      <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
        <div v-for="(card, index) in cards" :key="index" class="ticker-card">
          <img v-if="card.image" :src="card.image" class="ticker-image" alt="" @error="onTickerImageError(index)" />
          <div v-if="!card.fullImage" class="ticker-content">
            <span class="ticker-icon-wrap">
              <ScIcon :name="card.icon || 'draft'" />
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
      <header class="panel-head">
        <h2>{{ $t("home.section.quick") }}</h2>
        <div class="panel-actions">
          <ScButton type="primary" variant="text" size="small" :title="$t('quick.more.desc')"
            @click="openQuick(MORE_ENTRY)">
            {{ $t("common.action.more") }}
            <ScIcon name="chevron_right" :size="14" />
          </ScButton>
        </div>
      </header>
      <div class="quick-grid">
        <button v-for="entry in quickEntries" :key="entry.code" type="button" class="quick-entry"
          @click="openQuick(entry)">
          <span class="quick-icon">
            <ScIcon :name="entry.icon" />
          </span>
          <span class="quick-name">{{ $t(entry.titleKey) }}</span>
        </button>
      </div>
    </ScCard>

    <div class="recent-header">
      <ScSegmented v-model="tab" :items="tabs" :aria-label="$t('home.section.recent')" @change="onTabChange" />
    </div>

    <ScCard v-if="recent.length" flush class="recent-card">
      <ScList :divided="false">
        <ScListItem v-for="(row, index) in recent" :key="row.id || index" :title="row.name"
          :subtitle="formatShortTime(row.time)" @click="openRecent(row)">
          <template #icon>
            <ScIcon :name="fileIconName(row)" />
          </template>
        </ScListItem>
      </ScList>
    </ScCard>

  </div>
</template>

<style scoped>
.search-bar {
  border: 0;
  border-radius: 4px;
  background: var(--panel);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
}

:root[data-theme="dark"] .search-bar {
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
  background: var(--panel);
  scroll-snap-align: start;
}

.ticker-image {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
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
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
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
  background: var(--sc-primary);
}

.quick-card {
  margin-bottom: 8px;
  padding: 8px;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 4px;
  padding: 2px 4px 8px;
  border-bottom: 1px solid var(--border);
}

.panel-head h2 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.panel-actions {
  display: flex;
  align-items: center;
  gap: 2px;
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

.quick-entry:active {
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
  background: linear-gradient(135deg, var(--sc-primary-soft), var(--sc-primary-border));
  color: var(--sc-primary);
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

.recent-header {
  display: flex;
  flex-direction: column;
  align-items: center;
}

.recent-header :deep(.sc-segmented) {
  align-self: center;
}

.recent-card {
  margin-top: 8px;
  padding: 8px;
}
</style>
