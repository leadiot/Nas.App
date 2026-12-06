<!-- 桌面端联系人：表格展示，行内编辑/删除与弹窗表单，不复用移动端视图。 -->
<script setup>
import { computed, nextTick, ref, watch } from "vue";
import ActionMenu from "@/components/ActionMenu.vue";
import AppIcon from "@/components/AppIcon.vue";
import DataTable from "@/components/DataTable.vue";
import DialogShell from "@/components/DialogShell.vue";
import PageShell from "@/components/PageShell.vue";
import { t } from "@/i18n";
import {
  CONTACT_FIELD_GROUPS,
  contactEntries,
  contactForm,
  contactPrimaryEmail,
  contactPrimaryPhone,
  useContacts,
} from "@/composables/useContacts";

const { rows, selected, busy, loading, error, notice, sync, save, remove, importFile, exportFile } = useContacts();
const PAGE_SIZE = 10;
const keyword = ref("");
const key = ref("");
const page = ref(1);
const fileInput = ref(null);
const editorOpen = ref(false);
const deleteOpen = ref(false);
const form = ref(contactForm());
const fullNameInput = ref(null);
let autoFullName = "";
const activeTab = ref("basic");
const CONTACT_TABS = [
  { key: "basic", label: "app.contacts.basic" },
  { key: "phones", label: "app.contacts.phone" },
  { key: "emails", label: "app.contacts.email" },
  { key: "addresses", label: "app.contacts.address" },
  { key: "dates", label: "app.contacts.dates" },
  { key: "imAddresses", label: "app.contacts.social" },
  { key: "note", label: "app.contacts.note" },
];
const activeGroup = computed(() => CONTACT_FIELD_GROUPS.find((group) => group.key === activeTab.value));
const importItems = [
  { key: "file", label: "app.importFile" },
  { key: "system", label: "app.contacts.importSystem", disabled: true },
];
const exportItems = [
  { key: "file", label: "app.exportFile" },
  { key: "system", label: "app.contacts.exportSystem", disabled: true },
];

const columns = [
  { key: "name", label: "app.contacts.name" },
  { key: "phone", label: "app.contacts.phone", width: 160 },
  { key: "email", label: "app.contacts.email", width: 210 },
  { key: "company", label: "app.contacts.company", width: 160 },
  { key: "title", label: "app.contacts.jobTitle", width: 140 },
  { key: "source", label: "common.source", width: 90 },
  { key: "actions", label: "common.actions", width: 126 },
];
const filteredRows = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return rows.value;
  return rows.value.filter((row) => [row.name, row.company, row.title, contactPrimaryPhone(row), contactPrimaryEmail(row)]
    .some((value) => String(value || "").toLowerCase().includes(search)));
});
const totalPages = computed(() => Math.ceil(filteredRows.value.length / PAGE_SIZE));
const pagedRows = computed(() => filteredRows.value.slice((page.value - 1) * PAGE_SIZE, page.value * PAGE_SIZE));
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
watch(totalPages, (pages) => {
  if (page.value > pages) page.value = pages || 1;
});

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

function openCreate() {
  form.value = contactForm();
  autoFullName = "";
  activeTab.value = "basic";
  editorOpen.value = true;
}

function openEdit(row) {
  form.value = contactForm(row);
  autoFullName = "";
  activeTab.value = "basic";
  editorOpen.value = true;
}

function fillFullName() {
  // 自动生成的内容可随姓名继续更新；用户手动改过的全称不被覆盖。
  if (form.value.name && form.value.name !== autoFullName) return;
  autoFullName = `${form.value.lastName || ""}${form.value.firstName || ""}`;
  form.value.name = autoFullName;
}

function onTabKeydown(event, index) {
  let next;
  if (event.key === "ArrowRight") next = (index + 1) % CONTACT_TABS.length;
  else if (event.key === "ArrowLeft") next = (index - 1 + CONTACT_TABS.length) % CONTACT_TABS.length;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = CONTACT_TABS.length - 1;
  else return;
  event.preventDefault();
  activeTab.value = CONTACT_TABS[next].key;
  event.currentTarget.parentElement.children[next]?.focus();
}

