<!-- 联系人：对应 Nas.Android AppContactsActivity / Info / Edit（系统通讯录读写降级为服务端同步数据）。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { getSetting, setSetting, syncPull, syncPush } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { asArray, downloadText, readJsonFile } from "../shared";
import "../app.css";

const CACHE_KEY = "app.contacts.cache";

const FIELD_GROUPS = [
  { key: "phones", label: "app.contacts.phone", icon: "phone", prefix: "tel:", types: ["手机", "工作", "住宅", "其他"] },
  { key: "emails", label: "app.contacts.email", icon: "mail", prefix: "mailto:", types: ["工作", "个人", "其他"] },
  { key: "addresses", label: "app.contacts.address", icon: "location", prefix: "geo:0,0?q=", types: ["工作", "住宅", "其他"] },
  { key: "websites", label: "app.contacts.website", icon: "globe", prefix: "https://", types: ["工作", "个人", "其他"] },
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
    { key: "importSystem", label: t("app.contacts.importSystem") },
    { key: "importFile", label: t("app.importFile") },
    { key: "select", label: t("app.select") },
  ];
});

function fieldValue(item) {
  if (typeof item === "string") {
    return item;
  }
  return String(item?.value ?? item?.address ?? item?.text ?? "");
}

function fieldType(item) {
  if (typeof item === "object" && item) {
    return String(item.type ?? item.label ?? "");
  }
  return "";
}

function values(row, key) {
  const raw = row?.[key];
  if (Array.isArray(raw)) {
    return raw.map(fieldValue).filter(Boolean);
  }
  if (typeof raw === "string" && raw) {
    try {
      return values({ [key]: JSON.parse(raw) }, key);
    } catch {
      return [raw];
    }
  }
  return raw ? [fieldValue(raw)] : [];
}

