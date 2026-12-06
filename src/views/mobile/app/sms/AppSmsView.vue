<!-- 短信：对应 Nas.Android AppSmsActivity / Info / Edit。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { browserOpen } from "@/api";
import { SMS_TYPES as TYPES, smsPayload as payload, smsTypeLabel as typeLabel, useSms } from "@/composables/useSms";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { useBackHandler } from "@/composables/useBackHandler";
import "../app.css";

const { rows, selected, busy, error, notice, load, sync, save: saveSms, remove, systemImport, importFile: importSms, systemExport, exportFile: exportSms } = useSms();
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const deleteTarget = ref(null);
const typePicking = ref(false);

// 系统返回键：最上层先关（确认框 → 类型选择 → 编辑器 → 详情 → 多选），
// 编辑器复用 requestCloseEditor 以保留未保存丢弃确认。
useBackHandler(dialog, () => { dialog.value = null; });
useBackHandler(typePicking, () => { typePicking.value = false; });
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
      { key: "exportSystem", label: t("app.sms.exportSystem") },
      { key: "exportFile", label: t("app.exportFile") },
    ];
  }
  return [
    { key: "sync", label: t("app.sync") },
    { key: "importSystem", label: t("app.sms.importSystem") },
    { key: "importFile", label: t("app.importFile") },
    { key: "select", label: t("app.select") },
  ];
});

function text(value) {
  return value === null || value === undefined ? "" : String(value);
}

function blankForm() {
  return payload({ type: 1, date: Date.now(), source: "nas" }, false);
}

function openCreate() {
  form.value = blankForm();
  original.value = JSON.stringify(form.value);
  detail.value = null;
  editor.value = true;
}

function openEdit(row) {
  if (!row) {
    return;
  }
  form.value = payload(row);
  original.value = JSON.stringify(form.value);
  detail.value = row;
  editor.value = true;
}

async function save() {
  const saved = await saveSms(form.value);
  if (!saved) return;
  editor.value = false;
  detail.value = form.value.id ? saved : null;
}

function requestCloseEditor() {
  if (JSON.stringify(form.value) !== original.value) {
    dialog.value = "discard";
    return;
  }
  editor.value = false;
}

function pickType(value) {
  form.value.type = value;
  typePicking.value = false;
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

async function exportSystem() {
  await systemExport();
  selectMode.value = false;
}

function requestSystemImport() {
  if (!busy.value) dialog.value = "systemImport";
}

async function confirmSystemImport() {
  dialog.value = null;
  await systemImport();
}

async function importFile(event) {
  await importSms(event.target.files?.[0]);
  event.target.value = "";
}

function exportFile(format) {
  exportSms(format);
  dialog.value = null;
  if (selectMode.value) selectMode.value = false;
}

function fieldHref(address) {
  return `smsto:${encodeURIComponent(text(address).trim())}`;
}

async function openSms(address) {
  const target = text(address).trim();
  if (!target) {
    return;
  }
  try {
    await browserOpen(`smsto:${target}`);
  } catch (e) {
    error.value = errorText(e);
  }
}

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importSystem") requestSystemImport();
  else if (key === "importFile") fileInput.value?.click();
  else if (key === "select") selectMode.value = true;
  else if (key === "selectAll") selectAll();
  else if (key === "invert") invertSelection();
  else if (key === "exit") exitSelect();
  else if (key === "exportSystem") exportSystem();
  else if (key === "exportFile") dialog.value = "export";
}

