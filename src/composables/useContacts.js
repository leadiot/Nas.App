import { onActivated, onMounted, ref } from "vue";
import {
  contactDelete,
  contactImport,
  contactList,
  contactSave,
  contactSync,
  textWrite,
  contactSystemExport,
  contactSystemImport,
  getSetting,
  setSetting,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { isMobile } from "@/platform";
import { save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { downloadText } from "@/views/mobile/app/shared";

const CACHE_KEY = "app.contacts.cache";
const MIGRATION_KEY = "app.contacts.db_migrated";
export const CONTACT_FIELD_GROUPS = [
  {
    key: "phones", valueKey: "phone", label: "app.contacts.phone", icon: "call", prefix: "tel:", defaultType: "MOBILE",
    types: [["MOBILE", "app.contacts.typeMobile"], ["WORK", "app.contacts.typeWork"], ["HOME", "app.contacts.typeHome"], ["WORK_FAX", "app.contacts.typeWorkFax"], ["HOME_FAX", "app.contacts.typeHomeFax"], ["OTHER", "common.option.other"]],
  },
  {
    key: "emails", valueKey: "email", label: "app.contacts.email", icon: "mail", prefix: "mailto:", defaultType: "HOME",
    types: [["HOME", "app.contacts.typePersonal"], ["WORK", "app.contacts.typeWork"], ["OTHER", "common.option.other"]],
  },
  {
    key: "addresses", valueKey: "address", label: "app.contacts.address", icon: "location_on", prefix: "geo:0,0?q=", defaultType: "HOME",
    types: [["HOME", "app.contacts.typeHome"], ["WORK", "app.contacts.typeWork"], ["OTHER", "common.option.other"]],
  },
  {
    key: "imAddresses", valueKey: "imaddress", label: "app.contacts.social", icon: "chat", defaultType: "WECHAT",
    types: [["WECHAT", "app.contacts.typeWechat"], ["QQ", "app.contacts.typeQq"], ["WEIBO", "app.contacts.typeWeibo"], ["OTHER", "common.option.other"]],
  },
  {
    key: "dates", valueKey: "date", label: "app.contacts.dates", icon: "calendar_month", defaultType: "BIRTHDAY",
    types: [["BIRTHDAY", "app.contacts.typeBirthday"], ["LUNAR_BIRTHDAY", "app.contacts.typeLunarBirthday"], ["ANNIVERSARY", "app.contacts.typeAnniversary"]],
  },
];
const TEXT_FIELDS = ["name", "firstName", "middleName", "lastName", "namePrefix", "nameSuffix", "nickname", "company", "title", "department", "website", "note", "photoUri", "photoThumbUri", "sourceId", "source"];

function text(value) {
  return value === null || value === undefined ? "" : String(value);
}

function nativeType(group, value) {
  const raw = text(value).trim();
  const upper = raw.toUpperCase();
  const aliases = { CELL: "MOBILE", 手机: "MOBILE", 工作: "WORK", 住宅: "HOME", 个人: group.key === "emails" ? "HOME" : "OTHER", 其他: "OTHER" };
  const normalized = aliases[upper] || aliases[raw] || upper;
  if (group.types.some(([type]) => type === normalized)) return normalized;
  return group.types.some(([type]) => type === "OTHER") ? "OTHER" : group.defaultType;
}

export function contactEntries(row, group, keepBlank = false) {
  let raw = row?.[group.key];
  if (typeof raw === "string" && raw) {
    try { raw = JSON.parse(raw); } catch { raw = []; }
  }
  if (!Array.isArray(raw)) return [];
  return raw.map((item) => typeof item === "string"
    ? { value: item, type: group.defaultType }
    : { value: text(item?.[group.valueKey] ?? item?.value ?? item?.text ?? item?.address), type: nativeType(group, item?.type || group.defaultType) })
    .filter((item) => keepBlank || item.value.trim());
}

export function contactPayload(row, includeId = true) {
  const result = { id: includeId ? text(row?.id) : "" };
  for (const key of TEXT_FIELDS) result[key] = text(row?.[key]);
  if (!result.sourceId) result.sourceId = text(row?.resId);
  if (!includeId && !result.sourceId && row?.id) result.sourceId = text(row.id);
  if (!includeId && !result.website && Array.isArray(row?.websites)) {
    const first = row.websites[0];
    result.website = text(first?.value ?? first?.website ?? first);
  }
  for (const group of CONTACT_FIELD_GROUPS) {
    result[group.key] = contactEntries(row, group).map((item) => ({ type: item.type || group.defaultType, [group.valueKey]: item.value.trim() }));
  }
  if (!includeId && row?.nasId) {
    result.nasId = text(row.nasId);
    result.syncTime = Number(row.syncTime || 0);
  }
  return result;
}

export function contactForm(row = null) {
  const value = contactPayload(row || { id: "", source: "nas" });
  for (const group of CONTACT_FIELD_GROUPS) {
    const entries = row ? contactEntries(row, group, true) : [];
    value[group.key] = entries.length ? entries : [{ value: "", type: group.defaultType }];
  }
  return value;
}

export function contactPrimaryPhone(row) {
  return contactEntries(row, CONTACT_FIELD_GROUPS[0])[0]?.value || "";
}

export function contactPrimaryEmail(row) {
  return contactEntries(row, CONTACT_FIELD_GROUPS[1])[0]?.value || "";
}

function hashText(value) {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) hash = (Math.imul(hash, 31) + value.charCodeAt(index)) | 0;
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

export function parseVCard(source) {
  const physical = text(source).replace(/\r\n?/g, "\n").split("\n");
  const lines = [];
  for (const line of physical) {
    if (/^[ \t]/.test(line) && lines.length) lines[lines.length - 1] += line.slice(1);
    else lines.push(line);
  }
  const result = [];
  let current = null;
  let rawCard = [];
  for (const line of lines) {
    if (!line) continue;
    if (line.toUpperCase() === "BEGIN:VCARD") {
      current = { ...contactPayload({}, false), source: "nas" };
      rawCard = [line];
      continue;
    }
    if (!current) continue;
    rawCard.push(line);
    if (line.toUpperCase() === "END:VCARD") {
      current.sourceId = `vcf_${hashText(rawCard.join("\n"))}_${result.length}`;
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
    else if (name === "TEL") current.phones.push({ type: vCardType(params, CONTACT_FIELD_GROUPS[0]), phone: vCardText(value) });
    else if (name === "EMAIL") current.emails.push({ type: vCardType(params, CONTACT_FIELD_GROUPS[1]), email: vCardText(value) });
    else if (name === "ADR") {
      const address = value.split(";").map(vCardText).filter(Boolean).join(", ");
      current.addresses.push({ type: vCardType(params, CONTACT_FIELD_GROUPS[2]), address });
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

export function contactVCard(row) {
  const lines = ["BEGIN:VCARD", "VERSION:3.0"];
  if (row.name) lines.push(`FN:${escapeVCard(row.name)}`);
  lines.push(`N:${[row.lastName, row.firstName, row.middleName, row.namePrefix, row.nameSuffix].map(escapeVCard).join(";")}`);
  if (row.nickname) lines.push(`NICKNAME:${escapeVCard(row.nickname)}`);
  if (row.company || row.department) lines.push(`ORG:${escapeVCard(row.company)};${escapeVCard(row.department)}`);
  if (row.title) lines.push(`TITLE:${escapeVCard(row.title)}`);
  if (row.website) lines.push(`URL:${escapeVCard(row.website)}`);
  if (row.note) lines.push(`NOTE:${escapeVCard(row.note)}`);
  for (const group of CONTACT_FIELD_GROUPS.slice(0, 3)) {
    for (const item of contactEntries(row, group)) {
      const property = group.key === "phones" ? "TEL" : group.key === "emails" ? "EMAIL" : "ADR";
      const value = group.key === "addresses" ? `;;${escapeVCard(item.value)};;;;` : escapeVCard(item.value);
      lines.push(`${property};TYPE=${exportType(group, item.type)}:${value}`);
    }
  }
  for (const item of contactEntries(row, CONTACT_FIELD_GROUPS[3])) {
    const property = item.type === "QQ" ? "X-QQ" : item.type === "WECHAT" ? "X-WECHAT" : item.type === "WEIBO" ? "X-WEIBO" : "IMPP";
    lines.push(`${property}:${escapeVCard(item.value)}`);
  }
  for (const item of contactEntries(row, CONTACT_FIELD_GROUPS[4])) {
    const property = item.type === "ANNIVERSARY" ? "X-ANNIVERSARY" : item.type === "LUNAR_BIRTHDAY" ? "X-LUNAR-BIRTHDAY" : "BDAY";
    lines.push(`${property}:${escapeVCard(item.value)}`);
  }
  lines.push("END:VCARD");
  return lines.join("\r\n");
}

/** 联系人数据、迁移、同步与文件格式，不包含任何平台视图。 */
export function useContacts() {
  const rows = ref([]);
  const selected = ref([]);
  const busy = ref(false);
  const loading = ref(false);
  const error = ref("");
  const notice = ref("");
  usePageToast({ error, notice });

  async function migrateLegacyCache() {
    if (await getSetting(MIGRATION_KEY)) return;
    const cache = await getSetting(CACHE_KEY);
    if (cache) {
      const legacy = JSON.parse(cache);
      if (Array.isArray(legacy) && legacy.length) await contactImport(legacy.map((row) => contactPayload(row, false)));
    }
    await setSetting(MIGRATION_KEY, "1");
  }

  async function load() {
    loading.value = true;
    try {
      await migrateLegacyCache();
      rows.value = (await contactList()) ?? [];
    } catch (e) {
      error.value = errorText(e);
      rows.value = [];
    } finally {
      loading.value = false;
    }
  }

  async function sync() {
    if (busy.value) return;
    busy.value = true;
    try {
      const result = await contactSync();
      if (Number(result?.failed || 0) > 0) error.value = t("app.contacts.syncFailed");
      else notice.value = t("common.state.syncDone");
      await load();
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }

  async function save(form) {
    const name = text(form.name).trim();
    if (!name) {
      error.value = t("app.contacts.nameRequired");
      return null;
    }
    try {
      const saved = await contactSave({ ...contactPayload(form), name });
      notice.value = t("common.state.saved");
      await load();
      return { saved, editing: Boolean(form.id) };
    } catch (e) { error.value = errorText(e); return null; }
  }

  async function remove(ids) {
    if (!ids.length) return;
    try {
      await contactDelete(ids);
      selected.value = [];
      await load();
    } catch (e) { error.value = errorText(e); }
  }

  async function systemImport() {
    busy.value = true;
    try {
      const count = await contactSystemImport();
      notice.value = t("app.contacts.importResult", { count });
      await load();
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }

  async function importFile(file) {
    if (!file) return;
    busy.value = true;
    try {
      const items = parseVCard(await file.text());
      if (!items.length) throw new Error(t("app.contacts.invalidVCard"));
      const count = await contactImport(items);
      notice.value = t("app.contacts.importResult", { count });
      await load();
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }

  function chosen() {
    return rows.value.filter((row) => selected.value.includes(row.id));
  }

  async function systemExport() {
    const items = chosen();
    if (!items.length) { error.value = t("app.contacts.noSelected"); return; }
    busy.value = true;
    try {
      const count = await contactSystemExport(items.map((row) => row.id));
      notice.value = t("app.contacts.exportSystemResult", { count });
      selected.value = [];
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }

  async function exportFile() {
    const items = selected.value.length ? chosen() : rows.value;
    if (!items.length) { error.value = t("app.contacts.noSelected"); return; }
    busy.value = true;
    try {
      const stamp = new Date().toISOString().replace(/[-:]/g, "").replace("T", "_").slice(0, 15);
      const name = `contacts_${stamp}.vcf`;
      const content = `${items.map(contactVCard).join("\r\n")}\r\n`;
      if (!isMobile()) {
        const path = await saveFileDialog({
          defaultPath: name,
          filters: [{ name: "vCard", extensions: ["vcf"] }],
        });
        if (!path) return;
        await textWrite(path, content);
      } else {
        downloadText(name, content, "text/vcard");
      }
      notice.value = t("app.contacts.exportFileResult", { count: items.length });
      selected.value = [];
    } catch (e) {
      error.value = errorText(e);
    } finally {
      busy.value = false;
    }
  }

  onMounted(load);
  onActivated(load);
  return { rows, selected, busy, loading, error, notice, load, sync, save, remove, systemImport, importFile, systemExport, exportFile };
}
