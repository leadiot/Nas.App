<!--
 * 首页（桌面）：对齐移动端首页的信息架构——搜索栏 → 信息条轮播 → 快捷入口 → 最近文件。
 * 数据链路与移动端共用：信息条代理、访问历史、同步日志、本地访问记录、快捷入口路由表。
 * 宽屏下快捷入口与最近文件左右分栏，窄屏上下堆叠，保持与移动端一致的浏览顺序。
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
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { formatShortTime } from "@/utils/format";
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

const toastMode = usePageToast({ error });
const cards = computed(() => (ticker.value.length ? ticker.value : DEFAULT_TICKER));

// 首页搜索不限制分类（与移动端一致，原生搜索页默认全部）
function openSearch() {
  openDocSearch(0);
  goTo(PAGE_KEYS.search);
}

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
  <PageShell :title="$t('home.title')" :description="$t('home.description')">
    <div class="home">
      <button type="button" class="search-bar" @click="openSearch">
        <AppIcon name="search" class="search-icon" />
        <span class="search-hint">{{ $t("home.searchHint") }}</span>
        <span class="search-enter">{{ $t("home.search.go") }}</span>
      </button>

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
    </div>
  </PageShell>
</template>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

/* 搜索栏：移动端同款胶囊，桌面加高并补「搜索」入口徽标 */
.search-bar {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 46px;
  padding: 0 14px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--panel);
  color: var(--text-soft);
  cursor: pointer;
  text-align: left;
  transition: border-color 150ms ease, box-shadow 150ms ease;
}

.search-bar:hover {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.search-icon {
  flex: none;
  width: 20px;
  height: 20px;
  color: var(--accent);
}

.search-hint {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-enter {
  flex: none;
  padding: 3px 10px;
  border-radius: 6px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 11px;
  font-weight: 600;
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
  .search-bar,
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
</style>
