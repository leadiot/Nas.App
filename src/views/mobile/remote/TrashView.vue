<!--
 * 回收站（移动端）：整行多选，底部恢复选中，顶栏清空（确认后执行）。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScDialog from "@/components/ScDialog.vue";
import { remoteList, trashClear, trashRestore } from "@/api";
import { useTable } from "@/composables/useTable";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";
import { errorText } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { useBackHandler } from "@/composables/useBackHandler";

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

// 系统返回键：有选中先清空选中（清空确认框由 ScDialog 接管）
useBackHandler(() => selectedIds.value.length > 0, clearSelection);

function scrollToTop() {
  root.value?.$el?.scrollIntoView({ block: "start" });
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

function onSubmitSearch(event) {
  // 提交时收起软键盘，便于立即查看结果
  event?.currentTarget?.querySelector?.("input")?.blur?.();
  document.activeElement?.blur?.();
  applySearch();
}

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
  <ScPage ref="root" layout="flush" fill>
    <template #actions>
      <template v-if="active">
        <ScButton variant="on-primary" icon :disabled="loading" :title="$t('common.action.refresh')"
          :aria-label="$t('common.action.refresh')" @click="load">
          <ScIcon name="refresh" />
        </ScButton>
        <ScButton variant="on-primary" icon :disabled="busy || items.length === 0" :title="$t('files.trash.clear')"
          :aria-label="$t('files.trash.clear')" @click="openClear">
          <ScIcon name="delete" />
        </ScButton>
      </template>
    </template>

    <ScPanel surface>
      <template #header>
        <!-- 搜索入口临时隐藏：待产品确认后移除 v-if 即可恢复，相关状态与逻辑保留 -->
        <form class="mt-search" v-if="false" @submit.prevent="onSubmitSearch">
          <ScInputGroup class="mt-search__group">
            <ScInput v-model="keyword" clearable size="large" type="search"
              :placeholder="$t('files.table.searchPlaceholder')" :aria-label="$t('files.table.searchPlaceholder')"
              @keyup.esc="clearSearch">
              <template #prefix><ScIcon name="search" /></template>
            </ScInput>
            <ScButton type="primary" size="large" native-type="submit" :disabled="loading">
              {{ $t("common.action.search") }}
            </ScButton>
          </ScInputGroup>
        </form>
      </template>

      <ScList :loading="loading && items.length === 0" :empty="!loading && items.length === 0" :divided="false">
        <template #empty>
          <p>{{ key ? $t("files.table.emptyFiltered") : $t("files.trash.empty") }}</p>
        </template>
        <ScListItem v-for="row in items" :key="row.id" class="mt-row" :class="{ selected: isSelected(row) }"
          :arrow="false" :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'" :aria-label="row.name"
          @click="toggle(row)">
          <template #leading>
            <span class="mt-check" :class="{ on: isSelected(row) }" aria-hidden="true">
              <ScIcon :name="isSelected(row) ? 'check' : 'circle'" />
            </span>
          </template>
          <template #icon>
            <ScIcon :name="fileIconName(row)" />
          </template>
          <span class="mt-name" :title="row.label || row.name">{{ row.label || row.name }}</span>
          <span class="mt-desc" :title="row.path">{{ row.path || "—" }}</span>
          <template #trailing>{{ formatTime(row) }}</template>
        </ScListItem>
      </ScList>

      <ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length"
        @load="loadMore" />

      <template #footer>
        <div class="mobile-footer">
          <ScButton type="primary" block :disabled="busy || selectedIds.length === 0" @click="restore">
            {{ $t("files.trash.restoreSelected") }} ({{ selectedIds.length }})
          </ScButton>
        </div>
      </template>
    </ScPanel>

    <!-- 确认删除弹窗 -->
    <ScDialog v-model:open="confirmOpen" :title="$t('files.trash.clear')">
      <p class="dialog-text">
        {{
          selectedIds.length === 0
            ? $t("files.trash.confirmClearAll")
            : $t("files.trash.confirmClearSelected")
        }}
      </p>
      <template #actions>
        <ScButton :disabled="busy" @click="confirmOpen = false">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="confirmClear">
          {{ $t("files.trash.clear") }}
        </ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.mt-search {
  padding: 10px 14px;
}

.mt-search__group {
  display: flex;
  width: 100%;
}

.mt-search__group :deep(.sc-input) {
  flex: 1;
}

.mt-check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 2px solid var(--sc-outline);
  border-radius: 50%;
  color: var(--sc-on-primary);
}

.mt-check svg {
  width: 14px;
  height: 14px;
}

.mt-check.on {
  border-color: var(--sc-primary);
  background: var(--sc-primary);
}

.mt-name {
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mt-desc {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