async function submit() {
  if (!String(form.value.name || "").trim()) {
    activeTab.value = "basic";
    error.value = t("app.contacts.nameRequired");
    await nextTick();
    fullNameInput.value?.focus();
    return;
  }
  if (await save(form.value)) editorOpen.value = false;
}

function addField(group) {
  form.value[group.key].push({ value: "", type: group.defaultType });
}

function chooseFile(event) {
  importFile(event.target.files?.[0]);
  event.target.value = "";
}
</script>

<template>
  <PageShell fill :title="$t('quick.contacts')" :description="$t('app.contacts.description')">
    <template #actions>
      <button type="button" class="btn" :disabled="busy" @click="sync">{{ $t("app.sync") }}</button>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn btn-primary" :disabled="busy" @click="openCreate">
          {{ $t("app.contacts.add") }}
        </button>
        <ActionMenu :label="$t('app.import')" :items="importItems" :disabled="busy" @select="fileInput?.click()" />
        <ActionMenu :label="$t('app.export')" :items="exportItems" :disabled="busy" @select="exportFile" />
        <button type="button" class="btn btn-danger" :disabled="!selected.length || busy" @click="deleteOpen = true">{{ $t("common.delete") }}</button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input v-model="keyword" class="input search-input" type="search" :placeholder="$t('common.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <button type="button" class="btn search-btn" @click="applySearch">{{ $t("common.search") }}</button>
        </div>
      </div>
      <input ref="fileInput" type="file" accept=".vcf,text/vcard,text/x-vcard" hidden @change="chooseFile" />
    </div>

    <DataTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading" :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.contacts.empty')" @row-dblclick="openEdit">
      <template #cell-name="{ row }"><span class="contact-name"><AppIcon name="app-contacts" />{{ row.name || "—" }}</span></template>
      <template #cell-phone="{ row }">{{ contactPrimaryPhone(row) || "—" }}</template>
      <template #cell-email="{ row }">{{ contactPrimaryEmail(row) || "—" }}</template>
      <template #cell-company="{ row }">{{ row.company || "—" }}</template>
      <template #cell-title="{ row }">{{ row.title || "—" }}</template>
      <template #cell-source="{ row }">{{ row.source || "—" }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" @click.stop="openEdit(row)">{{ $t("common.edit") }}</button>
          <button type="button" class="btn btn-danger" @click.stop="selected = [row.id]; deleteOpen = true">{{ $t("common.delete") }}</button>
        </div>
      </template>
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
      <form class="dialog contact-editor" @submit.prevent="submit">
        <h3 class="dialog-title">{{ form.id ? $t("app.contacts.edit") : $t("app.contacts.add") }}</h3>
        <div class="contact-tabs" role="tablist" :aria-label="$t('app.contacts.edit')">
          <button
            v-for="(tab, index) in CONTACT_TABS"
            :id="`contact-tab-${tab.key}`"
            :key="tab.key"
            type="button"
            role="tab"
            class="contact-tab"
            :class="{ active: activeTab === tab.key }"
            :aria-selected="activeTab === tab.key"
            :aria-controls="`contact-panel-${tab.key}`"
            :tabindex="activeTab === tab.key ? 0 : -1"
            @click="activeTab = tab.key"
            @keydown="onTabKeydown($event, index)"
          >{{ $t(tab.label) }}</button>
        </div>
        <div class="editor-body">
          <section v-if="activeTab === 'basic'" id="contact-panel-basic" class="basic-panel" role="tabpanel" aria-labelledby="contact-tab-basic">
            <label class="field"><span>{{ $t("app.contacts.lastName") }}</span><input v-model="form.lastName" class="input" @input="fillFullName" /></label>
            <label class="field"><span>{{ $t("app.contacts.firstName") }}</span><input v-model="form.firstName" class="input" @input="fillFullName" /></label>
            <label class="field"><span>{{ $t("app.contacts.fullName") }}</span><input ref="fullNameInput" v-model="form.name" class="input" @input="autoFullName = ''" /></label>
            <label class="field"><span>{{ $t("app.contacts.nickname") }}</span><input v-model="form.nickname" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.namePrefix") }}</span><input v-model="form.namePrefix" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.nameSuffix") }}</span><input v-model="form.nameSuffix" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.company") }}</span><input v-model="form.company" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.department") }}</span><input v-model="form.department" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.jobTitle") }}</span><input v-model="form.title" class="input" /></label>
            <label class="field"><span>{{ $t("app.contacts.website") }}</span><input v-model="form.website" class="input" /></label>
          </section>
          <section
            v-else-if="activeGroup"
            :id="`contact-panel-${activeGroup.key}`"
            class="field-group"
            role="tabpanel"
            :aria-labelledby="`contact-tab-${activeGroup.key}`"
          >
            <div v-for="(item, index) in form[activeGroup.key]" :key="index" class="field-row">
              <select v-model="item.type" class="select"><option v-for="[value, label] in activeGroup.types" :key="value" :value="value">{{ $t(label) }}</option></select>
              <input v-model="item.value" class="input" :placeholder="$t(activeGroup.label)" />
              <button v-if="form[activeGroup.key].length > 1" type="button" class="btn btn-danger" :aria-label="$t('common.delete')" @click="form[activeGroup.key].splice(index, 1)"><AppIcon name="trash" /></button>
            </div>
            <button type="button" class="btn btn-primary" @click="addField(activeGroup)">{{ $t("app.contacts.addField") }}</button>
          </section>
          <section v-else id="contact-panel-note" role="tabpanel" aria-labelledby="contact-tab-note">
            <label class="field"><span>{{ $t("app.contacts.note") }}</span><textarea v-model="form.note" class="input textarea" rows="10"></textarea></label>
          </section>
        </div>
        <div class="dialog-actions"><button type="button" class="btn" @click="editorOpen = false">{{ $t("common.cancel") }}</button><button type="submit" class="btn btn-primary">{{ $t("common.save") }}</button></div>
      </form>
    </div>

    <DialogShell v-model:open="deleteOpen" :title="$t('common.delete')">
      <p class="dialog-text">{{ $t("app.contacts.deleteConfirm") }}</p>
      <template #actions>
        <button type="button" class="btn" @click="deleteOpen = false">{{ $t("common.cancel") }}</button>
        <button type="button" class="btn btn-danger" @click="remove(selected); deleteOpen = false">{{ $t("common.delete") }}</button>
      </template>
    </DialogShell>
  </PageShell>