function primaryPhone(row) {
  return values(row, "phones")[0] || "";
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
    const result = await syncPull("Contacts", 0, 1, 200);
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
        rows.value.push({ ...item, id: item.id || `${Date.now()}-${count}` });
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

function openLink(value, prefix) {
  if (!value) {
    return;
  }
  window.location.href = `${prefix}${encodeURIComponent(value)}`;
}

function newForm() {
  form.value = {
    id: "",
    name: "",
    company: "",
    title: "",
    department: "",
    nickname: "",
    website: "",
    note: "",
    phones: [],
    emails: [],
    addresses: [],
    websites: [],
  };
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
  form.value = {
    ...row,
    phones: values(row, "phones").map((value) => ({ value, type: fieldType(row.phones?.[0]) || "手机" })),
    emails: values(row, "emails").map((value) => ({ value, type: fieldType(row.emails?.[0]) || "工作" })),
    addresses: values(row, "addresses").map((value) => ({ value, type: fieldType(row.addresses?.[0]) || "工作" })),
    websites: values(row, "websites").map((value) => ({ value, type: "工作" })),
  };
  original.value = JSON.stringify(form.value);
  detail.value = null;
  editor.value = true;
}

function addField(key) {
  if (!Array.isArray(form.value[key])) {
    form.value[key] = [];
  }
  form.value[key].push({ value: "", type: "" });
}

function removeField(key, index) {
  form.value[key].splice(index, 1);
}

async function save() {
  const name = String(form.value.name || "").trim();
  if (!name) {
    error.value = t("app.contacts.name");
    return;
  }
  try {
    if (form.value.id) {
      const index = rows.value.findIndex((row) => row.id === form.value.id);
      if (index >= 0) {
        rows.value.splice(index, 1, { ...form.value });
      }
    } else {
      rows.value.unshift({ ...form.value, id: `contact-${Date.now()}` });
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
  rows.value = rows.value.filter((row) => row.id !== form.value.id);
  await persist();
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

function exportRows(format) {
  const chosen = selectMode.value
    ? rows.value.filter((row) => selected.value.includes(row.id))
    : rows.value;
  if (!chosen.length) {
    return;
  }
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  if (format === "json") {
    downloadText(`contacts_${stamp}.json`, JSON.stringify(chosen, null, 2), "application/json");
  } else {
    const cards = chosen.map((row) => [
      "BEGIN:VCARD",
      "VERSION:3.0",
      `FN:${row.name || ""}`,
      ...values(row, "phones").map((value) => `TEL;TYPE=CELL:${value}`),
      ...values(row, "emails").map((value) => `EMAIL:${value}`),
      ...values(row, "addresses").map((value) => `ADR:;;${value};;;`),
      "END:VCARD",
    ].join("\r\n"));
    downloadText(`contacts_${stamp}.vcf`, cards.join("\r\n"), "text/vcard");
  }
  dialog.value = null;
  notice.value = t("app.export") + ` ${chosen.length}`;
}

async function upload(row) {
  try {
    await syncPush("Contacts", row);
    notice.value = t("app.syncDone");
  } catch (e) {
    error.value = errorText(e);
  }
}

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importFile") fileInput.value?.click();
  else if (key === "importSystem") fileInput.value?.click();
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
        <div v-for="row in rows" :key="row.nasId || row.id || row.resId" class="ap-row">
          <div class="ap-row-btn" @click="selectMode ? toggleSelect(row) : detail = row">
            <input
              v-if="selectMode"
              type="checkbox"
              class="ap-check"
              :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)"
            />
            <span class="ap-icon"><AppIcon name="avatar" /></span>
            <span class="ap-body">
              <span class="ap-name" style="font-size: 16px">{{ row.name || $t("app.contacts.title") }}</span>
              <span style="display: flex; align-items: center; gap: 8px; margin-top: 4px">
                <span class="ap-desc">{{ primaryPhone(row) || row.company || "—" }}</span>
                <span v-if="row.source" class="ap-tag">{{ row.source }}</span>
              </span>
            </span>
          </div>
        </div>
        <p v-if="!rows.length" class="ap-empty">{{ $t("app.contacts.empty") }}</p>
      </div>
      <button type="button" class="ap-fab" :aria-label="$t('app.contacts.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept="application/json,.vcf" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="detail = null"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ $t("app.contacts.title") }}</span>
        <button type="button" :aria-label="$t('common.edit')" @click="openEdit(detail)"><AppIcon name="edit" /></button>
      </div>
      <div class="ap-subbody">
        <div class="ap-detail-hero">
          <span class="ap-avatar">{{ (detail.name || "?").charAt(0).toUpperCase() }}</span>
          <span class="ap-hero-name">{{ detail.name || $t("app.contacts.title") }}</span>
          <span v-if="detail.company || detail.title || detail.department" class="ap-hero-sub">
            {{ [detail.title, detail.company, detail.department].filter(Boolean).join(" · ") }}
          </span>
        </div>
        <template v-for="group in FIELD_GROUPS" :key="group.key">
          <div v-if="values(detail, group.key).length" class="ap-section-title">{{ $t(group.label) }}</div>
          <a
            v-for="(value, index) in values(detail, group.key)"
            :key="`${group.key}-${index}`"
            class="ap-detail-row"
            :href="`${group.prefix}${encodeURIComponent(value)}`"
          >
            <AppIcon :name="group.icon" />
            <span>{{ value }}</span>
          </a>
        </template>
        <div v-if="detail.note" class="ap-section-title">{{ $t("app.notes.content") }}</div>
        <p v-if="detail.note" class="ap-hint">{{ detail.note }}</p>
      </div>
      <div class="ap-bottom-actions">
        <button type="button" class="ap-btn" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="ap-btn danger" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="requestCloseEditor"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ form.id ? $t("common.edit") : $t("app.contacts.add") }}</span>
        <button type="button" style="width: auto; padding: 0 12px" @click="save">{{ $t("common.save") }}</button>
      </div>
      <div class="ap-subbody">
        <label class="ap-field"><span>{{ $t("app.contacts.name") }}</span><input v-model="form.name" class="ap-input" /></label>
        <label class="ap-field"><span>{{ $t("app.contacts.company") }}</span><input v-model="form.company" class="ap-input" /></label>
        <label class="ap-field"><span>{{ $t("app.contacts.fields") }}</span><input v-model="form.title" class="ap-input" :placeholder="$t('app.contacts.company')" /></label>
        <div v-for="group in FIELD_GROUPS" :key="group.key" style="margin-top: 12px">
          <div class="ap-section-title">{{ $t(group.label) }}</div>
          <div v-for="(item, index) in form[group.key] || []" :key="index" class="ap-field-row">
            <select v-model="item.type" class="ap-select">
              <option v-for="type in group.types" :key="type" :value="type">{{ type }}</option>
            </select>
            <input v-model="item.value" class="ap-input" :placeholder="$t(group.label)" />
            <button type="button" class="ap-icon-btn" :aria-label="$t('common.delete')" @click="removeField(group.key, index)">
              <AppIcon name="trash" />
            </button>
          </div>
          <button type="button" class="ap-btn" @click="addField(group.key)">{{ $t("app.add") }}</button>
        </div>
      </div>
    </div>

    <div v-if="dialog === 'delete'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.contacts.deleteConfirm") }}</p>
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
          <button type="button" class="ap-btn" @click="exportRows('vcf')">vCard</button>
        </div>
      </div>
    </div>
  </div>
</template>
