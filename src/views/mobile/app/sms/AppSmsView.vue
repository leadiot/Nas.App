<!-- 短信：对应 Nas.Android AppSmsActivity / Info / Edit。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import {
  browserOpen,
  getSetting,
  setSetting,
  smsDelete,
  smsImport,
  smsList,
  smsSave,
  smsSync,
  smsSystemExport,
  smsSystemImport,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { downloadText, readJsonFile } from "../shared";
import "../app.css";

const CACHE_KEY = "app.sms.cache";
const MIGRATION_KEY = "app.sms.db_migrated";
const TYPES = [
  { value: 1, label: "app.sms.incoming" },
  { value: 2, label: "app.sms.outgoing" },
  { value: 3, label: "app.sms.draft" },
  { value: 4, label: "app.sms.outbox" },
  { value: 5, label: "app.sms.failed" },
  { value: 6, label: "app.sms.queued" },
];
const TEXT_FIELDS = [
  "address",
  "body",
  "person",
  "threadId",
  "subject",
  "serviceCenter",
  "creator",
  "replyPathPresent",
  "source",
  "resId",
  "nasId",
];
const NUMBER_FIELDS = [
  "date",
  "type",
  "protocol",
  "read",
  "status",
  "seen",
  "locked",
  "errorCode",
  "dateSent",
  "priority",
  "deliveryDate",
  "lockedAs",
  "syncTime",
];

const rows = ref([]);
const selected = ref([]);
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const deleteTarget = ref(null);
const typePicking = ref(false);
usePageToast({ error, notice });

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

function typeLabel(type) {
  const found = TYPES.find((item) => item.value === Number(type));
  return found ? t(found.label) : String(type ?? "");
}

function payload(row, includeId = true) {
  const result = { id: includeId ? text(row?.id) : "" };
  for (const key of TEXT_FIELDS) {
    result[key] = text(row?.[key]);
  }
  for (const key of NUMBER_FIELDS) {
    result[key] = Number(row?.[key] || 0) || 0;
  }
  if (!result.type) {
    result.type = 2;
  }
  if (!result.date) {
    result.date = Date.now();
  }
  return result;
}

/** 兼容导出的中文类型名与原生 CSV/JSON 文本。 */
function parseType(value) {
  if (typeof value === "number") {
    return value;
  }
  const raw = text(value).trim();
  const numeric = Number(raw);
  if (raw && Number.isFinite(numeric)) {
    return numeric;
  }
  const found = TYPES.find((item) => t(item.label) === raw);
  if (found) {
    return found.value;
  }
  const aliases = {
    收件箱: 1,
    收件: 1,
    inbox: 1,
    已发送: 2,
    sent: 2,
    草稿: 3,
    draft: 3,
    发件箱: 4,
    outbox: 4,
    发送失败: 5,
    failed: 5,
    待发送: 6,
    queued: 6,
  };
  return aliases[raw.toLowerCase()] || aliases[raw] || 2;
}

function parseDate(value) {
  if (typeof value === "number") {
    return value;
  }
  const raw = text(value).trim();
  if (!raw) {
    return Date.now();
  }
  if (/^\d+$/.test(raw)) {
    return Number(raw);
  }
  const time = Date.parse(raw.replace(/-/g, "/"));
  return Number.isFinite(time) ? time : Date.now();
}

function normalizeImport(item) {
  const value = payload(item, false);
  value.type = parseType(item?.typeCode ?? item?.type);
  value.date = parseDate(item?.date);
  if (item?.dateSent) {
    value.dateSent = parseDate(item.dateSent);
  }
  if (!value.resId) {
    value.resId = `import_${value.date}_${Math.abs(hashText(`${value.address}:${value.body}`))}`;
  }
  if (!value.source) {
    value.source = "Nas.Net";
  }
  return value;
}

function hashText(value) {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) {
    hash = (Math.imul(hash, 31) + value.charCodeAt(index)) | 0;
  }
  return hash;
}

async function migrateLegacyCache() {
  if (await getSetting(MIGRATION_KEY)) {
    return;
  }
  const cache = await getSetting(CACHE_KEY);
  if (cache) {
    const legacy = JSON.parse(cache);
    if (Array.isArray(legacy) && legacy.length) {
      await smsImport(legacy.map(normalizeImport));
    }
  }
  await setSetting(MIGRATION_KEY, "1");
}

