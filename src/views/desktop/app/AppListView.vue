<!--
 * 全部应用（桌面）：全量应用目录，承载快捷入口的浏览态与管理态。
 * 浏览态点击启动并按 code 统一埋点；管理态调整首页显隐 / 置顶 / 顺序与排序策略。
-->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, onMounted, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScSegmented from "@/components/ScSegmented.vue";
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
const entries = computed(() => resolveEntries({ all: true }));
const usageMode = computed(() => sortMode.value === "frequency" || sortMode.value === "recent");
const managerEntries = computed(() => resolveEntries({ all: true, sort: "custom" }));
const sortItems = [
  { key: "default", labelKey: "quick.sort.default" },
  { key: "frequency", labelKey: "quick.sort.frequency" },
  { key: "recent", labelKey: "quick.sort.recent" },
  { key: "custom", labelKey: "quick.sort.custom" },
];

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

async function onSortChange(key) {
  await setSort(key);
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
  <!-- fill + ScPanel：页头与操作栏固定，仅数据列表在 ScPanel 内滚动 -->
  <ScPage fill :title="managing ? $t('quick.manager.title') : $t('menu.app.list')">
    <template #actions>
      <ScButton v-if="!managing" variant="text" size="small" @click="enterManage">
        {{ $t("quick.manager.open") }}
      </ScButton>
    </template>

    <ScPanel>
      <template #header>
        <div v-if="managing" class="manage-header">
          <div class="manage-sort">
            <span class="manage-label">{{ $t("quick.sort.title") }}</span>
            <ScSegmented :model-value="sortMode" :items="sortItems" @change="onSortChange" />
          </div>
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
      <template v-else>
        <div v-if="entries.length" class="app-grid">
          <button
            v-for="entry in entries"
            :key="entry.code"
            type="button"
            class="app-entry"
            @click="goTo(entry.page)"
          >
            <span class="app-icon"><ScIcon :name="entry.icon" /></span>
            <span class="app-name">{{ $t(entry.titleKey) }}</span>
            <span class="app-usage">{{ $t("quick.manager.uses", { count: entry.useCount || 0 }) }}</span>
            <ScIcon name="chevron_right" :size="16" color="var(--sc-on-surface-hint)" />
          </button>
        </div>
        <p v-else class="app-empty">{{ $t("common.state.empty") }}</p>
      </template>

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

    <ScDialog v-model:open="confirmOpen" :title="$t('quick.manager.title')" width="400px">
      <p class="confirm-text">
        {{ $t(confirmKind === "resetDefaults" ? "quick.manager.confirmDefaults" : "quick.manager.confirmUsage") }}
      </p>
      <template #actions>
        <ScButton size="small" @click="confirmOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" size="small" @click="onConfirm">{{ $t("common.action.confirm") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.app-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 10px;
  padding: 16px;
}

.manage-header {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--sc-outline);
}

.manage-list {
  padding: 12px 16px;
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

.app-entry {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 12px 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  cursor: pointer;
  text-align: left;
  transition: background 150ms ease, border-color 150ms ease;
}

.app-entry:hover {
  border-color: var(--sc-primary-border);
  background: var(--hover);
}

.app-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 10px;
  background: linear-gradient(135deg, var(--sc-primary-soft), var(--sc-primary-border));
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
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-usage {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.app-empty {
  padding: 32px 0;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
  text-align: center;
}

.manage-sort {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
}

.manage-label {
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.manage-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 12px 16px;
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
