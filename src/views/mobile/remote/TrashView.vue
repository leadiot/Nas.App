<!--
 * 回收站（移动端）：整行多选，底部恢复选中，顶栏清空（确认后执行）。
 -->
<script setup>
import { onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { remoteList, trashClear, trashRestore } from "@/api";
import { useLoadMore } from "@/composables/useLoadMore";
import { useTable } from "@/composables/useTable";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";
import { errorText } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";

const {
  items,
  canLoadMore,
  loading,
  error,
  selectedIds,
  load,
  loadMore,
  toggle,
  clearSelection,
  search: reloadFirstPage,
} = useTable({
  fetcher: ({ page: current, limit }) =>
    remoteList("trash", "", current, limit, "", key.value),
  pageSize: PAGE.SIZE,
  append: true,
});

usePageToast({ error });

const keyword = ref("");
const key = ref("");
const busy = ref(false);
const confirmOpen = ref(false);
const active = ref(false);
const root = ref(null);
const sentinel = useLoadMore(loadMore, () => !loading.value && canLoadMore.value);

function scrollToTop() {
  root.value?.scrollIntoView({ block: "start" });
}

function formatTime(item) {
  if (item.updateTimes) {
    return item.updateTimes;
  }
  if (!item.updateTime) {
    return "—";
  }

  return new Date(Number(item.updateTime) * 1000).toLocaleString();
}

function isSelected(row) {
  return selectedIds.value.includes(row.id);
}

onMounted(() => {
  active.value = true;
  load();
});

onActivated(() => {
  // 首次激活已由 onMounted 加载，之后每次切回再刷新
  if (active.value) {
    return;
  }
  active.value = true;
  load();
});

onDeactivated(() => {
  active.value = false;
});

function applySearch() {
  key.value = keyword.value.trim();
  reloadFirstPage();
  scrollToTop();
}

function clearSearch() {
  if (!keyword.value && !key.value) {
    return;
  }

  keyword.value = "";
  key.value = "";
  reloadFirstPage();
  scrollToTop();
}

function openClear() {
  if (busy.value || items.value.length === 0) {
    return;
  }

  confirmOpen.value = true;
}

async function restore() {
  if (busy.value) {
    return;
  }
  if (selectedIds.value.length === 0) {
    error.value = t("files.trash.selectRestore");
    return;
  }

  busy.value = true;
  error.value = "";

  try {
    await trashRestore([...selectedIds.value]);
    clearSelection();
    await load();
    scrollToTop();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function confirmClear() {
  if (busy.value) {
    return;
  }

  busy.value = true;
  error.value = "";

  try {
    await trashClear(selectedIds.value.length ? [...selectedIds.value] : []);
    confirmOpen.value = false;
    clearSelection();
    await load();
    scrollToTop();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div ref="root" class="mt">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-add"
        :disabled="busy || items.length === 0"
        :title="$t('files.trash.clear')"
        :aria-label="$t('files.trash.clear')"
        @click="openClear"
      >
        <AppIcon name="trash" />
      </button>
    </Teleport>

    <div class="mt-search">
      <input
        v-model="keyword"
        class="input"
        type="search"
        :placeholder="$t('files.trash.searchPlaceholder')"
        @keyup.enter="applySearch"
        @keyup.esc="clearSearch"
      />
      <button type="button" class="btn" :disabled="loading" @click="applySearch">
        {{ $t("common.search") }}
      </button>
    </div>

    <p v-if="loading && items.length === 0" class="mt-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="items.length === 0" class="mt-empty">
      {{ key ? $t("files.trash.emptyFiltered") : $t("files.trash.empty") }}
    </p>
    <ul v-else class="mt-list">
      <li
        v-for="row in items"
        :key="row.id"
        class="mt-row"
        :class="{ selected: isSelected(row) }"
        @click="toggle(row)"
      >
        <span class="mt-check" :class="{ on: isSelected(row) }" aria-hidden="true">
          <AppIcon v-if="isSelected(row)" name="check" />
        </span>
        <span class="mt-icon" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'" aria-hidden="true">
          <AppIcon :name="fileIconName(row)" />
        </span>
        <div class="mt-texts">
          <span class="mt-name" :title="row.name">{{ row.name }}</span>
          <span class="mt-time">{{ formatTime(row) }}</span>
        </div>
      </li>
    </ul>

    <div ref="sentinel" class="mt-more">
      <span v-if="items.length && loading">{{ $t("common.loading") }}</span>
      <span v-else-if="items.length && !canLoadMore">{{ $t("common.noMore") }}</span>
    </div>

    <div class="mt-actions">
      <button
        type="button"
        class="btn btn-primary"
        :disabled="busy || selectedIds.length === 0"
        @click="restore"
      >
        {{ $t("files.trash.restoreSelected") }} ({{ selectedIds.length }})
      </button>
    </div>

    <div v-if="confirmOpen" class="dialog-mask" @click.self="confirmOpen = false">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("files.trash.clear") }}</h3>
        <p class="dialog-text">
          {{
            selectedIds.length === 0
              ? $t("files.trash.confirmClearAll")
              : $t("files.trash.confirmClearSelected")
          }}
        </p>
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="confirmOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-danger" :disabled="busy" @click="confirmClear">
            {{ $t("files.trash.clear") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mt {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-height: 100%;
}

.appbar-add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.appbar-add svg {
  width: 24px;
  height: 24px;
}

.appbar-add:active {
  background: rgba(255, 255, 255, 0.16);
}

.appbar-add:disabled {
  opacity: 0.5;
}

.mt-search {
  display: flex;
  flex: none;
  gap: 8px;
  /* 页面无四周边衬，工具区自行保留水平留白 */
  padding: 12px 14px 0;
}

.mt-search .input {
  flex: 1;
  min-width: 0;
}

.mt-empty {
  padding: 36px 12px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}

.mt-list {
  margin: 0;
  padding: 0;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.mt-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
  /* 长列表由浏览器跳过屏幕外行的布局与绘制，配合 useTable 的页数上限使用 */
  content-visibility: auto;
  contain-intrinsic-size: auto 64px;
}

.mt-row:last-child {
  border-bottom: 0;
}

.mt-row:active {
  background: var(--panel-alt);
}

.mt-row.selected {
  background: var(--brand-soft);
}

.mt-check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 2px solid var(--border);
  border-radius: 50%;
  color: #ffffff;
}

.mt-check.on {
  border-color: var(--brand);
  background: var(--brand);
}

.mt-check svg {
  width: 14px;
  height: 14px;
}

.mt-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

.mt-icon svg {
  width: 22px;
  height: 22px;
}

.mt-icon.dir {
  background: var(--brand-soft);
  color: #ffd700;
}

.mt-icon.doc {
  background: var(--brand-soft);
  color: var(--accent);
}

.mt-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.mt-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mt-time {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mt-more {
  display: flex;
  flex: none;
  justify-content: center;
  padding: 12px 0 16px;
  color: var(--muted);
  font-size: 12px;
}

.mt-actions {
  position: sticky;
  bottom: 0;
  z-index: 2;
  display: flex;
  margin-top: auto;
  padding: 8px 14px 12px;
  background: var(--row-bg);
}

.mt-actions .btn {
  flex: 1;
  justify-content: center;
}
</style>