onMounted(load);
// KeepAlive 缓存下重新激活时 onMounted 不会再执行，需在此恢复顶栏菜单的挂载状态
onActivated(() => {
  active.value = true;
  load();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div class="ap-page sms-page" :class="{ 'sms-home': !editor && !detail }">
    <Teleport v-if="active && !editor && !detail" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor && !detail">
      <div class="ap-list sms-list">
        <div v-for="row in rows" :key="row.id" class="ap-row sms-row">
          <div class="ap-row-btn" @click="selectMode ? toggleSelect(row) : detail = row">
            <input v-if="selectMode" type="checkbox" class="ap-check sms-check" :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)" />
            <span class="ap-icon sms-list-icon">
              <AppIcon name="chat" />
            </span>
            <span class="ap-body">
              <span class="ap-name sms-address">{{ row.address || "—" }}</span>
              <span class="sms-text">{{ row.body || "—" }}</span>
              <span class="sms-meta">
                <span class="sms-date">{{ formatShortTime(row.date) }}</span>
                <span v-if="row.source" class="ap-tag sms-source">{{ row.source }}</span>
              </span>
            </span>
          </div>
        </div>
      </div>
      <p v-if="!rows.length" class="ap-empty sms-empty" @click="requestSystemImport">
        {{ $t("app.sms.empty") }}
      </p>
      <button v-if="!selectMode" type="button" class="ap-fab" :aria-label="$t('app.sms.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="detail = null">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ $t("app.sms.detail") }}</span>
      </div>
      <div class="ap-subbody sms-detail-body">
        <div class="sms-section-title">{{ $t("app.sms.basic") }}</div>
        <div class="sms-card">
          <a class="sms-detail-row linked" :href="fieldHref(detail.address)" @click.prevent="openSms(detail.address)">
            <span class="sms-detail-copy">
              <span class="sms-detail-label">{{ $t("app.sms.address") }}</span>
              <span class="sms-detail-value">{{ detail.address || "—" }}</span>
            </span>
            <AppIcon class="sms-detail-arrow" name="chevron-right" />
          </a>
          <div class="sms-card-divider"></div>
          <div class="sms-detail-row">
            <span class="sms-detail-copy">
              <span class="sms-detail-label">{{ $t("app.sms.date") }}</span>
              <span class="sms-detail-value">{{ formatShortTime(detail.date) }}</span>
            </span>
          </div>
          <div class="sms-card-divider"></div>
          <div class="sms-detail-row">
            <span class="sms-detail-copy">
              <span class="sms-detail-label">{{ $t("app.sms.status") }}</span>
              <span class="sms-detail-value">{{ typeLabel(detail.type) }}</span>
            </span>
          </div>
        </div>

        <div class="sms-section-title">{{ $t("app.sms.body") }}</div>
        <div class="sms-card sms-body-card">
          <p class="sms-body-text">{{ detail.body || "—" }}</p>
        </div>
      </div>
      <div class="ap-bottom-actions sms-bottom-actions">
        <button type="button" class="btn btn-primary" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="btn btn-danger" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="requestCloseEditor">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ form.id ? $t("app.sms.edit") : $t("app.sms.add") }}</span>
        <button type="button" :aria-label="$t('common.save')" @click="save">
          <AppIcon name="check" />
        </button>
      </div>
      <div class="ap-subbody sms-edit-body">
        <div class="sms-card sms-edit-row">
          <span class="sms-edit-icon">
            <AppIcon name="phone" />
          </span>
          <input v-model="form.address" class="sms-input" inputmode="tel" :placeholder="$t('app.sms.address')" />
        </div>

        <div v-if="form.id" class="sms-card sms-edit-row sms-type-row" role="button" @click="typePicking = true">
          <span class="sms-edit-icon">
            <AppIcon name="label" />
          </span>
          <span class="sms-type-value">{{ typeLabel(form.type) }}</span>
          <AppIcon class="sms-type-arrow" name="chevron-right" />
        </div>

        <div class="sms-card sms-body-card">
          <div class="sms-body-head">
            <span class="sms-edit-icon">
              <AppIcon name="chat" />
            </span>
            <textarea v-model="form.body" class="sms-textarea" :placeholder="$t('app.sms.body')" rows="6"></textarea>
          </div>
          <span class="sms-count">{{ $t("app.sms.charCount", { count: String(form.body || "").length }) }}</span>
        </div>
      </div>
    </div>

    <div v-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.sms.deleteConfirm") }}</p>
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
        <h3>{{ $t("app.sms.importSystem") }}</h3>
        <p class="ap-hint">{{ $t("app.sms.importSystemConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-primary" @click="confirmSystemImport">{{ $t("common.confirm") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'export'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.exportFormat") }}</h3>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="exportFile('json')">JSON</button>
          <button type="button" class="btn" @click="exportFile('csv')">CSV</button>
          <button type="button" class="btn" @click="exportFile('txt')">TXT</button>
        </div>
      </div>
    </div>

    <div v-else-if="typePicking" class="ap-dialog-mask" @click.self="typePicking = false">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.sms.typePicker") }}</h3>
        <div class="ap-dialog-list">
          <button v-for="item in TYPES" :key="item.value" type="button" class="ap-dialog-item"
            :class="{ active: Number(form.type) === item.value }" @click="pickType(item.value)">
            {{ $t(item.label) }}
          </button>
        </div>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="typePicking = false">{{ $t("common.cancel") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sms-home {
  position: relative;
  padding-bottom: 0;
}

.sms-list {
  padding-bottom: 80px;
}

.sms-row {
  padding-top: 12px;
  border: 0;
  background: var(--row-bg);
}

.sms-row::after {
  content: "";
  display: block;
  height: 1px;
  margin-top: 12px;
  background: var(--border);
}

.sms-row .ap-row-btn {
  min-height: 40px;
  padding: 0 12px;
  gap: 0;
}

.sms-check {
  margin-right: 12px;
}

.sms-list-icon {
  width: 40px;
  height: 40px;
  padding: 6px;
  background: var(--brand-soft);
  color: var(--brand);
}

.sms-row .ap-body {
  gap: 0;
  margin: 0 12px;
}

.sms-address {
  font-size: 16px;
}

.sms-text {
  display: -webkit-box;
  overflow: hidden;
  margin-top: 2px;
  color: var(--text);
  font-size: 13px;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 1;
  white-space: normal;
  word-break: break-all;
}

.sms-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 16px;
  margin-top: 2px;
}

.sms-date {
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.2;
}

.sms-source {
  min-height: 0;
  padding: 2px 6px;
  font-size: 10px;
  line-height: 1.2;
}

.sms-empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  color: var(--brand);
  font-size: 16px;
  text-align: center;
}

.sms-detail-body {
  padding: 0 16px 104px;
}

.sms-section-title {
  margin: 16px 0 8px 4px;
  color: var(--text);
  font-size: 14px;
  font-weight: 700;
  line-height: 1.25;
}

.sms-card {
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.sms-detail-row {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px;
  color: var(--text);
  text-decoration: none;
}

.sms-detail-row.linked:active {
  background: var(--hover);
}

.sms-detail-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}

.sms-detail-label {
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.3;
}

.sms-detail-value {
  color: var(--text);
  font-size: 14px;
  line-height: 1.4;
  word-break: break-all;
}

.sms-detail-arrow {
  flex: none;
  width: 20px;
  height: 20px;
  margin-left: 8px;
  color: var(--text-soft);
}

.sms-card-divider {
  height: 1px;
  margin: 0 12px;
  background: var(--border);
}

.sms-body-card {
  padding: 12px;
}

.sms-body-text {
  margin: 0;
  color: var(--text);
  font-size: 14px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}

.sms-bottom-actions {
  gap: 16px;
  padding: 8px 16px calc(8px + var(--inset-bottom));
  border-top: 0;
}

.sms-edit-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 12px 16px 24px;
}

.sms-edit-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 56px;
  padding: 8px 16px;
}

.sms-edit-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 8px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}

.sms-input {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.sms-input::placeholder,
.sms-textarea::placeholder {
  color: var(--text-soft);
}

.sms-type-row {
  cursor: pointer;
}

.sms-type-row:active {
  background: var(--hover);
}

.sms-type-value {
  flex: 1;
  color: var(--text);
  font-size: 14px;
}

.sms-type-arrow {
  flex: none;
  width: 20px;
  height: 20px;
  color: var(--text-soft);
}

.sms-body-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.sms-textarea {
  flex: 1;
  min-width: 0;
  min-height: 160px;
  padding: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text);
  font-family: inherit;
  font-size: 14px;
  line-height: 1.6;
  resize: vertical;
}

.sms-count {
  display: block;
  margin-top: 8px;
  color: var(--text-soft);
  font-size: 12px;
  text-align: right;
}

.ap-dialog-list {
  display: flex;
  flex-direction: column;
}

.ap-dialog-item {
  min-height: 44px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--text);
  font-size: 14px;
  text-align: left;
  padding: 0 12px;
}

.ap-dialog-item.active {
  background: var(--brand-soft);
  color: var(--brand);
  font-weight: 700;
}

.ap-dialog-item:active {
  background: var(--hover);
}
</style>
