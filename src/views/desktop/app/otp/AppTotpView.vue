<!-- 桌面端动态口令：表格直接展示实时口令，支持复制与弹窗编辑。 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from "vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { getSetting, otpDelete, otpImport, otpList, otpSave, otpSync, setSetting } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { formatCode, generateCode, isValidSecret, parseOtpAuthUri, remainingSeconds } from "@/views/mobile/app/otp/totp";

const LEGACY_KEY = "app.totp.entries";
const MIGRATED_KEY = "app.totp.migrated";
const rows = ref([]);
const selected = ref([]);
const codes = ref({});
const now = ref(Date.now());
const PAGE_SIZE = 10;
const keyword = ref("");
const key = ref("");
const page = ref(1);
const loading = ref(false);
const syncing = ref(false);
const error = ref("");
const notice = ref("");
const editorOpen = ref(false);
const uriOpen = ref(false);
const deleteOpen = ref(false);
const uriText = ref("");
const uriError = ref("");
const formError = ref({ account: "", secret: "" });
const form = ref(blankForm());
let timer = null;
let legacyTried = false;
usePageToast({ error, notice });

const columns = [
  { key: "issuer", label: "app.totp.issuer", width: 170 },
  { key: "account", label: "app.totp.account", width: 210 },
  { key: "code", label: "app.totp.copy", width: 170 },
  { key: "remaining", label: "app.totp.period", width: 120 },
  { key: "actions", label: "common.actions", width: 126 },
];
const filteredRows = computed(() => {
  const search = key.value.toLowerCase();
  if (!search) return rows.value;
  return rows.value.filter((row) => [row.issuer, row.account].some((value) => String(value || "").toLowerCase().includes(search)));
});
const totalPages = computed(() => Math.ceil(filteredRows.value.length / PAGE_SIZE));
const pagedRows = computed(() => filteredRows.value.slice((page.value - 1) * PAGE_SIZE, page.value * PAGE_SIZE));
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
watch(totalPages, (pages) => {
  if (page.value > pages) page.value = pages || 1;
});
function applySearch() { key.value = keyword.value.trim(); page.value = 1; }
function clearSearch() { keyword.value = ""; applySearch(); }
function changePage(delta) { page.value = Math.min(Math.max(1, page.value + delta), totalPages.value || 1); }
function blankForm() { return { id: "", issuer: "", account: "", secret: "", algorithm: 1, digits: 6, period: 30 }; }
function displayTitle(row) {
  const issuer = String(row?.issuer ?? "").trim();
  const account = String(row?.account ?? "").trim();
  return issuer && account ? `${issuer} (${account})` : issuer || account;
}
function normalizeSecret(value) { return String(value ?? "").replace(/\s/g, "").toUpperCase(); }
async function migrate() {
  if (legacyTried) return;
  legacyTried = true;
  try { if (await getSetting(MIGRATED_KEY)) return; } catch { return; }
  let entries = [];
  try { const text = await getSetting(LEGACY_KEY); entries = text ? JSON.parse(text) : []; } catch { entries = []; }
  if (Array.isArray(entries) && entries.length) {
    await otpImport(entries.map((entry) => ({ nasId: String(entry?.nasId ?? ""), syncTime: Number(entry?.syncTime ?? 0) || 0, issuer: String(entry?.issuer ?? ""), account: String(entry?.account ?? ""), secret: String(entry?.secret ?? ""), algorithm: Number(entry?.algorithm ?? 1) || 1, digits: Number(entry?.digits ?? 6) || 6, period: Number(entry?.period ?? 30) || 30 })));
  }
  await setSetting(MIGRATED_KEY, "1");
}
async function load() {
  loading.value = true;
  try { await migrate(); rows.value = (await otpList()) ?? []; await refreshCodes(); }
  catch (e) { error.value = errorText(e); rows.value = []; }
  finally { loading.value = false; }
}
async function refreshCodes() {
  const values = await Promise.all(rows.value.map(async (row) => [String(row.id), await generateCode(row, now.value)]));
  codes.value = Object.fromEntries(values);
}
function startTimer() { stopTimer(); timer = setInterval(async () => { now.value = Date.now(); await refreshCodes(); }, 1000); }
function stopTimer() { if (timer) { clearInterval(timer); timer = null; } }
async function sync() {
  if (syncing.value) return;
  syncing.value = true;
  try { await otpSync(); notice.value = t("app.totp.syncDone"); await load(); }
  catch (e) { const message = errorText(e); error.value = /未绑定|绑定设备/.test(message) ? t("app.totp.syncUnbound") : message; }
  finally { syncing.value = false; }
}
function openCreate() { form.value = blankForm(); formError.value = { account: "", secret: "" }; editorOpen.value = true; }
function openEdit(row) {
  form.value = { id: String(row.id ?? ""), issuer: row.issuer || "", account: row.account || "", secret: row.secret || "", algorithm: Number(row.algorithm) || 1, digits: Number(row.digits) || 6, period: Number(row.period) || 30 };
  formError.value = { account: "", secret: "" };
  editorOpen.value = true;
}
async function submit() {
  formError.value = { account: "", secret: "" };
  const account = String(form.value.account ?? "").trim();
  const secret = normalizeSecret(form.value.secret);
  if (!account) { formError.value.account = t("app.totp.accountRequired"); return; }
  if (!secret) { formError.value.secret = t("app.totp.secretRequired"); return; }
  if (!isValidSecret(secret)) { formError.value.secret = t("app.totp.secretInvalid"); return; }
  if (rows.value.some((row) => normalizeSecret(row.secret) === secret && String(row.id) !== String(form.value.id))) { formError.value.secret = t("app.totp.duplicate"); return; }
  const period = Number(form.value.period);
  const input = { issuer: String(form.value.issuer ?? "").trim(), account, secret, algorithm: Number(form.value.algorithm) || 1, digits: Number(form.value.digits) || 6, period: Number.isInteger(period) && period > 0 && period < 1000 ? period : 30 };
  if (form.value.id) input.id = form.value.id;
  try { await otpSave(input); editorOpen.value = false; notice.value = t(form.value.id ? "app.totp.saved" : "app.totp.added"); await load(); }
  catch (e) { error.value = errorText(e); }
}
function openUri() {
  uriText.value = "";
  uriError.value = "";
  navigator.clipboard?.readText?.().then((text) => { if (text && parseOtpAuthUri(text)) uriText.value = text; }).catch(() => {});
  uriOpen.value = true;
}
async function addFromUri() {
  uriError.value = "";
  const parsed = parseOtpAuthUri(uriText.value);
  if (!parsed) { uriError.value = t("app.totp.invalidUri"); return; }
  if (rows.value.some((row) => normalizeSecret(row.secret) === parsed.secret)) { uriError.value = t("app.totp.duplicate"); return; }
  try { await otpSave(parsed); uriOpen.value = false; notice.value = t("app.totp.added"); await load(); }
  catch (e) { error.value = errorText(e); }
}
async function copyCode(row) {
  const value = await generateCode(row, Date.now());
  if (!value || value.includes("-")) { error.value = t("app.totp.codeError"); return; }
  try { await navigator.clipboard.writeText(value); notice.value = t("app.totp.copied"); }
  catch (e) { error.value = errorText(e); }
}
async function removeSelected() {
  if (!selected.value.length) return;
  try { await otpDelete(selected.value.map(String)); deleteOpen.value = false; selected.value = []; await load(); }
  catch (e) { error.value = errorText(e); }
}
onMounted(() => { load(); startTimer(); });
onActivated(() => { load(); startTimer(); });
onDeactivated(stopTimer);
onBeforeUnmount(stopTimer);
</script>

