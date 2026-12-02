<!--
 * 首页（桌面）：对齐移动端首页的信息架构，按桌面宽屏重排为工作台。
 * 搜索入口 + 信息条轮播 + 分组快捷入口 + 最近文件。
 * 数据链路与移动端共用：信息条代理、访问历史、同步日志、本地访问记录。
 -->
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import tickerBackup from "@/assets/home/img_ticker_backup.jpg";
import tickerMedia from "@/assets/home/img_ticker_media.jpg";
import tickerXibao from "@/assets/home/img_ticker_xibao.jpg";
import AppIcon from "@/components/AppIcon.vue";
import PageShell from "@/components/PageShell.vue";
import { accessHistoryList, homeTicker, syncLogList } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { formatShortTime } from "@/utils/format";
import { openDocSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";

// 桌面端只暴露已注册到侧边菜单的页面，避免快捷入口跳到移动端专属页。
const QUICK_GROUPS = [
  {
    titleKey: "menu.group.sync",
    items: [
      { icon: "nav-folders", titleKey: "menu.folders", page: PAGE_KEYS.folders },
      { icon: "refresh", titleKey: "menu.sync", page: PAGE_KEYS.sync },
      { icon: "list", titleKey: "menu.logs", page: PAGE_KEYS.logs },
    ],
  },
  {
    titleKey: "menu.group.remote",
    items: [
      { icon: "device", titleKey: "menu.devices", page: PAGE_KEYS.devices },
      { icon: "folder", titleKey: "menu.public", page: PAGE_KEYS.public },
      { icon: "lock", titleKey: "menu.secret", page: PAGE_KEYS.secret },
      { icon: "trash", titleKey: "menu.trash", page: PAGE_KEYS.trash },
    ],
  },
  {
    titleKey: "menu.group.tools",
    items: [
      { icon: "app-notes", titleKey: "menu.notes", page: PAGE_KEYS.notes },
      { icon: "app-gtd", titleKey: "menu.gtd", page: PAGE_KEYS.gtd },
    ],
  },
  {
    titleKey: "menu.group.system",
    items: [
      { icon: "columns", titleKey: "menu.settings", page: PAGE_KEYS.settings },
      { icon: "globe", titleKey: "menu.about", page: PAGE_KEYS.about },
    ],
  },
];

const DEFAULT_TICKER = [
  { image: tickerXibao, fullImage: true },
  { image: tickerBackup, fullImage: true },
  { image: tickerMedia, fullImage: true },
];
const RECENT_ICONS = {
  [FILE_KIND.IMAGE]: "image",
  [FILE_KIND.AUDIO]: "doc-audio",
  [FILE_KIND.VIDEO]: "doc-video",
  [FILE_KIND.OFFICE]: "doc-office",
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
const cards = computed(() => (ticker.value.length ? ticker.value : DEFAULT_TICKER));

function openSearch() {
  openDocSearch(0);
  goTo(PAGE_KEYS.search);
}

function recentIcon(row) {
  return RECENT_ICONS[Number(row.kind)] || "file";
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
      const page = await syncLogList({ handle: 4, result: 2, page: 1, limit: 30 });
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

onActivated(loadRecent);
</script>

<template>
  <PageShell :title="$t('home.title')" :description="$t('home.description')">
    <div class="dashboard">
      <section class="hero">
        <div class="hero-copy">
          <p class="hero-eyebrow">{{ $t("home.hero.eyebrow") }}</p>
          <h2 class="hero-title">{{ $t("home.hero.title") }}</h2>
          <p class="hero-subtitle">{{ $t("home.hero.subtitle") }}</p>
          <button type="button" class="hero-search" @click="openSearch">
            <AppIcon name="search" class="hero-search-icon" />
            <span class="hero-search-hint">{{ $t("home.searchHint") }}</span>
            <span class="hero-search-enter">{{ $t("home.search.go") }}</span>
          </button>
        </div>

        <div class="hero-ticker" :aria-label="$t('home.section.ticker')">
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
              <div class="ticker-content" :class="{ 'on-image': card.image }">
                <span v-if="card.label" class="ticker-label">{{ card.label }}</span>
                <span v-if="card.value" class="ticker-value">{{ card.value }}</span>
                <span v-else class="ticker-value">{{ $t("home.hero.title") }}</span>
              </div>
            </div>
          </div>
          <div class="ticker-controls">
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
                v-for="(card, index) in cards"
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
        </div>
      </section>

      <section class="panel quick-panel">
        <header class="panel-head">
          <div>
            <h2>{{ $t("home.quick") }}</h2>
            <p>{{ $t("home.quick.hint") }}</p>
          </div>
        </header>
        <div class="quick-groups">
          <div v-for="group in QUICK_GROUPS" :key="group.titleKey" class="quick-group">
            <h3 class="quick-group-title">{{ $t(group.titleKey) }}</h3>
            <div class="quick-grid">
              <button
                v-for="entry in group.items"
                :key="entry.page"
                type="button"
                class="quick-tile"
                @click="goTo(entry.page)"
              >
                <span class="quick-icon"><AppIcon :name="entry.icon" /></span>
                <span class="quick-name">{{ $t(entry.titleKey) }}</span>
                <AppIcon name="chevron-right" class="quick-arrow" />
              </button>
            </div>
          </div>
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
                <span class="recent-icon"><AppIcon :name="recentIcon(row)" /></span>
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
  </PageShell>
</template>

<style scoped>
.dashboard {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

/* 顶部：标题区与轮播并排，宽屏下形成节奏对比 */
.hero {
  display: grid;
  grid-template-columns: minmax(260px, 0.9fr) minmax(320px, 1.1fr);
  gap: 18px;
  align-items: stretch;
}

.hero-copy,
.hero-ticker,
.panel {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  overflow: hidden;
}

.hero-copy {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 8px;
  padding: 28px;
  background: linear-gradient(135deg, var(--accent-soft), var(--panel) 72%);
}

.hero-eyebrow {
  margin: 0;
  color: var(--accent);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.14em;
  text-transform: uppercase;
}

.hero-title {
  margin: 0;
  font-size: clamp(22px, 2.2vw, 30px);
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.25;
}

.hero-subtitle {
  margin: 0 0 8px;
  max-width: 42ch;
  color: var(--text-soft);
  font-size: 13px;
  line-height: 1.6;
}

.hero-search {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  max-width: 420px;
  min-height: 46px;
  padding: 0 12px;
  border: 1px solid var(--accent-border);
  border-radius: calc(var(--radius) - 2px);
  background: var(--panel);
  color: var(--text-soft);
  cursor: pointer;
  text-align: left;
  transition: border-color 150ms ease, transform 150ms ease;
}

.hero-search:hover {
  border-color: var(--accent);
  transform: translateY(-1px);
}

.hero-search-icon {
  flex: none;
  width: 20px;
  height: 20px;
  color: var(--accent);
}

.hero-search-hint {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hero-search-enter {
  flex: none;
  padding: 2px 8px;
  border-radius: 4px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 11px;
}

/* 轮播 */
.hero-ticker {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 240px;
}

.ticker-track {
  display: flex;
  flex: 1;
  overflow-x: auto;
  overscroll-behavior-x: contain;
  scroll-behavior: smooth;
  scroll-snap-type: x mandatory;
  scrollbar-width: none;
}

.ticker-track::-webkit-scrollbar {
  display: none;
}

.ticker-card {
  position: relative;
  flex: 0 0 100%;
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
  background: linear-gradient(180deg, transparent 35%, rgba(10, 16, 28, 0.7));
}

.ticker-content {
  position: relative;
  z-index: 1;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 4px;
  height: 100%;
  padding: 20px;
  color: var(--text);
}

.ticker-content.on-image {
  color: #fff;
}

.ticker-label {
  font-size: 12px;
  opacity: 0.85;
}

.ticker-value {
  font-size: 18px;
  font-weight: 700;
  line-height: 1.3;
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
  width: 26px;
  height: 26px;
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

.panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 18px;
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

/* 快捷入口 */
.quick-groups {
  display: flex;
  flex-direction: column;
}

.quick-group {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  gap: 12px;
  align-items: center;
  padding: 12px 18px;
}

.quick-group + .quick-group {
  border-top: 1px solid var(--border);
}

.quick-group-title {
  margin: 0;
  color: var(--text-soft);
  font-size: 12px;
  font-weight: 600;
}

.quick-grid {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: 8px;
}

.quick-tile {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  min-height: 44px;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: var(--panel-alt);
  color: var(--text);
  cursor: pointer;
  text-align: left;
  transition: border-color 150ms ease, transform 150ms ease;
}

.quick-tile:hover {
  border-color: var(--accent-border);
  transform: translateY(-1px);
}

.quick-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 6px;
  background: var(--accent-soft);
  color: var(--accent);
}

.quick-icon svg {
  width: 18px;
  height: 18px;
}

.quick-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 12px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.quick-arrow {
  flex: none;
  width: 14px;
  height: 14px;
  color: var(--muted);
  opacity: 0;
  transition: opacity 150ms ease;
}

.quick-tile:hover .quick-arrow {
  opacity: 1;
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
  max-height: 420px;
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

@media (max-width: 960px) {
  .hero {
    grid-template-columns: minmax(0, 1fr);
  }

  .quick-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .quick-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .quick-group {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .hero-search,
  .ticker-arrow,
  .ticker-dot,
  .quick-tile,
  .quick-arrow,
  .recent-tab,
  .recent-row {
    transition: none;
  }

  .ticker-track {
    scroll-behavior: auto;
  }
}
</style>
