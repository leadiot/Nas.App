<!-- 短信：对应 Nas.Android AppSmsActivity / Info / Edit。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScCheckbox from "@/components/ScCheckbox.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScCard from "@/components/ScCard.vue";
import ScFab from "@/components/ScFab.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScPage from "@/components/ScPage.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { browserOpen } from "@/api";
import { SMS_TYPES as TYPES, smsPayload as payload, smsTypeLabel as typeLabel, useSms } from "@/composables/useSms";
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

// 系统返回键：确认框 / 类型选择 / 详情 / 编辑器的关闭由 ScDialog、ScFullscreenDialog
// 的 :back 内聚接管（编辑器复用 requestCloseEditor 保留未保存确认），这里只管多选模式。
useBackHandler(selectMode, exitSelect);

const menuItems = computed(() => {
  if (selectMode.value) {
    return [
      { key: "selectAll", labelKey: "common.action.selectAll" },
      { key: "invert", labelKey: "common.action.invertSelection" },
      { key: "exitSelect", labelKey: "common.action.exitSelect" },
      { key: "divider3", divider: true },
      { key: "exportSystem", labelKey: "app.sms.exportSystem" },
      { key: "exportFile", labelKey: "common.action.exportFile" },
    ];
  }
  return [
    { key: "sync", labelKey: "common.action.sync" },
    { key: "select", labelKey: "common.action.select" },
    { key: "divider2", divider: true },
    { key: "importSystem", labelKey: "app.sms.importSystem" },
    { key: "importFile", labelKey: "common.action.importFile" },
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
  <ScPage :title="$t('menu.app.sms')" :back="true" layout="fill">
    <template #actions>
      <template v-if="active && !editor && !detail">
        <ScPopupMenu :items="menuItems" align="end" @select="onMenu" />
      </template>
    </template>

    <ScPanel surface>
      <ScList :empty="!rows.length">
        <ScListItem v-for="row in rows" :key="row.id" :arrow="false"
          @click="selectMode ? toggleSelect(row) : (detail = row)">
          <template #leading>
            <ScCheckbox v-if="selectMode" class="sms-check" :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)" />
          </template>
          <template #icon>
            <ScIcon name="chat" />
          </template>
          <span class="cell-title">{{ row.address || "—" }}</span>
          <span class="cell-sub">{{ row.body || "—" }}</span>
          <span class="cell-meta">
            <span>{{ formatShortTime(row.date) }}</span>
            <span v-if="row.source" class="cell-tag">{{ row.source }}</span>
          </span>
        </ScListItem>
        <template #empty>
          <button type="button" class="sms-empty" @click="requestSystemImport">
            {{ $t("app.sms.empty") }}
          </button>
        </template>
      </ScList>
    </ScPanel>
    <ScFab v-if="!selectMode && !editor && !detail" :aria-label="$t('app.sms.add')" @click="openCreate">
      <ScIcon name="add" />
    </ScFab>
    <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />

    <ScFullscreenDialog :open="detail" :title='$t("app.sms.detail")' :back="() => (detail = null)"
      body-class="sms-detail-body">
      <div class="sms-section-title">{{ $t("app.sms.basic") }}</div>
      <ScCard bare>
        <a class="sms-detail-row linked" :href="fieldHref(detail.address)" @click.prevent="openSms(detail.address)">
          <span class="sms-detail-copy">
            <span class="sms-detail-label">{{ $t("app.sms.address") }}</span>
            <span class="sms-detail-value">{{ detail.address || "—" }}</span>
          </span>
          <ScIcon name="chevron_right" :size="20" color="var(--sc-on-surface-variant)" />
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
      </ScCard>

      <div class="sms-section-title">{{ $t("app.sms.body") }}</div>
      <ScCard bare class="sms-body-card">
        <p class="sms-body-text">{{ detail.body || "—" }}</p>
      </ScCard>
      <template #footer>
        <div class="ap-bottom-actions">
          <ScButton type="primary" block @click="openEdit(detail)">{{ $t("common.action.edit") }}</ScButton>
          <ScButton type="danger" block @click="requestDelete(detail)">{{ $t("common.action.delete") }}</ScButton>
        </div>
      </template>
    </ScFullscreenDialog>

    <ScFullscreenDialog :open="editor" :title='form.id ? $t("app.sms.edit") : $t("app.sms.add")'
      :back="requestCloseEditor" body-class="sms-edit-body">
      <template #actions>
        <button type="button" :aria-label="$t('common.action.save')" @click="save">
          <ScIcon name="check" />
        </button>
      </template>
      <ScCard bare class="sms-edit-row">
        <span class="sms-edit-icon">
          <ScIcon name="call" />
        </span>
        <input v-model="form.address" class="sms-input" inputmode="tel" :placeholder="$t('app.sms.address')" />
      </ScCard>

      <ScCard bare v-if="form.id" class="sms-edit-row sms-type-row" role="button" @click="typePicking = true">
        <span class="sms-edit-icon">
          <ScIcon name="label" />
        </span>
        <span class="sms-type-value">{{ typeLabel(form.type) }}</span>
        <ScIcon name="chevron_right" :size="20" color="var(--sc-on-surface-variant)" />
      </ScCard>

      <ScCard bare class="sms-body-card">
        <div class="sms-body-head">
          <span class="sms-edit-icon">
            <ScIcon name="chat" />
          </span>
          <textarea v-model="form.body" class="sms-textarea" :placeholder="$t('app.sms.body')" rows="6"></textarea>
        </div>
        <span class="sms-count">{{ $t("app.sms.charCount", { count: String(form.body || "").length }) }}</span>
      </ScCard>
    </ScFullscreenDialog>

    <ScDialog :open="!!dialog"
      :title="dialog === 'delete' ? $t('common.action.delete') : dialog === 'systemImport' ? $t('app.sms.importSystem') : dialog === 'export' ? $t('app.base.exportFormat') : dialog === 'discard' ? $t('app.base.unsavedTitle') : ''"
      @close="dialog = null">
      <p v-if="dialog === 'delete'" class="ap-hint">{{ $t("app.sms.deleteConfirm") }}</p>
      <p v-else-if="dialog === 'discard'" class="ap-hint">{{ $t("app.base.unsavedConfirm") }}</p>
      <p v-else-if="dialog === 'systemImport'" class="ap-hint">{{ $t("app.sms.importSystemConfirm") }}</p>
      <template #actions>
        <template v-if="dialog === 'delete'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'discard'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="dialog = null; editor = false">{{ $t("app.base.discard") }}</ScButton>
          <ScButton type="primary" @click="dialog = null; save()">{{ $t("common.action.save") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'systemImport'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" @click="confirmSystemImport">{{ $t("common.action.confirm") }}</ScButton>
        </template>
        <template v-else>
          <ScButton @click="exportFile('json')">JSON</ScButton>
          <ScButton @click="exportFile('csv')">CSV</ScButton>
          <ScButton @click="exportFile('txt')">TXT</ScButton>
        </template>
      </template>
    </ScDialog>

    <ScDialog v-model:open="typePicking" :title="$t('app.sms.typePicker')">
      <div class="sms-type-list">
        <button v-for="item in TYPES" :key="item.value" type="button" class="sms-type-item"
          :class="{ active: Number(form.type) === item.value }" @click="pickType(item.value)">
          {{ $t(item.label) }}
        </button>
      </div>
      <template #actions>
        <ScButton @click="typePicking = false">{{ $t("common.action.cancel") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 沿用旧居中确认框的等宽操作按钮，其余外观交给 ScDialog。 */
:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

.sms-check {
  margin-right: 12px;
}

/* 空态点击导入：ScList 内建空态提供居中骨架，这里只保留文案外观与点击热区。 */
.sms-empty {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 16px;
  text-align: center;
  cursor: pointer;
}

:deep(.sc-fullscreen-dialog__body.sms-detail-body) {
  padding: 0 16px 104px;
}

.sms-section-title {
  margin: 16px 0 8px 4px;
  color: var(--sc-on-surface);
  font-size: 14px;
  font-weight: 700;
  line-height: 1.25;
}

.sms-detail-row {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px;
  color: var(--sc-on-surface);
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
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  line-height: 1.3;
}

.sms-detail-value {
  color: var(--sc-on-surface);
  font-size: 14px;
  line-height: 1.4;
  word-break: break-all;
}

.sms-card-divider {
  height: 1px;
  margin: 0 12px;
  background: var(--sc-outline);
}

.sms-body-card {
  padding: 12px;
}

.sms-body-text {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: 14px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}

:deep(.sc-fullscreen-dialog__body.sms-edit-body) {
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
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.sms-input {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 14px;
}

.sms-input::placeholder,
.sms-textarea::placeholder {
  color: var(--sc-on-surface-variant);
}

.sms-type-row {
  cursor: pointer;
}

.sms-type-row:active {
  background: var(--hover);
}

.sms-type-value {
  flex: 1;
  color: var(--sc-on-surface);
  font-size: 14px;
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
  color: var(--sc-on-surface);
  font-family: inherit;
  font-size: 14px;
  line-height: 1.6;
  resize: vertical;
}

.sms-count {
  display: block;
  margin-top: 8px;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  text-align: right;
}

.sms-type-list {
  display: flex;
  flex-direction: column;
}

.sms-type-item {
  min-height: 44px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 14px;
  text-align: left;
  padding: 0 12px;
}

.sms-type-item.active {
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 700;
}

.sms-type-item:active {
  background: var(--hover);
}
</style>
