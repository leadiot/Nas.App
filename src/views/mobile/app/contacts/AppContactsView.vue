<!-- 联系人：对应 Nas.Android AppContactsActivity / Info / Edit。 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import {
  browserOpen,
  contactDelete,
  contactImport,
  contactList,
  contactSave,
  contactSync,
  contactSystemExport,
  contactSystemImport,
  getSetting,
  setSetting,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { downloadText } from "../shared";
import "../app.css";

const CACHE_KEY = "app.contacts.cache";
const MIGRATION_KEY = "app.contacts.db_migrated";

const FIELD_GROUPS = [
  {
    key: "phones",
    valueKey: "phone",
    label: "app.contacts.phone",
    icon: "phone",
    prefix: "tel:",
    defaultType: "MOBILE",
    types: [
      ["MOBILE", "app.contacts.type.mobile"],
      ["WORK", "app.contacts.type.work"],
      ["HOME", "app.contacts.type.home"],
      ["WORK_FAX", "app.contacts.type.workFax"],
      ["HOME_FAX", "app.contacts.type.homeFax"],
      ["OTHER", "app.contacts.type.other"],
    ],
  },
  {
    key: "emails",
    valueKey: "email",
    label: "app.contacts.email",
    icon: "mail",
    prefix: "mailto:",
    defaultType: "HOME",
    types: [
      ["HOME", "app.contacts.type.personal"],
      ["WORK", "app.contacts.type.work"],
      ["OTHER", "app.contacts.type.other"],
    ],
  },
  {
    key: "addresses",
    valueKey: "address",
    label: "app.contacts.address",
    icon: "location",
    prefix: "geo:0,0?q=",
    defaultType: "HOME",
    types: [
      ["HOME", "app.contacts.type.home"],
      ["WORK", "app.contacts.type.work"],
      ["OTHER", "app.contacts.type.other"],
    ],
  },
  {
    key: "imAddresses",
    valueKey: "imaddress",
    label: "app.contacts.social",
    icon: "chat",
    defaultType: "WECHAT",
    types: [
      ["WECHAT", "app.contacts.type.wechat"],
      ["QQ", "app.contacts.type.qq"],
      ["WEIBO", "app.contacts.type.weibo"],
      ["OTHER", "app.contacts.type.other"],
    ],
  },
  {
    key: "dates",
    valueKey: "date",
    label: "app.contacts.dates",
    icon: "calendar",
    defaultType: "BIRTHDAY",
    types: [
      ["BIRTHDAY", "app.contacts.type.birthday"],
      ["LUNAR_BIRTHDAY", "app.contacts.type.lunarBirthday"],
      ["ANNIVERSARY", "app.contacts.type.anniversary"],
    ],
  },
];
const baseGroups = FIELD_GROUPS.slice(0, 3);
const moreGroups = FIELD_GROUPS.slice(3);
const TEXT_FIELDS = [
  "name",
  "firstName",
  "middleName",
  "lastName",
  "namePrefix",
  "nameSuffix",
  "nickname",
  "company",
  "title",
  "department",
  "website",
  "note",
  "photoUri",
  "photoThumbUri",
  "resId",
  "source",
];

const rows = ref([]);
const selected = ref([]);
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const busy = ref(false);
const moreExpanded = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const deleteTarget = ref(null);
usePageToast({ error, notice });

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

function nativeType(group, value) {
  const raw = text(value).trim();
  const upper = raw.toUpperCase();
  const aliases = {
    CELL: "MOBILE",
    手机: "MOBILE",
    工作: "WORK",
    住宅: "HOME",
    个人: group.key === "emails" ? "HOME" : "OTHER",
    其他: "OTHER",
  };
  const normalized = aliases[upper] || aliases[raw] || upper;
  if (group.types.some(([type]) => type === normalized)) {
    return normalized;
  }
  return group.types.some(([type]) => type === "OTHER") ? "OTHER" : group.defaultType;
}

function fieldEntries(row, group, keepBlank = false) {
  let raw = row?.[group.key];
  if (typeof raw === "string" && raw) {
    try {
      raw = JSON.parse(raw);
    } catch {
      raw = [];
    }
  }
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw
    .map((item) => {
      if (typeof item === "string") {
        return { value: item, type: group.defaultType };
      }
      return {
        value: text(item?.[group.valueKey] ?? item?.value ?? item?.text ?? item?.address),
        type: nativeType(group, item?.type || group.defaultType),
      };
    })
    .filter((item) => keepBlank || item.value.trim());
}

function fieldMaps(row, group) {
  return fieldEntries(row, group).map((item) => ({
    type: item.type || group.defaultType,
    [group.valueKey]: item.value.trim(),
  }));
}

function contactPayload(row, includeId = true) {
  const result = { id: includeId ? text(row?.id) : "" };
  for (const key of TEXT_FIELDS) {
    result[key] = text(row?.[key]);
  }
  if (!includeId && !result.resId && row?.id) {
    result.resId = text(row.id);
  }
  if (!includeId && !result.website && Array.isArray(row?.websites)) {
    const first = row.websites[0];
    result.website = text(first?.value ?? first?.website ?? first);
  }
  for (const group of FIELD_GROUPS) {
    result[group.key] = fieldMaps(row, group);
  }
  if (!includeId && row?.nasId) {
    result.nasId = text(row.nasId);
    result.syncTime = Number(row.syncTime || 0);
  }
  return result;
}

function blankForm() {
  const value = contactPayload({ id: "", source: "nas" });
  for (const group of FIELD_GROUPS) {
    value[group.key] = [{ value: "", type: group.defaultType }];
  }
  return value;
}

function primaryPhone(row) {
  return fieldEntries(row, FIELD_GROUPS[0])[0]?.value || "";
}

function typeLabel(group, type) {
  const found = group.types.find(([value]) => value === type);
  return found ? t(found[1]) : type || group.defaultType;
}

function hasMoreData(row) {
  return ["company", "title", "department", "nickname", "website", "note"].some((key) => text(row?.[key]).trim())
    || moreGroups.some((group) => fieldEntries(row, group).length > 0);
}

async function migrateLegacyCache() {
  if (await getSetting(MIGRATION_KEY)) {
    return;
  }
  const cache = await getSetting(CACHE_KEY);
  if (cache) {
    const legacy = JSON.parse(cache);
    if (Array.isArray(legacy) && legacy.length) {
      await contactImport(legacy.map((row) => contactPayload(row, false)));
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
    rows.value = (await contactList()) ?? [];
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
    const result = await contactSync();
    if (Number(result?.failed || 0) > 0) {
      error.value = t("app.contacts.syncFailed");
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

function openCreate() {
  form.value = blankForm();
  original.value = JSON.stringify(form.value);
  detail.value = null;
  moreExpanded.value = false;
  editor.value = true;
}

function openEdit(row) {
  if (!row) {
    return;
  }
  form.value = contactPayload(row);
  for (const group of FIELD_GROUPS) {
    const items = fieldEntries(row, group, true);
    form.value[group.key] = items.length ? items : [{ value: "", type: group.defaultType }];
  }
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
  const name = text(form.value.name).trim();
  if (!name) {
    error.value = t("app.contacts.nameRequired");
    return;
  }
  const editing = Boolean(form.value.id);
  try {
    const saved = await contactSave({ ...contactPayload(form.value), name });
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

function requestDelete(row) {
  deleteTarget.value = row;
  dialog.value = "delete";
}

async function confirmDelete() {
  if (!deleteTarget.value) {
    return;
  }
  try {
    await contactDelete([deleteTarget.value.id]);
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
  const list = rows.value.filter((row) => selected.value.includes(row.id));
  if (!list.length) {
    error.value = t("app.contacts.noSelected");
  }
  return list;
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
    const count = await contactSystemImport();
    notice.value = t("app.contacts.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function exportSystem() {
  const chosen = selectedRows();
  if (!chosen.length || busy.value) {
    return;
  }
  busy.value = true;
  try {
    const count = await contactSystemExport(chosen.map((row) => row.id));
    notice.value = t("app.contacts.exportSystemResult", { count });
    exitSelect();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function hashText(value) {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) {
    hash = (Math.imul(hash, 31) + value.charCodeAt(index)) | 0;
  }
  return Math.abs(hash).toString(36);
}

function vCardText(value) {
  return text(value).replace(/\\n/gi, "\n").replace(/\\([,;\\])/g, "$1");
}

function vCardType(params, group) {
  const value = text(params.TYPE).toUpperCase();
  if (group.key === "phones") {
    if (value.includes("FAX")) return value.includes("HOME") ? "HOME_FAX" : "WORK_FAX";
    if (value.includes("CELL")) return "MOBILE";
  }
  if (value.includes("WORK")) return "WORK";
  if (value.includes("HOME")) return "HOME";
  return group.defaultType;
}

function emptyVCard() {
  return { ...contactPayload({}, false), source: "Nas.Net" };
}

function parseVCard(source) {
  const physical = text(source).replace(/\r\n?/g, "\n").split("\n");
  const lines = [];
  for (const line of physical) {
    if (/^[ \t]/.test(line) && lines.length) {
      lines[lines.length - 1] += line.slice(1);
    } else {
      lines.push(line);
    }
  }
  const result = [];
  let current = null;
  let rawCard = [];
  for (const line of lines) {
    if (!line) continue;
    if (line.toUpperCase() === "BEGIN:VCARD") {
      current = emptyVCard();
      rawCard = [line];
      continue;
    }
    if (!current) continue;
    rawCard.push(line);
    if (line.toUpperCase() === "END:VCARD") {
      current.resId = `vcf_${hashText(rawCard.join("\n"))}_${result.length}`;
      result.push(current);
      current = null;
      continue;
    }
    const colon = line.indexOf(":");
    if (colon < 0) continue;
    const left = line.slice(0, colon).split(";");
    const name = left.shift().toUpperCase();
    const params = {};
    for (const part of left) {
      const [key, value] = part.split("=");
      params[key.toUpperCase()] = value || "";
    }
    const value = line.slice(colon + 1);
    if (name === "FN") current.name = vCardText(value);
    else if (name === "N") {
      const parts = value.split(";");
      current.lastName = vCardText(parts[0]);
      current.firstName = vCardText(parts[1]);
      current.middleName = vCardText(parts[2]);
      current.namePrefix = vCardText(parts[3]);
      current.nameSuffix = vCardText(parts[4]);
    } else if (name === "NICKNAME") current.nickname = vCardText(value);
    else if (name === "ORG") {
      const parts = value.split(";");
      current.company = vCardText(parts[0]);
      current.department = vCardText(parts[1]);
    } else if (name === "TITLE") current.title = vCardText(value);
    else if (name === "URL" && !current.website) current.website = vCardText(value);
    else if (name === "NOTE") current.note = vCardText(value);
    else if (name === "TEL") current.phones.push({ type: vCardType(params, FIELD_GROUPS[0]), phone: vCardText(value) });
    else if (name === "EMAIL") current.emails.push({ type: vCardType(params, FIELD_GROUPS[1]), email: vCardText(value) });
    else if (name === "ADR") {
      const parts = value.split(";").map(vCardText);
      const address = parts.filter(Boolean).join(", ");
      current.addresses.push({ type: vCardType(params, FIELD_GROUPS[2]), address });
    } else if (name === "BDAY") current.dates.push({ type: "BIRTHDAY", date: vCardText(value) });
    else if (name === "X-ANNIVERSARY") current.dates.push({ type: "ANNIVERSARY", date: vCardText(value) });
    else if (name === "X-LUNAR-BIRTHDAY") current.dates.push({ type: "LUNAR_BIRTHDAY", date: vCardText(value) });
    else if (name === "X-QQ") current.imAddresses.push({ type: "QQ", imaddress: vCardText(value) });
    else if (name === "X-WECHAT") current.imAddresses.push({ type: "WECHAT", imaddress: vCardText(value) });
    else if (name === "X-WEIBO") current.imAddresses.push({ type: "WEIBO", imaddress: vCardText(value) });
    else if (name === "IMPP") current.imAddresses.push({ type: "OTHER", imaddress: vCardText(value) });
  }
  return result;
}

async function importFile(event) {
  const file = event.target.files?.[0];
  if (!file) return;
  busy.value = true;
  try {
    const items = parseVCard(await file.text());
    if (!items.length) {
      throw new Error(t("app.contacts.invalidVCard"));
    }
    const count = await contactImport(items);
    notice.value = t("app.contacts.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
    event.target.value = "";
  }
}

function escapeVCard(value) {
  return text(value).replace(/\\/g, "\\\\").replace(/\r\n?|\n/g, "\\n").replace(/([,;])/g, "\\$1");
}

function exportType(group, type) {
  if (group.key !== "phones") return type || group.defaultType;
  if (type === "MOBILE") return "CELL";
  if (type === "WORK_FAX") return "WORK,FAX";
  if (type === "HOME_FAX") return "HOME,FAX";
  return type || "OTHER";
}

function toVCard(row) {
  const lines = ["BEGIN:VCARD", "VERSION:3.0"];
  if (row.name) lines.push(`FN:${escapeVCard(row.name)}`);
  lines.push(`N:${[row.lastName, row.firstName, row.middleName, row.namePrefix, row.nameSuffix].map(escapeVCard).join(";")}`);
  if (row.nickname) lines.push(`NICKNAME:${escapeVCard(row.nickname)}`);
  if (row.company || row.department) lines.push(`ORG:${escapeVCard(row.company)};${escapeVCard(row.department)}`);
  if (row.title) lines.push(`TITLE:${escapeVCard(row.title)}`);
  if (row.website) lines.push(`URL:${escapeVCard(row.website)}`);
  if (row.note) lines.push(`NOTE:${escapeVCard(row.note)}`);
  for (const group of FIELD_GROUPS.slice(0, 3)) {
    for (const item of fieldEntries(row, group)) {
      const property = group.key === "phones" ? "TEL" : group.key === "emails" ? "EMAIL" : "ADR";
      const value = group.key === "addresses" ? `;;${escapeVCard(item.value)};;;;` : escapeVCard(item.value);
      lines.push(`${property};TYPE=${exportType(group, item.type)}:${value}`);
    }
  }
  for (const item of fieldEntries(row, FIELD_GROUPS[3])) {
    const property = item.type === "QQ" ? "X-QQ" : item.type === "WECHAT" ? "X-WECHAT" : item.type === "WEIBO" ? "X-WEIBO" : "IMPP";
    lines.push(`${property}:${escapeVCard(item.value)}`);
  }
  for (const item of fieldEntries(row, FIELD_GROUPS[4])) {
    const property = item.type === "ANNIVERSARY" ? "X-ANNIVERSARY" : item.type === "LUNAR_BIRTHDAY" ? "X-LUNAR-BIRTHDAY" : "BDAY";
    lines.push(`${property}:${escapeVCard(item.value)}`);
  }
  lines.push("END:VCARD");
  return lines.join("\r\n");
}

function exportVcf() {
  const chosen = selectedRows();
  if (!chosen.length) return;
  const date = new Date();
  const pad = (value) => String(value).padStart(2, "0");
  const stamp = `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}_${pad(date.getHours())}${pad(date.getMinutes())}${pad(date.getSeconds())}`;
  downloadText(`contacts_${stamp}.vcf`, `${chosen.map(toVCard).join("\r\n")}\r\n`, "text/vcard");
  notice.value = t("app.contacts.exportFileResult", { count: chosen.length });
  exitSelect();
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
            <input
              v-if="selectMode"
              type="checkbox"
              class="ap-check contacts-check"
              :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)"
            />
            <span class="ap-icon contacts-list-icon"><AppIcon name="app-contacts" /></span>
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
      <button v-if="!selectMode" type="button" class="ap-fab contacts-fab" :aria-label="$t('app.contacts.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept=".vcf,text/vcard,text/x-vcard" hidden @change="importFile" />
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="detail = null"><AppIcon name="arrow-back" /></button>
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
                <component
                  :is="group.prefix ? 'a' : 'div'"
                  class="contacts-detail-row"
                  :class="{ linked: group.prefix }"
                  :href="fieldHref(group, item.value)"
                >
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
              <component
                :is="item.website ? 'a' : 'div'"
                class="contacts-detail-row"
                :class="{ linked: item.website }"
                :href="item.website ? websiteHref(item.value) : null"
                @click.prevent="item.website && openWebsite(item.value)"
              >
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
        <button type="button" class="ap-btn primary" @click="openEdit(detail)">{{ $t("common.edit") }}</button>
        <button type="button" class="ap-btn contacts-delete" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.back')" @click="requestCloseEditor"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ form.id ? $t("app.contacts.edit") : $t("app.contacts.add") }}</span>
        <button type="button" :aria-label="$t('common.save')" @click="save"><AppIcon name="check" /></button>
      </div>
      <div class="ap-subbody contacts-edit-body">
        <div class="contacts-edit-avatar"><AppIcon name="app-contacts" /></div>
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
                <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.delete')" @click="removeField(group, index)">
                  <AppIcon name="trash" />
                </button>
              </div>
            </template>
            <button type="button" class="contacts-add-field" @click="addField(group)">+&nbsp; {{ $t("app.contacts.addField") }}</button>
          </div>
        </template>

        <div v-show="moreExpanded">
          <div class="contacts-section-title">{{ $t("app.contacts.organization") }}</div>
          <div class="contacts-edit-card">
            <div class="contacts-static-input"><AppIcon name="office" /><input v-model="form.company" :placeholder="$t('app.contacts.company')" /></div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input"><AppIcon name="doc-text" /><input v-model="form.title" :placeholder="$t('app.contacts.jobTitle')" /></div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input"><AppIcon name="users" /><input v-model="form.department" :placeholder="$t('app.contacts.department')" /></div>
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
                  <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.delete')" @click="removeField(group, index)">
                    <AppIcon name="trash" />
                  </button>
                </div>
              </template>
              <button type="button" class="contacts-add-field" @click="addField(group)">+&nbsp; {{ $t("app.contacts.addField") }}</button>
            </div>
          </template>

          <div class="contacts-section-title">{{ $t("app.contacts.personal") }}</div>
          <div class="contacts-edit-card">
            <div class="contacts-static-input"><AppIcon name="app-contacts" /><input v-model="form.nickname" :placeholder="$t('app.contacts.nickname')" /></div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input"><AppIcon name="globe" /><input v-model="form.website" :placeholder="$t('app.contacts.website')" inputmode="url" /></div>
            <div class="contacts-card-divider"></div>
            <div class="contacts-static-input contacts-note-input"><AppIcon name="doc-text" /><textarea v-model="form.note" :placeholder="$t('app.contacts.note')" rows="4"></textarea></div>
          </div>
        </div>

        <button type="button" class="contacts-more-toggle" @click="moreExpanded = !moreExpanded">
          {{ $t(moreExpanded ? "app.contacts.hideMore" : "app.contacts.showMore") }}
          <AppIcon name="chevron-right" :class="{ expanded: moreExpanded }" />
        </button>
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
          <button type="button" class="ap-btn" @click="dialog = null; save()">{{ $t("common.save") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'systemImport'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.contacts.importSystem") }}</h3>
        <p class="ap-hint">{{ $t("app.contacts.importSystemConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn primary" @click="confirmSystemImport">{{ $t("common.confirm") }}</button>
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

.contacts-fab {
  bottom: calc(72px + var(--inset-bottom));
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
.contacts-add-field:active,
.contacts-more-toggle:active {
  background: var(--hover);
}

.contacts-detail-row > svg:first-child {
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

.contacts-bottom-actions .ap-btn {
  min-height: 48px;
  margin: 0;
}

.contacts-delete {
  border-color: var(--danger);
  background: var(--danger);
  color: #fff;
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

.contacts-field-row > svg,
.contacts-static-input > svg {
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
  border: 0;
  border-radius: 8px;
  background: var(--brand-soft);
  color: var(--brand);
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

.contacts-note-input > svg {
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
