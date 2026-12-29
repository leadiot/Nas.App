<!-- 全部应用（移动）：全量应用目录，承载快捷入口的浏览态与管理态。 -->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, onMounted, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import ScChoiceDialog from "@/components/ScChoiceDialog.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import { resetPageTitleOverride, setPageTitleOverride } from "@/composables/pageMeta";
import { HOME_GRID_LIMIT, useQuickEntries } from "@/composables/useQuickEntries";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import QuickEntriesManagerBody from "@/views/common/QuickEntriesManagerBody.vue";

const {
  sortMode,
  load: loadQuick,
  resolveEntries,
  setSort,
  saveLayout,
  resetUsage,
  resetDefaults,
} = useQuickEntries();

const managing = ref(false);
const managerBody = ref(null);
const selectedCount = ref(0);
const confirmOpen = ref(false);
const confirmKind = ref("");
const sortDialogOpen = ref(false);
const entries = computed(() => resolveEntries({ all: true }));
const usageMode = computed(() => sortMode.value === "frequency" || sortMode.value === "recent");
const managerEntries = computed(() => resolveEntries({ all: true, sort: "custom" }));
const sortItems = [
  { key: "default", labelKey: "quick.sort.default" },
  { key: "frequency", labelKey: "quick.sort.frequency" },
  { key: "recent", labelKey: "quick.sort.recent" },
  { key: "custom", labelKey: "quick.sort.custom" },
];
const currentSortLabel = computed(
  () => t(sortItems.find((item) => item.key === sortMode.value)?.labelKey ?? "quick.sort.default")
);

async function enterManage() {
  managing.value = true;
  setPageTitleOverride(t("quick.manager.title"));
  await nextTick();
  managerBody.value?.init();
}

function exitManage() {
  managing.value = false;
  resetPageTitleOverride();
}

async function chooseSort(key) {
  if (key === sortMode.value) {
    sortDialogOpen.value = false;
    return;
  }
  await setSort(key);
  sortDialogOpen.value = false;
}

async function onSave() {
  await saveLayout(managerBody.value?.collect() ?? []);
  await loadQuick(true);
  exitManage();
}

function askConfirm(kind) {
  confirmKind.value = kind;
  confirmOpen.value = true;
}

async function onConfirm() {
  const kind = confirmKind.value;
  confirmOpen.value = false;
  confirmKind.value = "";
  if (kind === "resetUsage") {
    await resetUsage();
    await loadQuick(true);
  } else if (kind === "resetDefaults") {
    await resetDefaults();
    await loadQuick(true);
    if (managing.value) {
      await nextTick();
      managerBody.value?.init();
    }
  }
}

onMounted(() => loadQuick());
onActivated(() => loadQuick(true));
onBeforeUnmount(resetPageTitleOverride);
</script>

<template>
  <!-- fill + ScPanel：宿主顶栏与操作栏固定，仅数据列表在 ScPanel 内滚动 -->
  <!-- 不传 title：移动端标题取 pageTitleOverride（管理态）或导航标题，保证动态切换生效 -->
  <ScPage layout="fill">
    <template #actions>
      <ScButton v-if="!managing" variant="text" size="small" @click="enterManage">
        {{ $t("quick.manager.open") }}
      </ScButton>
    </template>

    <ScPanel>
      <template #header>
        <div v-if="managing" class="manage-header">
          <button type="button" class="manage-sort-row" @click="sortDialogOpen = true">
            <span class="manage-label">{{ $t("quick.sort.title") }}</span>
            <span class="manage-sort-value">{{ currentSortLabel }}</span>
            <ScIcon name="chevron_right" :size="18" color="var(--sc-on-surface-hint)" />
          </button>
          <p class="qm-hint">
            {{ $t("quick.manager.limit", { count: selectedCount, max: HOME_GRID_LIMIT }) }}
          </p>
          <p v-if="usageMode" class="qm-hint qm-hint-mode">{{ $t("quick.manager.modeHint") }}</p>
        </div>
      </template>

      <div v-if="managing" class="manage-list">
        <QuickEntriesManagerBody
          ref="managerBody"
          :entries="managerEntries"
          @update:selected="selectedCount = $event"
        />
      </div>
      <div v-else class="app-list-wrap">
        <ScList variant="cards" :empty="!entries.length">
          <ScCard v-for="entry in entries" :key="entry.code" flush>
            <button type="button" class="app-item" @click="goTo(entry.page)">
              <span class="app-icon"><ScIcon :name="entry.icon" /></span>
              <span class="app-name">{{ $t(entry.titleKey) }}</span>
              <span class="app-usage">{{ $t("quick.manager.uses", { count: entry.useCount || 0 }) }}</span>
              <ScIcon name="chevron_right" :size="18" color="var(--sc-on-surface-hint)" />
            </button>
          </ScCard>
        </ScList>
      </div>

      <template #footer>
        <div v-if="managing" class="manage-actions">
          <ScButton variant="text" size="small" @click="askConfirm('resetUsage')">
            {{ $t("quick.manager.resetUsage") }}
          </ScButton>
          <ScButton variant="text" size="small" @click="askConfirm('resetDefaults')">
            {{ $t("quick.manager.resetDefaults") }}
          </ScButton>
          <span class="qm-spacer" />
          <ScButton size="small" @click="exitManage">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" size="small" @click="onSave">{{ $t("common.action.save") }}</ScButton>
        </div>
      </template>
    </ScPanel>

    <ScDialog v-model:open="confirmOpen" :title="$t('quick.manager.title')">
      <p class="confirm-text">
        {{ $t(confirmKind === "resetDefaults" ? "quick.manager.confirmDefaults" : "quick.manager.confirmUsage") }}
      </p>
      <template #actions>
        <ScButton size="small" @click="confirmOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" size="small" @click="onConfirm">{{ $t("common.action.confirm") }}</ScButton>
      </template>
    </ScDialog>

    <ScChoiceDialog
      v-model:open="sortDialogOpen"
      :title="$t('quick.sort.title')"
      :items="sortItems"
      :value="sortMode"
      @select="chooseSort"
    />
  </ScPage>
</template>

<style scoped>
.app-item {
  display: flex;
  align-items: center;
  gap: var(--sc-space-3);
  width: 100%;
  min-height: 60px;
  padding: 10px 14px;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
}

.app-item:active {
  background: var(--sc-primary-soft);
}

.app-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: var(--sc-radius-md);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.app-icon svg {
  width: 22px;
  height: 22px;
}

.app-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: var(--sc-font-lg);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-usage {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.app-list-wrap {
  padding: 12px 14px 16px;
}

.manage-header {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--sc-outline);
}

.manage-list {
  padding: 12px 14px;
}

.qm-hint {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  line-height: 1.5;
}

.qm-hint-mode {
  color: var(--sc-primary-strong);
}

.manage-sort-row {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  width: 100%;
  min-height: 40px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
}

.manage-sort-row:active {
  opacity: 0.7;
}

.manage-label {
  flex: 1;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.manage-sort-value {
  color: var(--sc-primary);
  font-size: 13px;
}

.manage-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 12px 14px;
  border-top: 1px solid var(--sc-outline);
}

.qm-spacer {
  flex: 1;
}

.confirm-text {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: 13px;
  line-height: 1.6;
}
</style>
