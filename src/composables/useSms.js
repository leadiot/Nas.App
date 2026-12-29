import { onActivated, onMounted, ref } from "vue";
import { getSetting, setSetting, smsDelete, smsImport, smsList, smsSave, smsSync, smsSystemExport, smsSystemImport, textWrite } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { isMobile } from "@/platform";
import { save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { downloadText, readJsonFile } from "@/views/mobile/app/shared";

const CACHE_KEY = "app.sms.cache";
const MIGRATION_KEY = "app.sms.db_migrated";
export const SMS_TYPES = [
  { value: 1, label: "app.sms.incoming" }, { value: 2, label: "app.sms.outgoing" },
  { value: 3, label: "app.sms.draft" }, { value: 4, label: "app.sms.outbox" },
  { value: 5, label: "app.sms.failed" }, { value: 6, label: "app.sms.queued" },
];
const TEXT_FIELDS = ["address", "body", "person", "threadId", "subject", "serviceCenter", "creator", "replyPathPresent", "source", "sourceId", "nasId"];
const NUMBER_FIELDS = ["date", "type", "protocol", "read", "status", "seen", "locked", "errorCode", "dateSent", "priority", "deliveryDate", "lockedAs", "syncTime"];
function text(value) { return value === null || value === undefined ? "" : String(value); }
export function smsTypeLabel(type) {
  const found = SMS_TYPES.find((item) => item.value === Number(type));
  return found ? t(found.label) : String(type ?? "");
}
export function smsPayload(row, includeId = true) {
  const result = { id: includeId ? text(row?.id) : "" };
  for (const key of TEXT_FIELDS) result[key] = text(row?.[key]);
  if (!result.sourceId) result.sourceId = text(row?.resId);
  for (const key of NUMBER_FIELDS) result[key] = Number(row?.[key] || 0) || 0;
  if (!result.type) result.type = 2;
  if (!result.date) result.date = Date.now();
  return result;
}
function parseType(value) {
  if (typeof value === "number") return value;
  const raw = text(value).trim();
  const numeric = Number(raw);
  if (raw && Number.isFinite(numeric)) return numeric;
  const found = SMS_TYPES.find((item) => t(item.label) === raw);
  if (found) return found.value;
  const aliases = { 收件箱: 1, 收件: 1, inbox: 1, 已发送: 2, sent: 2, 草稿: 3, draft: 3, 发件箱: 4, outbox: 4, 发送失败: 5, failed: 5, 待发送: 6, queued: 6 };
  return aliases[raw.toLowerCase()] || aliases[raw] || 2;
}
function parseDate(value) {
  if (typeof value === "number") return value;
  const raw = text(value).trim();
  if (!raw) return Date.now();
  if (/^\d+$/.test(raw)) return Number(raw);
  const time = Date.parse(raw.replace(/-/g, "/"));
  return Number.isFinite(time) ? time : Date.now();
}
function hashText(value) {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) hash = (Math.imul(hash, 31) + value.charCodeAt(index)) | 0;
  return hash;
}
export function normalizeSmsImport(item) {
  const value = smsPayload(item, false);
  value.type = parseType(item?.typeCode ?? item?.type);
  value.date = parseDate(item?.date);
  if (item?.dateSent) value.dateSent = parseDate(item.dateSent);
  if (!value.sourceId) value.sourceId = `import_${value.date}_${Math.abs(hashText(`${value.address}:${value.body}`))}`;
  if (!value.source) value.source = "nas";
  return value;
}
function csvCell(value) { return `"${text(value).replace(/"/g, '""')}"`; }
function exportJson(chosen) {
  return `${JSON.stringify(chosen.map((row) => ({ id: Number(row.id), address: text(row.address), body: text(row.body), date: Number(row.date || 0), typeCode: Number(row.type || 0), type: smsTypeLabel(row.type), read: Number(row.read || 0), status: Number(row.status || 0), seen: Number(row.seen || 0), subject: text(row.subject), serviceCenter: text(row.serviceCenter), locked: Number(row.locked || 0), dateSent: Number(row.dateSent || 0), person: text(row.person), threadId: text(row.threadId), protocol: Number(row.protocol || 0), source: text(row.source), sourceId: text(row.sourceId) })), null, 2)}\n`;
}
function exportCsv(chosen) {
  const head = "ID,地址,内容,日期,类型,已读,状态,已查看,主题,服务中心,锁定,发送日期,创建者,优先级,协议,联系人ID,会话ID";
  const lines = chosen.map((row) => [row.id, csvCell(row.address), csvCell(row.body), csvCell(formatShortTime(row.date)), csvCell(smsTypeLabel(row.type)), Number(row.read || 0), csvCell(row.status), Number(row.seen || 0), csvCell(row.subject), csvCell(row.serviceCenter), Number(row.locked || 0), row.dateSent ? csvCell(formatShortTime(row.dateSent)) : "", csvCell(row.creator), Number(row.priority || 0), csvCell(row.protocol === 1 ? "MMS" : "SMS"), csvCell(row.person), csvCell(row.threadId)].join(","));
  return `${head}\n${lines.join("\n")}\n`;
}
function exportTxt(chosen) {
  return chosen.map((row) => {
    const lines = [`【${smsTypeLabel(row.type)}】`, `ID: ${text(row.id)}`, `地址: ${text(row.address) || "未知"}`, `时间: ${formatShortTime(row.date)}`, `已读: ${Number(row.read || 0) === 1 ? "是" : "否"}`, `已查看: ${Number(row.seen || 0) === 1 ? "是" : "否"}`, `状态: ${text(row.status)}`, `协议: ${Number(row.protocol || 0) === 1 ? "MMS" : "SMS"}`];
    if (text(row.subject)) lines.push(`主题: ${text(row.subject)}`);
    if (text(row.serviceCenter)) lines.push(`服务中心: ${text(row.serviceCenter)}`);
    if (text(row.person)) lines.push(`联系人ID: ${text(row.person)}`);
    if (text(row.threadId)) lines.push(`会话ID: ${text(row.threadId)}`);
    lines.push("", "内容:", text(row.body), "");
    return `${lines.join("\n")}\n========================================\n`;
  }).join("\n");
}
export function useSms() {
  const rows = ref([]);
  const selected = ref([]);
  const busy = ref(false);
  const loading = ref(false);
  const error = ref("");
  const notice = ref("");
  usePageToast({ error, notice });
  async function migrate() {
    if (await getSetting(MIGRATION_KEY)) return;
    const cache = await getSetting(CACHE_KEY);
    if (cache) {
      const legacy = JSON.parse(cache);
      if (Array.isArray(legacy) && legacy.length) await smsImport(legacy.map(normalizeSmsImport));
    }
    await setSetting(MIGRATION_KEY, "1");
  }
  async function load() {
    loading.value = true;
    try { await migrate(); rows.value = (await smsList()) ?? []; }
    catch (e) { error.value = errorText(e); rows.value = []; }
    finally { loading.value = false; }
  }
  async function sync() {
    if (busy.value) return;
    busy.value = true;
    try {
      const result = await smsSync();
      if (Number(result?.failed || 0) > 0) error.value = t("app.sms.syncFailed"); else notice.value = t("common.state.syncDone");
      await load();
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }
  async function save(form) {
    const address = text(form.address).trim();
    const body = text(form.body).trim();
    if (!address) { error.value = t("app.sms.addressRequired"); return false; }
    if (!body) { error.value = t("app.sms.bodyRequired"); return false; }
    try { const saved = await smsSave({ ...smsPayload(form), address, body }); notice.value = t("common.state.saved"); await load(); return saved ?? true; }
    catch (e) { error.value = errorText(e); return false; }
  }
  async function remove(ids) {
    if (!ids.length) return;
    try { await smsDelete(ids); selected.value = []; await load(); }
    catch (e) { error.value = errorText(e); }
  }
  async function systemImport() {
    busy.value = true;
    try { const count = await smsSystemImport(); notice.value = t("app.sms.importResult", { count }); await load(); }
    catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }
  async function importFile(file) {
    if (!file) return;
    busy.value = true;
    try {
      const items = (await readJsonFile(file)).map(normalizeSmsImport);
      if (!items.length) throw new Error(t("app.sms.invalidFile"));
      const count = await smsImport(items);
      notice.value = t("app.sms.importResult", { count });
      await load();
    } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }
  function chosen() { return rows.value.filter((row) => selected.value.includes(row.id)); }
  async function systemExport() {
    const items = chosen();
    if (!items.length) { error.value = t("app.sms.noSelected"); return; }
    busy.value = true;
    try { const count = await smsSystemExport(items.map((row) => row.id)); notice.value = t("app.sms.exportSystemResult", { count }); selected.value = []; }
    catch (e) { error.value = errorText(e); } finally { busy.value = false; }
  }
  async function exportFile(format = "json") {
    const items = selected.value.length ? chosen() : rows.value;
    if (!items.length) { error.value = t("app.sms.noSelected"); return; }
    busy.value = true;
    try {
      const stamp = new Date().toISOString().replace(/[-:]/g, "").replace("T", "_").slice(0, 15);
      const extension = format === "csv" || format === "txt" ? format : "json";
      const name = `sms_${stamp}.${extension}`;
      const content = extension === "csv" ? exportCsv(items) : extension === "txt" ? exportTxt(items) : exportJson(items);
      if (!isMobile()) {
        const path = await saveFileDialog({
          defaultPath: name,
          filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
        });
        if (!path) return;
        await textWrite(path, content);
      } else {
        const type = extension === "csv" ? "text/csv;charset=utf-8" : extension === "txt" ? "text/plain;charset=utf-8" : "application/json";
        downloadText(name, content, type);
      }
      notice.value = t("app.sms.exportFileResult", { count: items.length });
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