<template>
  <PageShell fill :title="$t('quick.totp')">
    <template #actions>
      <button type="button" class="btn" :disabled="syncing" @click="sync">{{ $t("app.totp.sync") }}</button>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn primary" @click="openCreate">{{ $t("app.totp.manual") }}</button>
        <button type="button" class="btn" @click="openUri">{{ $t("app.totp.uri") }}</button>
        <button type="button" class="btn btn-danger" :disabled="!selected.length" @click="deleteOpen = true">{{ $t("common.delete") }}</button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input v-model="keyword" class="input search-input" type="search" :placeholder="$t('common.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <button type="button" class="btn search-btn" @click="applySearch">{{ $t("common.search") }}</button>
        </div>
      </div>
    </div>
    <div v-if="error" class="notice">{{ error }}</div><div v-else-if="notice" class="notice">{{ notice }}</div>
    <DataTable v-model="selected" class="table-body" :columns="columns" :rows="pagedRows" :loading="loading" :empty-text="key ? $t('files.table.emptyFiltered') : $t('app.totp.empty')" @row-dblclick="openEdit">
      <template #cell-issuer="{ row }"><span class="issuer">{{ row.issuer || $t("app.totp.untitled") }}</span></template>
      <template #cell-account="{ row }">{{ row.account || "—" }}</template>
      <template #cell-code="{ row }"><button type="button" class="code" :title="$t('app.totp.copy')" @click.stop="copyCode(row)">{{ formatCode(codes[String(row.id)] || "") || "—" }}</button></template>
      <template #cell-remaining="{ row }">{{ $t("app.totp.remaining", { count: remainingSeconds(row, now) }) }}</template>
      <template #cell-actions="{ row }"><div class="row-actions"><button type="button" class="btn" @click.stop="openEdit(row)">{{ $t("common.edit") }}</button><button type="button" class="btn btn-danger" @click.stop="selected = [row.id]; deleteOpen = true">{{ $t("common.delete") }}</button></div></template>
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

    <div v-if="editorOpen" class="dialog-mask" @click.self="editorOpen = false"><form class="dialog otp-editor" @submit.prevent="submit"><h3 class="dialog-title">{{ form.id ? $t("app.totp.editTitle") : $t("app.totp.addTitle") }}</h3><div class="form-grid">
      <label class="field"><span>{{ $t("app.totp.issuer") }}</span><input v-model="form.issuer" class="input" :placeholder="$t('app.totp.issuerHint')" /></label>
      <label class="field"><span>{{ $t("app.totp.account") }}</span><input v-model="form.account" class="input" :placeholder="$t('app.totp.accountHint')" /><small v-if="formError.account" class="error-text">{{ formError.account }}</small></label>
      <label class="field full"><span>{{ $t("app.totp.secret") }}</span><input v-model="form.secret" class="input secret" :placeholder="$t('app.totp.secretHint')" spellcheck="false" /><small v-if="formError.secret" class="error-text">{{ formError.secret }}</small><small>{{ $t("app.totp.secretHelper") }}</small></label>
      <label class="field"><span>{{ $t("app.totp.algorithm") }}</span><select v-model.number="form.algorithm" class="select"><option :value="1">SHA1</option><option :value="2">SHA256</option><option :value="3">SHA512</option></select></label>
      <label class="field"><span>{{ $t("app.totp.digits") }}</span><select v-model.number="form.digits" class="select"><option :value="4">4</option><option :value="6">6</option><option :value="8">8</option></select></label>
      <label class="field"><span>{{ $t("app.totp.period") }}</span><input v-model="form.period" class="input" type="number" min="1" max="999" /></label>
    </div><div class="dialog-actions"><button type="button" class="btn" @click="editorOpen = false">{{ $t("common.cancel") }}</button><button type="submit" class="btn primary">{{ $t("common.save") }}</button></div></form></div>
    <div v-if="uriOpen" class="dialog-mask" @click.self="uriOpen = false"><form class="dialog otp-editor" @submit.prevent="addFromUri"><h3 class="dialog-title">{{ $t("app.totp.uri") }}</h3><label class="field"><span>{{ $t("app.totp.uriLabel") }}</span><textarea v-model="uriText" class="input uri-input" rows="5" :placeholder="$t('app.totp.uriHint')"></textarea><small v-if="uriError" class="error-text">{{ uriError }}</small><small>{{ $t("app.totp.uriHelper") }}</small></label><div class="dialog-actions"><button type="button" class="btn" @click="uriOpen = false">{{ $t("common.cancel") }}</button><button type="submit" class="btn primary">{{ $t("app.totp.add") }}</button></div></form></div>
    <div v-if="deleteOpen" class="dialog-mask" @click.self="deleteOpen = false"><div class="dialog"><h3 class="dialog-title">{{ $t("common.delete") }}</h3><p class="dialog-text">{{ selected.length === 1 ? $t("app.totp.deleteConfirm", { title: displayTitle(rows.find((row) => row.id === selected[0])) }) : $t("app.contacts.deleteConfirm") }}</p><div class="dialog-actions"><button type="button" class="btn" @click="deleteOpen = false">{{ $t("common.cancel") }}</button><button type="button" class="btn btn-danger" @click="removeSelected">{{ $t("common.delete") }}</button></div></div></div>
  </PageShell>
</template>

<style scoped>
.issuer { color: var(--text); }
.code { padding: 2px 6px; border: 0; border-radius: 4px; background: transparent; color: var(--accent); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 18px; font-weight: 700; letter-spacing: 1px; cursor: pointer; }
.code:hover { background: var(--accent-soft); }
.row-actions { display: flex; gap: 6px; }
.row-actions .btn { height: 26px; padding: 0 8px; font-size: 12px; }
.otp-editor { width: 600px; }
.form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
.field { display: flex; flex-direction: column; gap: 6px; }
.field.full { grid-column: 1 / -1; }
.field > span { color: var(--text-soft); font-size: 12px; }
.field small { color: var(--muted); font-size: 12px; }
.secret, .uri-input { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.uri-input { height: auto; padding: 10px; resize: vertical; }
.error-text { color: var(--danger) !important; }
</style>
