<!--
 * 首页（桌面）：对齐移动端首页的信息架构——信息条轮播 → 快捷入口 → 最近文件。
 * 数据链路与移动端共用：信息条代理、访问历史、同步日志、本地访问记录、快捷入口路由表。
 * 宽屏下快捷入口与最近文件左右分栏，窄屏上下堆叠，保持与移动端一致的浏览顺序。
 -->
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import tickerBackup from "@/assets/home/img_ticker_backup.jpg";
import tickerMedia from "@/assets/home/img_ticker_media.jpg";
import tickerXibao from "@/assets/home/img_ticker_xibao.jpg";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScCard from "@/components/ScCard.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import { accessHistoryList, homeTicker, syncLogList } from "@/api";
import { useQuickEntries } from "@/composables/useQuickEntries";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { errorText, formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { loadFolderMap, normalizeKind, openHomeFile, recordAccess, resolveLocalPath } from "@/views/common/openFile";
import { MORE_ENTRY } from "@/views/common/appCatalog";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import { useFilePreview } from "@/composables/useFilePreview";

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
// 最近看过 / 最近更新：ScSegmented 只管显示与选中，切换后的重新加载留在页面
const recentTabs = [
  { key: "viewed", labelKey: "home.tab.viewed" },
  { key: "saved", labelKey: "home.tab.saved" },
];
const recent = ref([]);
const folders = ref([]);
const loading = ref(false);

// 文件预览弹层：复用公共 composable；兄弟列表取当前「最近」列表中的同类项，打开后写入访问历史
const {
  viewer,
  viewerImages,
  viewerAudios,
  viewerSrc,
  textContent,
  textName,
  textLoading,
  openMedia,
  closeViewer,
} = useFilePreview({
  getSiblings: (row, kind) => recent.value.filter((item) => normalizeKind(item.kind, item.name) === kind),
  onOpened: async (row) => {
    await recordAccess(row);
  },
  onError: (message) => {
    error.value = message;
  },
});

usePageToast({ error });
const cards = computed(() => (ticker.value.length ? ticker.value : DEFAULT_TICKER));

// 快捷入口个性化：排序与管理统一收敛到「全部应用」页；首页仅展示前 12 项
const { load: loadQuick, resolveEntries } = useQuickEntries();
const quickEntries = computed(() => resolveEntries());

// 桌面端入口均带 page，直接 goTo；无 page 时给出不支持提示（预留兜底）
function openQuick(entry) {
  if (entry.page) {
    goTo(entry.page);
    return;
  }
  error.value = t("home.search.quickUnsupported");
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
  const previewed = await openMedia(row);
  if (!previewed) {
    await openHomeFile(row, folders.value);
  }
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
  <div class="home">
    <ScCard flush :aria-label="$t('home.section.ticker')">
      <div ref="tickerTrack" class="ticker-track" @scroll.passive="onTickerScroll">
        <div v-for="(card, index) in cards" :key="index" class="ticker-card">
          <img v-if="card.image" :src="card.image" class="ticker-image" alt="" @error="onTickerImageError(index)" />
          <div v-if="card.image" class="ticker-shade" />
          <div v-if="!card.fullImage" class="ticker-content" :class="{ 'on-image': card.image }">
            <span class="ticker-icon-wrap">
              <ScIcon :name="card.icon || 'draft'" />
            </span>
            <span class="ticker-copy">
              <span v-if="card.label" class="ticker-label">{{ card.label }}</span>
              <span v-if="card.value" class="ticker-value">{{ card.value }}</span>
            </span>
          </div>
        </div>
      </div>
      <div v-if="cards.length > 1" class="ticker-controls">
        <button type="button" class="ticker-arrow" :aria-label="$t('common.action.prev')"
          @click="scrollTicker(activeDot - 1)">
          <ScIcon name="chevron_left" :size="16" />
        </button>
        <div class="ticker-dots" aria-hidden="true">
          <button v-for="(_, index) in cards" :key="index" type="button" class="ticker-dot"
            :class="{ active: index === activeDot }" :aria-label="$t('home.ticker.go', { index: index + 1 })"
            @click="scrollTicker(index)" />
        </div>
        <button type="button" class="ticker-arrow" :aria-label="$t('common.action.next')"
          @click="scrollTicker(activeDot + 1)">
          <ScIcon name="chevron_right" :size="16" />
        </button>
      </div>
    </ScCard>

    <div class="home-grid">
      <ScCard flush class="quick-panel">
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
              <ScIcon :name="entry.icon" :size="22" />
            </span>
            <span class="quick-copy">
              <span class="quick-name">{{ $t(entry.titleKey) }}</span>
              <span class="quick-desc">{{ $t(entry.descKey) }}</span>
            </span>
          </button>
        </div>
      </ScCard>

      <ScCard flush class="recent-panel">
        <header class="panel-head">
          <div>
            <h2>{{ $t("home.section.recent") }}</h2>
            <!-- <p>{{ $t("home.recent.hint") }}</p> -->
          </div>
          <ScSegmented v-model="tab" :items="recentTabs" :aria-label="$t('home.section.recent')"
            @change="onTabChange" />
        </header>

        <ScList :loading="loading" :empty="!recent.length" max-height="460px">
          <template #loading>{{ $t("home.recent.loading") }}</template>
          <template #empty>
            <ScIcon name="draft" :size="32" color="var(--sc-on-surface-hint)" />
            <p>{{ $t("home.recent.empty") }}</p>
          </template>
          <ScListItem v-for="(row, index) in recent" :key="row.id || index" @click="openRecent(row)">
            <template #icon>
              <ScIcon :name="fileIconName(row)" />
            </template>
            <span class="recent-name">{{ row.name }}</span>
            <span class="recent-path">{{ row.displayPath }}</span>
            <template #trailing>{{ formatShortTime(row.time) }}</template>
          </ScListItem>
        </ScList>
      </ScCard>
    </div>

    <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios"
      :viewer-src="viewerSrc" :text-content="textContent" :text-name="textName" :text-loading="textLoading"
      @close="closeViewer" @delete="loadRecent" />
  </div>
</template>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

/* 三块面板外壳均由 ScCard flush 提供，这里只定义内部轮播内容。
   控制条沿用移动端的 dots 并补左右箭头，桌面加高。 */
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
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.ticker-shade {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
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
  color: var(--sc-on-image);
}

.ticker-icon-wrap {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 52px;
  height: 52px;
  border-radius: 12px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.ticker-content.on-image .ticker-icon-wrap {
  background: var(--sc-on-image-soft);
  color: var(--sc-on-image);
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
  border-color: var(--sc-primary);
  color: var(--sc-primary);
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
  background: var(--sc-primary);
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

.panel-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.panel-head p {
  margin: 2px 0 0;
  color: var(--text-soft);
  font-size: 12px;
}

/* 快捷入口：横向卡片（图标 + 名称/描述），桌面按容器宽度自适应列数 */
.quick-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 8px;
  padding: 14px;
}

.quick-entry {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--text);
  cursor: pointer;
  text-align: left;
  transition: background 150ms ease, border-color 150ms ease, transform 150ms ease;
}

.quick-entry:hover {
  background: var(--hover);
  border-color: var(--sc-primary-border);
  transform: translateY(-1px);
}

.quick-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border-radius: 10px;
  background: linear-gradient(135deg, var(--sc-primary-soft), var(--sc-primary-border));
  color: var(--sc-primary);
}


.quick-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 1px;
}

.quick-name,
.quick-desc {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.quick-name {
  font-size: 13px;
}

.quick-desc {
  color: var(--text-soft);
  font-size: 11px;
}

/* 最近文件：行骨架 / 分隔 / 箭头 / 空态由 ScList + ScListItem 承担；
 * 这里只保留透传到默认槽的两行文案样式。 */
.recent-name,
.recent-path {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.recent-name {
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
}

.recent-path {
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
}


button:focus-visible {
  outline: 2px solid var(--sc-primary);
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
  .quick-entry {
    transition: none;
  }

  .ticker-track {
    scroll-behavior: auto;
  }
}
</style>