</template>

<style scoped>
.contact-name { display: inline-flex; align-items: center; gap: 8px; color: var(--text); }
.contact-name svg { width: 18px; height: 18px; color: var(--accent); }
.row-actions { display: flex; gap: 6px; }
.row-actions .btn { height: 26px; padding: 0 8px; font-size: 12px; }
.contact-editor { width: 720px; }
.contact-tabs { display: flex; flex: none; overflow-x: auto; border-bottom: 1px solid var(--border); }
.contact-tab { flex: 1; min-width: 72px; min-height: 38px; padding: 0 10px; border: 0; border-bottom: 2px solid transparent; background: transparent; color: var(--text-soft); white-space: nowrap; }
.contact-tab:hover { background: var(--hover); }
.contact-tab.active { border-bottom-color: var(--accent); color: var(--accent); font-weight: 600; }
.contact-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.editor-body { height: min(430px, 56vh); padding: 16px 2px 4px; overflow-y: auto; }
.basic-panel { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.field { display: flex; flex-direction: column; gap: 6px; }
.field > span { color: var(--text-soft); font-size: 12px; }
.field-group { padding: 2px; }
.field-row { display: flex; gap: 8px; margin-bottom: 8px; }
.field-row .select { width: 116px; }
.field-row .input { flex: 1; min-width: 0; }
.field-row .btn svg { width: 16px; height: 16px; }
.textarea { height: auto; padding: 8px 10px; resize: vertical; }
</style>
