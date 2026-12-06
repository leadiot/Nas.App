<!-- 联系人：对应 Nas.Android AppContactsActivity / Info / Edit。 -->
<script setup>
import { computed, onDeactivated, onMounted, onActivated, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { browserOpen } from "@/api";
import {
  CONTACT_FIELD_GROUPS as FIELD_GROUPS,
  contactEntries as fieldEntries,
  contactForm,
  contactPrimaryPhone as primaryPhone,
  useContacts,
} from "@/composables/useContacts";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { useBackHandler } from "@/composables/useBackHandler";
import "../app.css";

const baseGroups = FIELD_GROUPS.slice(0, 3);
const moreGroups = FIELD_GROUPS.slice(3);
const { rows, selected, busy, error, notice, load, sync, save: saveContact, remove, systemImport, importFile: importContact, systemExport, exportFile } = useContacts();
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const moreExpanded = ref(false);
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const deleteTarget = ref(null);

// 系统返回键：最上层先关（确认框 → 编辑器 → 详情 → 多选），
// 编辑器复用 requestCloseEditor 以保留未保存丢弃确认。
useBackHandler(dialog, () => { dialog.value = null; });
useBackHandler(editor, requestCloseEditor);
useBackHandler(detail, () => { detail.value = null; });
useBackHandler(selectMode, exitSelect);

const menuItems = computed(() => {
  if (selectMode.value) {
    return [
      { key: "sync", label: t("app.sync") },
      { key: "selectAll", label: t("app.selectAll") },
      { key: "invert", label: t("app.invertSelection") },
      { key: "exit", label: t("app.exitSelect") },
      { key: "exportSystem", label: t("app.contacts.exportSystem") },
      { key: "exportFile", label: t("app.exportFile") },
    ];
  }
  return [
    { key: "sync", label: t("app.sync") },
    { key: "importSystem", label: t("app.contacts.importSystem") },
    { key: "importFile", label: t("app.importFile") },
    { key: "select", label: t("app.select") },
  ];
});

function text(value) {
  return value === null || value === undefined ? "" : String(value);
}

function typeLabel(group, type) {
  const found = group.types.find(([value]) => value === type);
  return found ? t(found[1]) : type || group.defaultType;
}

function hasMoreData(row) {
  return ["company", "title", "department", "nickname", "website", "note"].some((key) => text(row?.[key]).trim())
    || moreGroups.some((group) => fieldEntries(row, group).length > 0);
}

function openCreate() {
  form.value = contactForm();
  original.value = JSON.stringify(form.value);
  detail.value = null;
  moreExpanded.value = false;
  editor.value = true;
}

function openEdit(row) {
  if (!row) {
    return;
  }
  form.value = contactForm(row);
  original.value = JSON.stringify(form.value);
  moreExpanded.value = hasMoreData(row);
  detail.value = row;
  editor.value = true;
}

function addField(group) {
  form.value[group.key].push({ value: "", type: group.defaultType });
}

function removeField(group, index) {
  form.value[group.key].splice(index, 1);
}

async function save() {
  const result = await saveContact(form.value);
  if (!result) return;
  editor.value = false;
  detail.value = result.editing ? result.saved : null;
}

function requestCloseEditor() {
  if (JSON.stringify(form.value) !== original.value) {
    dialog.value = "discard";
    return;
  }
  editor.value = false;
}

function requestDelete(row) {
  deleteTarget.value = row;
  dialog.value = "delete";
}

async function confirmDelete() {
  if (!deleteTarget.value) return;
  await remove([deleteTarget.value.id]);
  deleteTarget.value = null;
  detail.value = null;
  dialog.value = null;
}

function toggleSelect(row) {
  const index = selected.value.indexOf(row.id);
  if (index >= 0) {
    selected.value.splice(index, 1);
  } else {
    selected.value.push(row.id);
  }
}

function selectAll() {
  selected.value = rows.value.map((row) => row.id);
}

function invertSelection() {
  selected.value = rows.value.filter((row) => !selected.value.includes(row.id)).map((row) => row.id);
}

function exitSelect() {
  selectMode.value = false;
  selected.value = [];
}

function requestSystemImport() {
  if (!busy.value) dialog.value = "systemImport";
}

async function confirmSystemImport() {
  dialog.value = null;
  await systemImport();
}

function exportSystem() {
  systemExport().then(() => { selectMode.value = false; });
}

async function importFile(event) {
  const file = event.target.files?.[0];
  await importContact(file);
  event.target.value = "";
}

function exportVcf() {
  exportFile();
  selectMode.value = false;
}

function fieldHref(group, value) {
  return group.prefix ? `${group.prefix}${encodeURIComponent(value)}` : null;
}

function websiteHref(value) {
  const website = text(value).trim();
  return /^https?:\/\//i.test(website) ? website : `https://${website}`;
}

async function openWebsite(value) {
  try {
    await browserOpen(websiteHref(value));
  } catch (e) {
    error.value = errorText(e);
  }
}

const staticSections = computed(() => {
  const row = detail.value;
  if (!row) return [];
  return [
    {
      key: "company",
      title: t("app.contacts.organization"),
      rows: [
        { icon: "doc-office", label: t("app.contacts.company"), value: row.company },
        { icon: "doc-text", label: t("app.contacts.jobTitle"), value: row.title },
        { icon: "users", label: t("app.contacts.department"), value: row.department },
      ],
    },
    {
      key: "personal",
      title: t("app.contacts.personal"),
      rows: [
        { icon: "app-contacts", label: t("app.contacts.nickname"), value: row.nickname },
        { icon: "globe", label: t("app.contacts.website"), value: row.website, website: true },
        { icon: "doc-text", label: t("app.contacts.note"), value: row.note, multiline: true },
      ],
    },
  ].map((section) => ({ ...section, rows: section.rows.filter((item) => text(item.value).trim()) }))
    .filter((section) => section.rows.length);
});

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importSystem") requestSystemImport();
  else if (key === "importFile") fileInput.value?.click();
  else if (key === "select") selectMode.value = true;
  else if (key === "selectAll") selectAll();
  else if (key === "invert") invertSelection();
  else if (key === "exit") exitSelect();
  else if (key === "exportSystem") exportSystem();
  else if (key === "exportFile") exportVcf();
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(load);
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div class="ap-page contacts-page" :class="{ 'contacts-home': !editor && !detail }">
    <Teleport v-if="active && !editor && !detail" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor && !detail">
      <div class="ap-list contacts-list">
        <div v-for="row in rows" :key="row.id" class="ap-row contacts-row">
          <div class="ap-row-btn" @click="selectMode ? toggleSelect(row) : detail = row">
            <input v-if="selectMode" type="checkbox" class="ap-check contacts-check"
              :checked="selected.includes(row.id)" @click.stop="toggleSelect(row)" />
            <span class="ap-icon contacts-list-icon">
              <AppIcon name="app-contacts" />
            </span>
            <span class="ap-body">
              <span class="ap-name contacts-name">{{ row.name }}</span>
              <span class="contacts-subline">
                <span class="contacts-phone">{{ primaryPhone(row) }}</span>
                <span v-if="row.source" class="ap-tag contacts-source">{{ row.source }}</span>
              </span>
            </span>
          </div>
        </div>
      </div>
      <p v-if="!rows.length" class="ap-empty contacts-empty" @click="requestSystemImport">
        {{ $t("app.contacts.empty") }}
      </p>
      <button v-if="!selectMode" type="button" class="ap-fab" :aria-label="$t('app.contacts.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept=".vcf,text/vcard,text/x-vcard" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="detail = null">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ $t("app.contacts.detail") }}</span>
      </div>
      <div class="ap-subbody contacts-detail-body">
        <div class="ap-detail-hero contacts-detail-hero">
          <span class="ap-avatar">{{ Array.from(detail.name || "?")[0].toUpperCase() }}</span>
          <span class="ap-hero-name">{{ detail.name }}</span>
          <span v-if="detail.company || detail.title" class="ap-hero-sub">
            {{ [detail.title, detail.company].filter(Boolean).join(" · ") }}
          </span>
        </div>

        <template v-for="group in FIELD_GROUPS" :key="group.key">
          <template v-if="fieldEntries(detail, group).length">
            <div class="contacts-section-title">{{ $t(group.label) }}</div>
            <div class="contacts-detail-card">
              <template v-for="(item, index) in fieldEntries(detail, group)" :key="`${group.key}-${index}`">
                <div v-if="index" class="contacts-card-divider"></div>
                <component :is="group.prefix ? 'a' : 'div'" class="contacts-detail-row"
                  :class="{ linked: group.prefix }" :href="fieldHref(group, item.value)">
                  <AppIcon :name="group.icon" />
                  <span class="contacts-detail-copy">
                    <span class="contacts-detail-type">{{ typeLabel(group, item.type) }}</span>
                    <span class="contacts-detail-value">{{ item.value }}</span>
                  </span>
                  <AppIcon v-if="group.prefix" class="contacts-detail-arrow" name="chevron-right" />
                </component>
              </template>
            </div>
          </template>
        </template>

        <template v-for="section in staticSections" :key="section.key">
          <div class="contacts-section-title">{{ section.title }}</div>
          <div class="contacts-detail-card">
            <template v-for="(item, index) in section.rows" :key="item.label">
              <div v-if="index" class="contacts-card-divider"></div>
              <component :is="item.website ? 'a' : 'div'" class="contacts-detail-row" :class="{ linked: item.website }"
                :href="item.website ? websiteHref(item.value) : null"
                @click.prevent="item.website && openWebsite(item.value)">
                <AppIcon :name="item.icon" />
                <span class="contacts-detail-copy">
                  <span class="contacts-detail-type">{{ item.label }}</span>
                  <span class="contacts-detail-value" :class="{ multiline: item.multiline }">{{ item.value }}</span>
                </span>
                <AppIcon v-if="item.website" class="contacts-detail-arrow" name="chevron-right" />
              </component>
            </template>
          </div>
        </template>
      </div>
      <div class="ap-bottom-actions contacts-bottom-actions">
        <button type="button" class="btn btn-primary" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="btn btn-danger" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="requestCloseEditor">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ form.id ? $t("app.contacts.edit") : $t("app.contacts.add") }}</span>
        <button type="button" :aria-label="$t('common.save')" @click="save">
          <AppIcon name="check" />
        </button>
      </div>
      <div class="ap-subbody contacts-edit-body">
        <div class="contacts-edit-avatar">
          <AppIcon name="app-contacts" />
        </div>
        <div class="contacts-name-card">
          <AppIcon name="app-contacts" />
          <input v-model="form.name" :placeholder="$t('app.contacts.name')" maxlength="256" />
        </div>

        <template v-for="group in baseGroups" :key="group.key">
          <div class="contacts-section-title">{{ $t(group.label) }}</div>
          <div class="contacts-edit-card">
            <template v-for="(item, index) in form[group.key]" :key="index">
              <div v-if="index" class="contacts-card-divider"></div>
              <div class="contacts-field-row">
                <AppIcon :name="group.icon" />
                <select v-model="item.type" class="contacts-type-select" :aria-label="$t(group.label)">
                  <option v-for="[value, label] in group.types" :key="value" :value="value">{{ $t(label) }}</option>
                </select>
                <input v-model="item.value" :placeholder="$t(group.label)" />
                <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.delete')"
                  @click="removeField(group, index)">
                  <AppIcon name="trash" />
                </button>
              </div>
            </template>
            <button type="button" class="btn btn-primary btn-plain contacts-add-field" @click="addField(group)">+&nbsp;
              {{
                $t("app.contacts.addField") }}</button>
          </div>
        </template>

        <div v-show="moreExpanded">
          <div class="contacts-section-title">{{ $t("app.contacts.organization") }}</div>
          <div class="contacts-edit-card">
            <div class="contacts-static-input">
              <AppIcon name="office" /><input v-model="form.company" :placeholder="$t('app.contacts.company')" />
            </div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input">
              <AppIcon name="doc-text" /><input v-model="form.title" :placeholder="$t('app.contacts.jobTitle')" />
            </div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input">
              <AppIcon name="users" /><input v-model="form.department" :placeholder="$t('app.contacts.department')" />
            </div>
          </div>

          <template v-for="group in moreGroups" :key="group.key">
            <div class="contacts-section-title">{{ $t(group.label) }}</div>
            <div class="contacts-edit-card">
              <template v-for="(item, index) in form[group.key]" :key="index">
                <div v-if="index" class="contacts-card-divider"></div>
                <div class="contacts-field-row">
                  <AppIcon :name="group.icon" />
                  <select v-model="item.type" class="contacts-type-select" :aria-label="$t(group.label)">
                    <option v-for="[value, label] in group.types" :key="value" :value="value">{{ $t(label) }}</option>
                  </select>
                  <input v-model="item.value" :placeholder="$t(group.label)" />
                  <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.delete')"
                    @click="removeField(group, index)">
                    <AppIcon name="trash" />
                  </button>
                </div>
              </template>
              <button type="button" class="btn btn-primary btn-plain contacts-add-field"
                @click="addField(group)">+&nbsp; {{
                  $t("app.contacts.addField") }}</button>
            </div>
          </template>

          <div class="contacts-section-title">{{ $t("app.contacts.personal") }}</div>
          <div class="contacts-edit-card">
            <div class="contacts-static-input">
              <AppIcon name="app-contacts" /><input v-model="form.nickname"
                :placeholder="$t('app.contacts.nickname')" />
            </div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input">
              <AppIcon name="globe" /><input v-model="form.website" :placeholder="$t('app.contacts.website')"
                inputmode="url" />
            </div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input contacts-note-input">
              <AppIcon name="doc-text" /><textarea v-model="form.note" :placeholder="$t('app.contacts.note')"
                rows="4"></textarea>
            </div>
          </div>
        </div>

        <button type="button" class="contacts-more-toggle" @click="moreExpanded = !moreExpanded">
          {{ $t(moreExpanded ? "app.contacts.hideMore" : "app.contacts.showMore") }}
          <AppIcon name="chevron-right" :class="{ expanded: moreExpanded }" />
        </button>
      </div>
    </div>

    <div v-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.contacts.deleteConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'discard'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <p class="ap-hint">{{ $t("app.unsavedConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="dialog = null; editor = false">{{ $t("app.discard")
            }}</button>
          <button type="button" class="btn" @click="dialog = null; save()">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'systemImport'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.contacts.importSystem") }}</h3>
        <p class="ap-hint">{{ $t("app.contacts.importSystemConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="confirmSystemImport">{{ $t("common.confirm") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.contacts-home {
  position: relative;
  padding-bottom: 0;
}

.contacts-list {
  padding-bottom: 80px;
}

.contacts-row {
  padding-top: 12px;
  border: 0;
  background: var(--row-bg);
}

.contacts-row::after {
  content: "";
  display: block;
  height: 1px;
  margin-top: 12px;
  background: var(--border);
}

.contacts-row .ap-row-btn {
  min-height: 40px;
  padding: 0 12px;
  gap: 0;
}

.contacts-check {
  margin-right: 8px;
}

.contacts-list-icon {
  width: 40px;
  height: 40px;
  padding: 6px;
  background: var(--brand-soft);
  color: var(--brand);
}

.contacts-row .ap-body {
  gap: 0;
  margin: 0 12px;
}

.contacts-name {
  font-size: 16px;
  line-height: 1.25;
}

.contacts-subline {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 16px;
  margin-top: 4px;
}

.contacts-phone {
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.2;
}

.contacts-source {
  min-height: 0;
  padding: 2px 6px;
  font-size: 10px;
  line-height: 1.2;
}

.contacts-empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  color: var(--brand);
  font-size: 16px;
}

.contacts-detail-body,
.contacts-edit-body {
  padding: 0 16px 24px;
}

.contacts-edit-body {
  padding-top: 12px;
}

.contacts-detail-hero {
  gap: 0;
  padding: 32px 0 12px;
}

.contacts-detail-hero .ap-avatar {
  width: 80px;
  height: 80px;
  font-size: 24px;
  font-weight: 700;
}

.contacts-detail-hero .ap-hero-name {
  margin-top: 12px;
  font-size: 20px;
  line-height: 1.25;
}

.contacts-detail-hero .ap-hero-sub {
  margin-top: 4px;
  color: var(--text-soft);
  font-size: 14px;
}

.contacts-section-title {
  margin: 16px 0 8px 4px;
  color: var(--text);
  font-size: 14px;
  font-weight: 700;
  line-height: 1.25;
}

.contacts-detail-card,
.contacts-edit-card,
.contacts-name-card {
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.contacts-detail-row {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px;
  color: var(--text);
  text-decoration: none;
}

.contacts-detail-row.linked:active,
.contacts-field-row button:active,
.contacts-more-toggle:active {
  background: var(--hover);
}

.contacts-detail-row>svg:first-child {
  flex: none;
  width: 24px;
  height: 24px;
  margin-right: 8px;
  color: var(--text-soft);
}

.contacts-detail-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}

.contacts-detail-type {
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.3;
}

.contacts-detail-value {
  display: -webkit-box;
  overflow: hidden;
  color: var(--text);
  font-size: 14px;
  line-height: 1.4;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 4;
}

.contacts-detail-value.multiline {
  white-space: pre-wrap;
}

.contacts-detail-arrow {
  flex: none;
  width: 20px;
  height: 20px;
  margin-left: 8px;
  color: var(--text-soft);
}

.contacts-card-divider {
  height: 1px;
  margin: 0 12px 0 56px;
  background: var(--border);
}

.contacts-bottom-actions {
  gap: 16px;
  padding: 8px 16px calc(8px + var(--inset-bottom));
  border-top: 0;
}

.contacts-edit-avatar {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 72px;
  height: 72px;
  margin: 12px auto 16px;
  border-radius: 50%;
  background: linear-gradient(135deg, var(--brand-soft), var(--panel));
  color: var(--brand);
}

.contacts-edit-avatar svg {
  width: 40px;
  height: 40px;
}

.contacts-name-card {
  display: flex;
  align-items: center;
  padding: 12px;
}

.contacts-name-card svg {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--text-soft);
}

.contacts-name-card input {
  flex: 1;
  min-width: 0;
  margin-left: 8px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 18px;
  font-weight: 700;
}

.contacts-field-row,
.contacts-static-input {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px 8px 12px 12px;
}

.contacts-field-row>svg,
.contacts-static-input>svg {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--text-soft);
}

