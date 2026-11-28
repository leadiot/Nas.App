<!-- 短信：对应 Nas.Android AppSmsActivity / Info / Edit（系统短信读写降级为服务端同步数据）。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { getSetting, setSetting, syncPull, syncPush } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { asArray, downloadText, readJsonFile } from "../shared";
import "../app.css";

const CACHE_KEY = "app.sms.cache";
const TYPES = [
  { value: 1, label: "app.sms.incoming" },
  { value: 2, label: "app.sms.outgoing" },
  { value: 3, label: "app.sms.draft" },
  { value: 4, label: "app.sms.outbox" },
  { value: 5, label: "app.sms.failed" },
  { value: 6, label: "app.sms.queued" },
];

const rows = ref([]);
const selected = ref([]);
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const toastMode = usePageToast({ error, notice });

const menuItems = computed(() => {
  if (selectMode.value) {
    return [
      { key: "selectAll", label: t("app.selectAll") },
      { key: "invert", label: t("app.invertSelection") },
      { key: "exit", label: t("app.exitSelect") },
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

function rowId(row) {
  return String(row.id ?? row.nasId ?? row.resId ?? "");
}

function typeText(type) {
  const found = TYPES.find((item) => item.value === Number(type));
  return found ? t(found.label) : String(type ?? "");
}

async function load() {
  try {
    const cache = await getSetting(CACHE_KEY);
    rows.value = cache ? JSON.parse(cache) : [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

async function persist() {
  await setSetting(CACHE_KEY, JSON.stringify(rows.value));
}

async function sync() {
  try {
    const result = await syncPull("Sms", 0, 1, 200);
    rows.value = asArray(result);
    await persist();
    notice.value = t("app.syncDone");
  } catch (e) {
    error.value = errorText(e);
  }
}

async function importFile(event) {
  try {
    const list = await readJsonFile(event.target.files?.[0]);
    const existing = new Set(rows.value.map((row) => `${row.source}:${row.resId}`));
    let count = 0;
    for (const item of list) {
      const key = `${item.source ?? ""}:${item.resId ?? ""}`;
      if (!existing.has(key)) {
        existing.add(key);
        rows.value.push({ ...item, id: item.id || `sms-${Date.now()}-${count}` });
        count += 1;
      }
    }
    await persist();
    notice.value = t("app.import") + ` ${count}`;
  } catch (e) {
    error.value = errorText(e);
  } finally {
    event.target.value = "";
  }
}

function newForm() {
  form.value = { id: "", address: "", body: "", date: Date.now(), type: 1, source: "" };
  original.value = "";
}

function openCreate() {
  newForm();
  detail.value = null;
  editor.value = true;
}

function openEdit(row = detail.value) {
  if (!row) {
    return;
  }
  form.value = { ...row, type: Number(row.type ?? 1) };
  original.value = JSON.stringify(form.value);
  detail.value = null;
  editor.value = true;
}

async function save() {
  if (!form.value.address.trim()) {
    error.value = t("app.sms.address");
    return;
  }
  if (!form.value.body.trim()) {
    error.value = t("app.sms.body");
    return;
  }
  try {
    const record = { ...form.value, date: Number(form.value.date) || Date.now() };
    const index = rows.value.findIndex((row) => rowId(row) === rowId(record) && rowId(record));
    if (index >= 0) {
      rows.value.splice(index, 1, record);
    } else {
      rows.value.unshift({ ...record, id: record.id || `sms-${Date.now()}` });
    }
    await persist();
    editor.value = false;
    notice.value = t("app.saved");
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

function requestDelete(row) {
  form.value = { ...row };
  dialog.value = "delete";
}

async function confirmDelete() {
  rows.value = rows.value.filter((row) => rowId(row) !== rowId(form.value));
  await persist();
  detail.value = null;
  dialog.value = null;
}

async function upload(row) {
  try {
    await syncPush("Sms", row);
    notice.value = t("app.syncDone");
  } catch (e) {
    error.value = errorText(e);
  }
}

function toggleSelect(row) {
  const id = rowId(row);
  const index = selected.value.indexOf(id);
  if (index >= 0) {
    selected.value.splice(index, 1);
  } else {
    selected.value.push(id);
  }
}

function selectAll() {
  selected.value = rows.value.map(rowId);
}

function invertSelection() {
  selected.value = rows.value.map(rowId).filter((id) => !selected.value.includes(id));
}

function exitSelect() {
  selectMode.value = false;
  selected.value = [];
}

function exportRows(format) {
  const chosen = selectMode.value
    ? rows.value.filter((row) => selected.value.includes(rowId(row)))
    : rows.value;
  if (!chosen.length) {
    return;
  }
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  if (format === "json") {
    downloadText(`sms_${stamp}.json`, JSON.stringify(chosen, null, 2), "application/json");
  } else {
    const head = format === "csv" ? "address,body,date,type,source\n" : "";
    const body = chosen.map((row) => {
      const cells = [row.address, row.body, formatShortTime(row.date), typeText(row.type), row.source || ""];
      if (format === "csv") {
        return cells.map((cell) => `"${String(cell ?? "").replace(/"/g, '""')}"`).join(",");
      }
      return cells.filter(Boolean).join(" · ");
    }).join("\n");
    downloadText(`sms_${stamp}.${format}`, head + body, format === "csv" ? "text/csv" : "text/plain");
  }
  dialog.value = null;
  notice.value = t("app.export") + ` ${chosen.length}`;
}

function openSms(address) {
  window.location.href = `smsto:${encodeURIComponent(address || "")}`;
}

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importFile" || key === "importSystem") fileInput.value?.click();
  else if (key === "select") selectMode.value = true;
  else if (key === "selectAll") selectAll();
  else if (key === "invert") invertSelection();
  else if (key === "exit") exitSelect();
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
  <div class="ap-page">
    <Teleport v-if="active && !editor && !detail" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor && !detail">
      <div class="ap-list">
        <div v-for="row in rows" :key="rowId(row)" class="ap-row">
          <div class="ap-row-btn" @click="selectMode ? toggleSelect(row) : detail = row">
            <input
              v-if="selectMode"
              type="checkbox"
              class="ap-check"
              :checked="selected.includes(rowId(row))"
              @click.stop="toggleSelect(row)"
            />
            <span class="ap-icon"><AppIcon name="chat" /></span>
            <span class="ap-body">
              <span class="ap-name" style="font-size: 16px">{{ row.address || "—" }}</span>
              <span class="ap-desc" style="margin-top: 2px">{{ row.body || "—" }}</span>
              <span style="display: flex; align-items: center; gap: 8px; margin-top: 2px">
                <span style="color: var(--muted); font-size: 12px">{{ formatShortTime(row.date) }}</span>
                <span v-if="row.source" class="ap-tag">{{ row.source }}</span>
              </span>
            </span>
          </div>
        </div>
        <p v-if="!rows.length" class="ap-empty">{{ $t("app.sms.empty") }}</p>
      </div>
      <button type="button" class="ap-fab" :aria-label="$t('app.sms.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="detail = null"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ $t("app.sms.title") }}</span>
        <button type="button" :aria-label="$t('common.edit')" @click="openEdit(detail)"><AppIcon name="edit" /></button>
      </div>
      <div class="ap-subbody">
        <div class="ap-card" style="padding: 16px">
          <div class="ap-section-title">{{ $t("app.sms.address") }}</div>
          <a class="ap-detail-row" :href="`smsto:${encodeURIComponent(detail.address || '')}`">
            <AppIcon name="chat" />
            <span>{{ detail.address || "—" }}</span>
          </a>
          <div class="ap-section-title">{{ $t("app.sms.body") }}</div>
          <p style="margin: 0; font-size: 15px; line-height: 1.6">{{ detail.body }}</p>
          <div class="ap-section-title">{{ $t("app.sms.type") }}</div>
          <p class="ap-hint">{{ typeText(detail.type) }} · {{ formatShortTime(detail.date) }} · {{ detail.source || "—" }}</p>
        </div>
      </div>
      <div class="ap-bottom-actions">
        <button type="button" class="ap-btn" @click="openSms(detail.address)">{{ $t("app.sms.address") }}</button>
        <button type="button" class="ap-btn" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="ap-btn danger" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="requestCloseEditor"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ form.id ? $t("common.edit") : $t("app.sms.add") }}</span>
        <button type="button" style="width: auto; padding: 0 12px" @click="save">{{ $t("common.save") }}</button>
      </div>
      <div class="ap-subbody">
        <label class="ap-field"><span>{{ $t("app.sms.address") }}</span><input v-model="form.address" class="ap-input" /></label>
        <label class="ap-field">
          <span>{{ $t("app.sms.body") }}</span>
          <textarea v-model="form.body" class="ap-textarea" style="min-height: 200px"></textarea>
          <span class="ap-count">{{ String(form.body || "").length }}</span>
        </label>
        <label class="ap-field">
          <span>{{ $t("app.sms.type") }}</span>
          <select v-model.number="form.type" class="ap-select">
            <option v-for="item in TYPES" :key="item.value" :value="item.value">{{ $t(item.label) }}</option>
          </select>
        </label>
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
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'export'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.exportFormat") }}</h3>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="exportRows('json')">JSON</button>
          <button type="button" class="ap-btn" @click="exportRows('csv')">CSV</button>
          <button type="button" class="ap-btn" @click="exportRows('txt')">TXT</button>
        </div>
      </div>
    </div>
  </div>
</template>