async function load() {
  try {
    await migrateLegacyCache();
  } catch (e) {
    error.value = errorText(e);
  }
  try {
    rows.value = (await smsList()) ?? [];
    if (detail.value) {
      detail.value = rows.value.find((row) => row.id === detail.value.id) || null;
    }
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

async function sync() {
  if (busy.value) {
    return;
  }
  busy.value = true;
  try {
    const result = await smsSync();
    if (Number(result?.failed || 0) > 0) {
      error.value = t("app.sms.syncFailed");
    } else {
      notice.value = t("app.syncDone");
    }
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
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
  const address = text(form.value.address).trim();
  if (!address) {
    error.value = t("app.sms.addressRequired");
    return;
  }
  const body = text(form.value.body).trim();
  if (!body) {
    error.value = t("app.sms.bodyRequired");
    return;
  }
  const editing = Boolean(form.value.id);
  try {
    const saved = await smsSave({ ...payload(form.value), address, body });
    editor.value = false;
    detail.value = editing ? saved : null;
    notice.value = t("app.saved");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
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
  if (!deleteTarget.value) {
    return;
  }
  try {
    await smsDelete([deleteTarget.value.id]);
    deleteTarget.value = null;
    detail.value = null;
    dialog.value = null;
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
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

function selectedRows() {
  return rows.value.filter((row) => selected.value.includes(row.id));
}

async function exportSystem() {
  const chosen = selectedRows();
  if (!chosen.length) {
    error.value = t("app.sms.noSelected");
    return;
  }
  if (busy.value) {
    return;
  }
  busy.value = true;
  try {
    const count = await smsSystemExport(chosen.map((row) => row.id));
    notice.value = t("app.sms.exportSystemResult", { count });
    exitSelect();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function requestSystemImport() {
  if (!busy.value) {
    dialog.value = "systemImport";
  }
}

async function confirmSystemImport() {
  dialog.value = null;
  busy.value = true;
  try {
    const count = await smsSystemImport();
    notice.value = t("app.sms.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function importFile(event) {
  const file = event.target.files?.[0];
  if (!file) return;
  busy.value = true;
  try {
    const items = (await readJsonFile(file)).map(normalizeImport);
    if (!items.length) {
      throw new Error(t("app.sms.invalidFile"));
    }
    const count = await smsImport(items);
    notice.value = t("app.sms.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
    event.target.value = "";
  }
}

function csvCell(value) {
  return `"${text(value).replace(/"/g, '""')}"`;
}

function exportJson(chosen) {
  const items = chosen.map((row) => ({
    id: Number(row.id),
    address: text(row.address),
    body: text(row.body),
    date: Number(row.date || 0),
    typeCode: Number(row.type || 0),
    type: typeLabel(row.type),
    read: Number(row.read || 0),
    status: Number(row.status || 0),
    seen: Number(row.seen || 0),
    subject: text(row.subject),
    serviceCenter: text(row.serviceCenter),
    locked: Number(row.locked || 0),
    dateSent: Number(row.dateSent || 0),
    person: text(row.person),
    threadId: text(row.threadId),
    protocol: Number(row.protocol || 0),
    source: text(row.source),
  }));
  return `${JSON.stringify(items, null, 2)}\n`;
}

function exportCsv(chosen) {
  const head = "ID,地址,内容,日期,类型,已读,状态,已查看,主题,服务中心,锁定,发送日期,创建者,优先级,协议,联系人ID,会话ID";
  const lines = chosen.map((row) => [
    row.id,
    csvCell(row.address),
    csvCell(row.body),
    csvCell(formatShortTime(row.date)),
    csvCell(typeLabel(row.type)),
    Number(row.read || 0),
    csvCell(row.status),
    Number(row.seen || 0),
    csvCell(row.subject),
    csvCell(row.serviceCenter),
    Number(row.locked || 0),
    row.dateSent ? csvCell(formatShortTime(row.dateSent)) : "",
    csvCell(row.creator),
    Number(row.priority || 0),
    csvCell(row.protocol === 1 ? "MMS" : "SMS"),
    csvCell(row.person),
    csvCell(row.threadId),
  ].join(","));
  return `${head}\n${lines.join("\n")}\n`;
}

function exportTxt(chosen) {
  return chosen
    .map((row) => {
      const lines = [
        `【${typeLabel(row.type)}】`,
        `ID: ${text(row.id)}`,
        `地址: ${text(row.address) || "未知"}`,
        `时间: ${formatShortTime(row.date)}`,
        `已读: ${Number(row.read || 0) === 1 ? "是" : "否"}`,
        `已查看: ${Number(row.seen || 0) === 1 ? "是" : "否"}`,
        `状态: ${text(row.status)}`,
        `协议: ${Number(row.protocol || 0) === 1 ? "MMS" : "SMS"}`,
      ];
      if (text(row.subject)) lines.push(`主题: ${text(row.subject)}`);
      if (text(row.serviceCenter)) lines.push(`服务中心: ${text(row.serviceCenter)}`);
      if (text(row.person)) lines.push(`联系人ID: ${text(row.person)}`);
      if (text(row.threadId)) lines.push(`会话ID: ${text(row.threadId)}`);
      lines.push("", "内容:", text(row.body), "");
      return `${lines.join("\n")}\n========================================\n`;
    })
    .join("\n");
}

function exportFile(format) {
  // 原生：未选中时按全部导出。
  const chosen = selectMode.value && selected.value.length ? selectedRows() : rows.value;
  if (!chosen.length) {
    error.value = t("app.sms.noSelected");
    return;
  }
  const date = new Date();
  const pad = (value) => String(value).padStart(2, "0");
  const stamp = `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}_${pad(date.getHours())}${pad(date.getMinutes())}${pad(date.getSeconds())}`;
  if (format === "csv") {
    downloadText(`sms_${stamp}.csv`, exportCsv(chosen), "text/csv;charset=utf-8");
  } else if (format === "txt") {
    downloadText(`sms_${stamp}.txt`, exportTxt(chosen), "text/plain;charset=utf-8");
  } else {
    downloadText(`sms_${stamp}.json`, exportJson(chosen), "application/json");
  }
  dialog.value = null;
  notice.value = t("app.sms.exportFileResult", { count: chosen.length });
  if (selectMode.value) {
    exitSelect();
  }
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
  <div class="ap-page sms-page" :class="{ 'sms-home': !editor && !detail }">
    <Teleport v-if="active && !editor && !detail" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor && !detail">
      <div class="ap-list sms-list">
        <div v-for="row in rows" :key="row.id" class="ap-row sms-row">
          <div class="ap-row-btn" @click="selectMode ? toggleSelect(row) : detail = row">
            <input
              v-if="selectMode"
              type="checkbox"
              class="ap-check sms-check"
              :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)"
            />
            <span class="ap-icon sms-list-icon"><AppIcon name="chat" /></span>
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
      <button v-if="!selectMode" type="button" class="ap-fab sms-fab" :aria-label="$t('app.sms.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="detail = null"><AppIcon name="arrow-back" /></button>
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
        <button type="button" class="ap-btn primary" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="ap-btn sms-delete" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="requestCloseEditor"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ form.id ? $t("app.sms.edit") : $t("app.sms.add") }}</span>
        <button type="button" :aria-label="$t('common.save')" @click="save"><AppIcon name="check" /></button>
      </div>
      <div class="ap-subbody sms-edit-body">
        <div class="sms-card sms-edit-row">
          <span class="sms-edit-icon"><AppIcon name="phone" /></span>
          <input v-model="form.address" class="sms-input" inputmode="tel" :placeholder="$t('app.sms.address')" />
        </div>

        <div v-if="form.id" class="sms-card sms-edit-row sms-type-row" role="button" @click="typePicking = true">
          <span class="sms-edit-icon"><AppIcon name="label" /></span>
          <span class="sms-type-value">{{ typeLabel(form.type) }}</span>
          <AppIcon class="sms-type-arrow" name="chevron-right" />
        </div>

        <div class="sms-card sms-body-card">
          <div class="sms-body-head">
            <span class="sms-edit-icon"><AppIcon name="chat" /></span>
            <textarea v-model="form.body" class="sms-textarea" :placeholder="$t('app.sms.body')" rows="6"></textarea>
          </div>
          <span class="sms-count">{{ $t("app.sms.charCount", { count: String(form.body || "").length }) }}</span>
        </div>
      </div>
    </div>

    <div v-if="dialog === 'delete'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.sms.deleteConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'discard'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <p class="ap-hint">{{ $t("app.unsavedConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn danger" @click="dialog = null; editor = false">{{ $t("app.discard") }}</button>
          <button type="button" class="ap-btn" @click="dialog = null; save()">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'systemImport'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.sms.importSystem") }}</h3>
        <p class="ap-hint">{{ $t("app.sms.importSystemConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn primary" @click="confirmSystemImport">{{ $t("common.confirm") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'export'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.exportFormat") }}</h3>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="exportFile('json')">JSON</button>
          <button type="button" class="ap-btn" @click="exportFile('csv')">CSV</button>
          <button type="button" class="ap-btn" @click="exportFile('txt')">TXT</button>
        </div>
      </div>
    </div>

    <div v-else-if="typePicking" class="ap-dialog-mask" @click.self="typePicking = false">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.sms.typePicker") }}</h3>
        <div class="ap-dialog-list">
          <button
            v-for="item in TYPES"
            :key="item.value"
            type="button"
            class="ap-dialog-item"
            :class="{ active: Number(form.type) === item.value }"
            @click="pickType(item.value)"
          >
            {{ $t(item.label) }}
          </button>
        </div>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="typePicking = false">{{ $t("common.cancel") }}</button>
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

.sms-fab {
  bottom: calc(72px + var(--inset-bottom));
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

.sms-bottom-actions .ap-btn {
  min-height: 48px;
  margin: 0;
}

.sms-delete {
  border-color: var(--danger);
  background: var(--danger);
  color: #fff;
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
