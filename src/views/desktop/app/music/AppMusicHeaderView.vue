<!-- 桌面端音乐歌单：本地优先存储，同步走 musicSync（对应服务端 NasSyncMusic* 接口）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import { computed, onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScTable from "@/components/ScTable.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { musicCreate, musicDelete, musicList, musicRename, musicSync } from "@/api";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openAppDetail } from "@/views/common/appDetail";
import { errorText } from "@/utils/format";

const PAGE_SIZE = 10;
const columns = [
  { key: "name", label: "app.music.name", width: 260 },
  { key: "qty", label: "app.music.songs", width: 100 },
  { key: "isDefault", label: "app.music.default", width: 100 },
  { key: "actions", label: "common.field.actions", width: 120, class: "col-actions" },
];

const rows = ref([]);
const selected = ref([]);
const keyword = ref("");
const key = ref("");
const page = ref(1);
const loading = ref(false);
const syncing = ref(false);
const error = ref("");
const notice = ref("");
const editorOpen = ref(false);
const deleteOpen = ref(false);
const form = ref({ id: "", name: "", isDefault: false, wasDefault: false });
usePageToast({ error, notice });

const isDefault = (row) => Number(row.isDefault) === 2;
const filteredRows = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return rows.value;
  return rows.value.filter((row) => String(row.name || "").toLowerCase().includes(search));
});
const totalPages = computed(() => Math.ceil(filteredRows.value.length / PAGE_SIZE));
const pagedRows = computed(() =>
  filteredRows.value.slice((page.value - 1) * PAGE_SIZE, page.value * PAGE_SIZE),
);
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
const selectedRows = computed(() =>
  rows.value.filter((row) => selected.value.includes(row.id)),
);

watch(totalPages, (pages) => {
  if (page.value > pages) page.value = pages || 1;
});

const moreItems = computed(() => [{ key: "sync", labelKey: "common.action.sync", disabled: syncing.value }]);
function onMore(key) {
  if (key === "sync") sync();
}

function applySearch() {
  key.value = keyword.value.trim();
  page.value = 1;
}

function clearSearch() {
  keyword.value = "";
  applySearch();
}

function changePage(delta) {
  page.value = Math.min(Math.max(1, page.value + delta), totalPages.value || 1);
}

async function load() {
  loading.value = true;
  try {
    rows.value = (await musicList(t("app.music.favorite"))) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  } finally {
    loading.value = false;
  }
}

async function sync() {
  if (syncing.value) return;
  syncing.value = true;
  try {
    await musicSync();
    notice.value = t("common.state.syncDone");
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
  }
}

function openCreate() {
  form.value = { id: "", name: "", isDefault: false, wasDefault: false };
  editorOpen.value = true;
}

function openEdit(row) {
  const defaulted = isDefault(row);
  form.value = {
    id: String(row.id),
    name: row.name || "",
    isDefault: defaulted,
    wasDefault: defaulted,
  };
  editorOpen.value = true;
}

async function submit() {
  const name = form.value.name.trim();
  if (!name) {
    error.value = t("app.music.nameRequired");
    return;
  }
  try {
    if (form.value.id) {
      await musicRename(form.value.id, name, form.value.isDefault ? 2 : 1);
    } else {
      await musicCreate(name);
    }
    editorOpen.value = false;
    notice.value = t("common.state.saved");
    useAudioPlayer().refreshFavorites();
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  selected.value = [row.id];
  deleteOpen.value = true;
}

async function removeSelected() {
  const targets = selectedRows.value.filter((row) => !isDefault(row));
  if (targets.length !== selectedRows.value.length) {
    error.value = t("app.music.defaultUndeletable");
    return;
  }
  try {
    await musicDelete(targets.map((row) => String(row.id)));
    deleteOpen.value = false;
    selected.value = [];
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function openDetail(row) {
  openAppDetail("music", { headerId: String(row.id), name: row.name });
  goTo(PAGE_KEYS.musicDetail);
}

onMounted(load);
onActivated(load);
onDeactivated(() => {
  selected.value = [];
});
</script>

<template>
  <ScPage fill :title="$t('menu.app.music')" :description="$t('app.music.description')">
    <template #actions>
      <ScInputGroup>
        <input v-model="keyword" class="input" type="search" :placeholder="$t('common.placeholder.search')"
          @keyup.enter="applySearch" @keyup.esc="clearSearch" />
        <ScButton @click="applySearch">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
      <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton type="primary" @click="openCreate">{{ $t("app.music.add") }}</ScButton>
        <ScButton type="danger" :disabled="!selected.length" @click="deleteOpen = true">
          {{ $t("common.action.delete") }}
        </ScButton>
      </div>
    </div>
    <ScTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading"
      :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.music.empty')" @row-dblclick="openDetail">
      <template #cell-name="{ row }">
        <span class="music-name">{{ row.name || "—" }}</span>
      </template>
      <template #cell-qty="{ row }">{{ row.qty ?? 0 }}</template>
      <template #cell-isDefault="{ row }">
        <span :class="{ 'is-default': isDefault(row) }">
          {{ isDefault(row) ? $t("app.music.default") : "—" }}
        </span>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton icon :title="$t('common.action.open')" :aria-label="$t('common.action.open')"
            @click.stop="openDetail(row)">
            <ScIcon name="info" />
          </ScButton>
          <ScButton icon :title="$t('common.action.edit')" :aria-label="$t('common.action.edit')"
            @click.stop="openEdit(row)">
            <ScIcon name="edit" />
          </ScButton>
          <ScButton v-if="!isDefault(row)" icon type="danger" :title="$t('common.action.delete')"
            :aria-label="$t('common.action.delete')" @click.stop="requestDelete(row)">
            <ScIcon name="delete" />
          </ScButton>
        </div>
      </template>
    </ScTable>
    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{ $t("files.table.summary", { total: filteredRows.length, selected: selected.length }) }}
        </span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ $t("files.list.prevPage") }}
          </ScButton>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.list.nextPage") }}
          </ScButton>
        </div>
      </div>
    </div>

    <ScDialog v-model:open="editorOpen" :title="form.id ? $t('app.music.rename') : $t('app.music.add')" width="420px">
      <form id="music-editor-form" @submit.prevent="submit">
        <label class="field"><span>{{ $t("app.music.name") }}</span><input v-model="form.name" class="input" /></label>
        <div v-if="form.id" class="field field--switch">
          <div class="field-copy">
            <span>{{ $t("app.music.setDefault") }}</span>
            <small>{{ $t("app.music.setDefaultHint") }}</small>
          </div>
          <ScSwitch v-model="form.isDefault" :disabled="form.wasDefault" />
        </div>
        <button type="submit" hidden></button>
      </form>
      <template #actions>
        <ScButton @click="editorOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" native-type="submit" form="music-editor-form">
          {{ $t("common.action.save") }}
        </ScButton>
      </template>
    </ScDialog>
    <ScDialog v-model:open="deleteOpen" :title="$t('common.action.delete')">
      <p class="dialog-text">
        {{$t("common.message.deleteConfirm", { name: selectedRows.map((row) => row.name).join("、") })}}
      </p>
      <template #actions>
        <ScButton @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="removeSelected">{{ $t("common.action.delete") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.music-name {
  color: var(--sc-on-surface);
}

.is-default {
  color: var(--sc-primary);
}

.row-actions {
  display: flex;
  gap: 6px;
}

.row-actions :deep(.sc-button) {
  height: 26px;
  padding: 0 8px;
  font-size: 12px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field>span {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.field--switch {
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 16px;
}

.field-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.field-copy small {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}
</style>
