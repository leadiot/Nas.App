<!-- 桌面端短信：可筛选、勾选的表格与弹窗编辑，不复用移动端视图。 -->
<script setup>
import { computed, ref, watch } from "vue";
import ActionMenu from "@/components/ActionMenu.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { formatShortTime } from "@/utils/format";
import { SMS_TYPES, smsPayload, smsTypeLabel, useSms } from "@/composables/useSms";

const { rows, selected, busy, loading, error, notice, sync, save, remove, importFile, exportFile } = useSms();
const PAGE_SIZE = 10;
const keyword = ref("");
const key = ref("");
const page = ref(1);
const fileInput = ref(null);
const editorOpen = ref(false);
const deleteOpen = ref(false);
const exportOpen = ref(false);
const form = ref(smsPayload({ type: 1, date: Date.now(), source: "nas" }, false));
const importItems = [
  { key: "file", label: "app.importFile" },
  { key: "system", label: "app.sms.importSystem", disabled: true },
];
const exportItems = [
  { key: "file", label: "app.exportFile" },
  { key: "system", label: "app.sms.exportSystem", disabled: true },
];
const columns = [
  { key: "address", label: "app.sms.address", width: 150 },
  { key: "body", label: "app.sms.body" },
  { key: "type", label: "app.sms.type", width: 100 },
  { key: "date", label: "app.sms.date", width: 180 },
  { key: "source", label: "common.source", width: 90 },
  { key: "actions", label: "common.actions", width: 126 },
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
function exportAs(format) { exportFile(format); exportOpen.value = false; }
</script>

<template>
  <PageShell fill :title="$t('quick.sms')">
    <template #actions>
      <button type="button" class="btn" :disabled="busy" @click="sync">{{ $t("app.sync") }}</button>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn primary" :disabled="busy" @click="openCreate">{{ $t("app.sms.add") }}</button>
        <ActionMenu :label="$t('app.import')" :items="importItems" :disabled="busy" @select="fileInput?.click()" />
        <ActionMenu :label="$t('app.export')" :items="exportItems" :disabled="!rows.length || busy" @select="exportOpen = true" />
        <button type="button" class="btn btn-danger" :disabled="!selected.length || busy" @click="deleteOpen = true">{{ $t("common.delete") }}</button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input v-model="keyword" class="input search-input" type="search" :placeholder="$t('common.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <button type="button" class="btn search-btn" @click="applySearch">{{ $t("common.search") }}</button>
        </div>
      </div>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="chooseFile" />
    </div>
    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>
    <DataTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading" :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.sms.empty')" @row-dblclick="openEdit">
      <template #cell-address="{ row }"><span class="address">{{ row.address || "—" }}</span></template>
      <template #cell-body="{ row }"><span class="message" :title="row.body">{{ row.body || "—" }}</span></template>
      <template #cell-type="{ row }">{{ smsTypeLabel(row.type) }}</template>
      <template #cell-date="{ row }">{{ formatShortTime(row.date) }}</template>
      <template #cell-source="{ row }">{{ row.source || "—" }}</template>
      <template #cell-actions="{ row }"><div class="row-actions"><button type="button" class="btn" @click.stop="openEdit(row)">{{ $t("common.edit") }}</button><button type="button" class="btn btn-danger" @click.stop="selected = [row.id]; deleteOpen = true">{{ $t("common.delete") }}</button></div></template>
    </DataTable>
    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("files.table.summary", { total: filteredRows.length, selected: selected.length }) }}</span>
        <div class="pager">
          <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">{{ $t("files.prevPage") }}</button>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
          <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">{{ $t("files.nextPage") }}</button>
        </div>
      </div>
    </div>

    <div v-if="editorOpen" class="dialog-mask" @click.self="editorOpen = false">
      <form class="dialog sms-editor" @submit.prevent="submit">
        <h3 class="dialog-title">{{ form.id ? $t("app.sms.edit") : $t("app.sms.add") }}</h3>
        <div class="form-grid">
          <label class="field"><span>{{ $t("app.sms.address") }}</span><input v-model="form.address" class="input" required /></label>
          <label class="field"><span>{{ $t("app.sms.type") }}</span><select v-model.number="form.type" class="select"><option v-for="item in SMS_TYPES" :key="item.value" :value="item.value">{{ $t(item.label) }}</option></select></label>
          <label class="field"><span>{{ $t("app.sms.body") }}</span><textarea v-model="form.body" class="input message-input" rows="7" required></textarea><small>{{ $t("app.sms.charCount", { count: String(form.body || "").length }) }}</small></label>
        </div>
        <div class="dialog-actions"><button type="button" class="btn" @click="editorOpen = false">{{ $t("common.cancel") }}</button><button type="submit" class="btn primary">{{ $t("common.save") }}</button></div>
      </form>
    </div>
    <div v-if="deleteOpen" class="dialog-mask" @click.self="deleteOpen = false"><div class="dialog"><h3 class="dialog-title">{{ $t("common.delete") }}</h3><p class="dialog-text">{{ $t("app.sms.deleteConfirm") }}</p><div class="dialog-actions"><button type="button" class="btn" @click="deleteOpen = false">{{ $t("common.cancel") }}</button><button type="button" class="btn btn-danger" @click="remove(selected); deleteOpen = false">{{ $t("common.delete") }}</button></div></div></div>
    <div v-if="exportOpen" class="dialog-mask" @click.self="exportOpen = false"><div class="dialog"><h3 class="dialog-title">{{ $t("app.exportFormat") }}</h3><div class="dialog-actions"><button type="button" class="btn" @click="exportAs('json')">JSON</button><button type="button" class="btn" @click="exportAs('csv')">CSV</button><button type="button" class="btn" @click="exportAs('txt')">TXT</button></div></div></div>
  </PageShell>
</template>

<style scoped>
.address { color: var(--text); }
.message { display: block; max-width: 520px; overflow: hidden; text-overflow: ellipsis; }
.row-actions { display: flex; gap: 6px; }
.row-actions .btn { height: 26px; padding: 0 8px; font-size: 12px; }
.sms-editor { width: 540px; }
.form-grid { display: grid; gap: 14px; }
.field { display: flex; flex-direction: column; gap: 6px; }
.field > span { color: var(--text-soft); font-size: 12px; }
.field small { align-self: flex-end; color: var(--muted); }
.message-input { height: auto; padding: 10px; resize: vertical; }
</style>
