<!-- 桌面端短信：可筛选、勾选的表格与弹窗编辑，不复用移动端视图。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, ref, watch } from "vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScTable from "@/components/ScTable.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScPage from "@/components/ScPage.vue";
import { formatShortTime } from "@/utils/format";
import { SMS_TYPES, smsPayload, smsTypeLabel, useSms } from "@/composables/useSms";

const { rows, selected, busy, loading, error, notice, load, sync, save, remove, importFile, exportFile } = useSms();
const PAGE_SIZE = 10;
const keyword = ref("");
const key = ref("");
const page = ref(1);
const fileInput = ref(null);
const editorOpen = ref(false);
const deleteOpen = ref(false);
const form = ref(smsPayload({ type: 1, date: Date.now(), source: "nas" }, false));
const importItems = [
  { key: "file", labelKey: "common.action.importFile" },
  { key: "system", labelKey: "app.sms.importSystem", disabled: true },
];
const exportItems = [
  { key: "file", labelKey: "common.action.exportFile" },
  { key: "system", labelKey: "app.sms.exportSystem", disabled: true },
];
const moreItems = computed(() => [{ key: "sync", labelKey: "common.action.sync", disabled: busy.value }]);

function onMore(key) {
  if (key === "sync") sync();
}
const columns = [
  { key: "address", label: "app.sms.address", width: 150 },
  { key: "body", label: "app.sms.body" },
  { key: "type", label: "common.field.type", width: 100 },
  { key: "date", label: "app.sms.date", width: 180 },
  { key: "source", label: "common.field.source", width: 90 },
  { key: "actions", label: "common.field.actions", width: 90, class: "col-actions" },
];
const filteredRows = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return rows.value;
  return rows.value.filter((row) => [row.address, row.body, smsTypeLabel(row.type)].some((value) => String(value || "").toLowerCase().includes(search)));
});
const totalPages = computed(() => Math.ceil(filteredRows.value.length / PAGE_SIZE));
const pagedRows = computed(() => filteredRows.value.slice((page.value - 1) * PAGE_SIZE, page.value * PAGE_SIZE));
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
watch(totalPages, (pages) => {
  if (page.value > pages) page.value = pages || 1;
});
function applySearch() { key.value = keyword.value.trim(); page.value = 1; }
function clearSearch() { keyword.value = ""; applySearch(); }
function changePage(delta) { page.value = Math.min(Math.max(1, page.value + delta), totalPages.value || 1); }
function openCreate() { form.value = smsPayload({ type: 1, date: Date.now(), source: "nas" }, false); editorOpen.value = true; }
function openEdit(row) { form.value = smsPayload(row); editorOpen.value = true; }
async function submit() { if (await save(form.value)) editorOpen.value = false; }
function chooseFile(event) { importFile(event.target.files?.[0]); event.target.value = ""; }
</script>

<template>
  <ScPage fill :title="$t('menu.app.sms')" :description="$t('app.sms.description')">
    <template #actions>
      <ScInputGroup>
        <input v-model="keyword" class="input" type="search" :placeholder="$t('common.placeholder.search')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
        <ScButton @click="applySearch">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
      <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton type="primary" :disabled="busy" @click="openCreate">{{ $t("app.sms.add") }}</ScButton>
        <ScPopupMenu :items="importItems" :disabled="busy" @select="fileInput?.click()">
          <template #trigger="{ bind }">
            <ScButton v-bind="bind">{{ $t("common.action.import") }}<span class="sc-popup-menu__caret" /></ScButton>
          </template>
        </ScPopupMenu>
        <ScPopupMenu :items="exportItems" :disabled="!rows.length || busy" @select="exportFile()">
          <template #trigger="{ bind }">
            <ScButton v-bind="bind">{{ $t("common.action.export") }}<span class="sc-popup-menu__caret" /></ScButton>
          </template>
        </ScPopupMenu>
        <ScButton type="danger" :disabled="!selected.length || busy" @click="deleteOpen = true">{{ $t("common.action.delete") }}</ScButton>
      </div>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="chooseFile" />
    </div>
    <ScTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading" :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.sms.empty')" @row-dblclick="openEdit">
      <template #cell-address="{ row }"><span class="address">{{ row.address || "—" }}</span></template>
      <template #cell-body="{ row }"><span class="message" :title="row.body">{{ row.body || "—" }}</span></template>
      <template #cell-type="{ row }">{{ smsTypeLabel(row.type) }}</template>
      <template #cell-date="{ row }">{{ formatShortTime(row.date) }}</template>
      <template #cell-source="{ row }">{{ row.source || "—" }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton icon :title="$t('common.action.edit')" :aria-label="$t('common.action.edit')"
            @click.stop="openEdit(row)">
            <ScIcon name="edit" />
          </ScButton>
          <ScButton icon type="danger" :title="$t('common.action.delete')" :aria-label="$t('common.action.delete')"
            @click.stop="selected = [row.id]; deleteOpen = true">
            <ScIcon name="delete" />
          </ScButton>
        </div>
      </template>
    </ScTable>
    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("files.table.summary", { total: filteredRows.length, selected: selected.length }) }}</span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">{{ $t("files.list.prevPage") }}</ScButton>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">{{ $t("files.list.nextPage") }}</ScButton>
        </div>
      </div>
    </div>

    <ScDialog v-model:open="editorOpen" :title='form.id ? $t("app.sms.edit") : $t("app.sms.add")'
      width="540px">
      <form id="sms-editor-form" @submit.prevent="submit">
        <div class="form-stack">
          <label class="field"><span>{{ $t("app.sms.address") }}</span><input v-model="form.address" class="input" /></label>
          <label class="field"><span>{{ $t("common.field.type") }}</span><ScSelect v-model.number="form.type"><option v-for="item in SMS_TYPES" :key="item.value" :value="item.value">{{ $t(item.label) }}</option></ScSelect></label>
          <label class="field"><span>{{ $t("app.sms.body") }}</span><textarea v-model="form.body" class="input message-input" rows="7"></textarea><small>{{ $t("app.sms.charCount", { count: String(form.body || "").length }) }}</small></label>
        </div>
        <button type="submit" hidden></button>
      </form>
      <template #actions>
        <ScButton @click="editorOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" native-type="submit" form="sms-editor-form">{{ $t("common.action.save") }}</ScButton>
      </template>
    </ScDialog>
    <ScDialog v-model:open="deleteOpen" :title="$t('common.action.delete')">
      <p class="dialog-text">{{ $t("app.sms.deleteConfirm") }}</p>
      <template #actions>
        <ScButton @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="remove(selected); deleteOpen = false">{{ $t("common.action.delete") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
.address { color: var(--sc-on-surface); }
.message { display: block; max-width: 520px; overflow: hidden; text-overflow: ellipsis; }
.row-actions { display: flex; gap: 6px; }
.row-actions :deep(.sc-button) { height: 26px; padding: 0 8px; font-size: 12px; }
.form-stack { display: flex; flex-direction: column; gap: 14px; }
.form-stack .input, .form-stack .sc-select { width: 100%; }
.field { display: flex; flex-direction: column; gap: 6px; }
.field > span { color: var(--sc-on-surface-variant); font-size: 12px; }
.field small { align-self: flex-end; color: var(--sc-on-surface-hint); }
.message-input { height: auto; padding: 10px; resize: vertical; }
</style>