.contacts-type-select {
  flex: none;
  min-width: 64px;
  max-width: 92px;
  min-height: 28px;
  margin-left: 8px;
  padding: 4px 4px 4px 8px;
  border: 0;
  border-radius: 14px;
  outline: none;
  background: var(--brand-soft);
  color: var(--brand);
  font-size: 12px;
  font-weight: 700;
}

.contacts-field-row input,
.contacts-static-input input,
.contacts-static-input textarea {
  flex: 1;
  min-width: 0;
  margin-left: 8px;
  padding: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.contacts-field-row button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  margin-left: 4px;
  padding: 6px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--text-soft);
}

.contacts-field-row button svg {
  width: 18px;
  height: 18px;
}

.contacts-add-field {
  width: calc(100% - 24px);
  min-height: 36px;
  margin: 0 12px 12px;
  border-radius: 8px;
  font-size: 14px;
}

.contacts-static-input input::placeholder,
.contacts-static-input textarea::placeholder,
.contacts-field-row input::placeholder,
.contacts-name-card input::placeholder {
  color: var(--text-soft);
}

.contacts-note-input {
  align-items: flex-start;
  min-height: 96px;
}

.contacts-note-input>svg {
  margin-top: 2px;
}

.contacts-static-input textarea {
  min-height: 80px;
  resize: vertical;
  line-height: 1.5;
}

.contacts-more-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
  min-height: 40px;
  margin-top: 16px;
  border: 0;
  border-radius: 8px;
  background: var(--brand-soft);
  color: var(--brand);
  font-size: 14px;
  font-weight: 700;
}

.contacts-more-toggle svg {
  width: 18px;
  height: 18px;
  transition: transform 0.15s ease;
}

.contacts-more-toggle svg.expanded {
  transform: rotate(90deg);
}
</style>
