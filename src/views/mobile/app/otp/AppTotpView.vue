<!-- 动态口令：对应 Nas.Android AppTotpActivity / Info / Edit / Uri。 -->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { getSetting, otpDelete, otpGet, otpImport, otpList, otpSave, otpSync, setSetting } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { formatCode, generateCode, isValidSecret, parseOtpAuthUri, remainingSeconds } from "./totp";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

const LEGACY_KEY = "app.totp.entries";
const MIGRATED_KEY = "app.totp.migrated";

const rows = ref([]);
const view = ref("list");
const current = ref(null);
const code = ref("");
const now = ref(Date.now());
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const uriText = ref("");
const uriError = ref("");
const formError = ref({ account: "", secret: "" });
const syncing = ref(false);
const active = ref(false);
const form = ref(blankForm());
const scanVisible = ref(false);
const scanPreparing = ref(false);
const scanBusy = ref(false);
const scanError = ref("");
const scanVideo = ref(null);
usePageToast({ error, notice });

// 系统返回键：扫码层与确认框先关闭，再退出子视图（编辑/详情/导入）回列表
useBackHandler(dialog, () => { dialog.value = null; });
useBackHandler(scanVisible, closeScan);
useBackHandler(() => view.value !== "list", () => {
  if (view.value === "edit") {
    closeEditor();
  } else {
    backToList();
  }
});

let scanStream = null;
let scanFrameId = 0;
let scanResumeTimer = null;
let scanCanvas = null;
let scanDecoder = null;

let timer = null;
let refreshToken = 0;
let longPressTimer = null;
let suppressClick = false;
let legacyTried = false;

const menuItems = computed(() => [{ key: "sync", label: t("app.totp.sync") }]);

const barTitle = computed(() => displayTitle(current.value) || t("app.totp.title"));
const remaining = computed(() => remainingSeconds(current.value, now.value));
const progress = computed(() => {
  const period = Number(current.value?.period || 30);
  return Math.min(100, Math.round((remaining.value / period) * 100));
});
const displayCode = computed(() => formatCode(code.value || ""));

function blankForm() {
  return { id: "", issuer: "", account: "", secret: "", algorithm: 1, digits: 6, period: 30 };
}

/** 原生 NasAppOtpDvo.getDisplayTitle：发行方 (账号)，缺省用账号。 */
function displayTitle(row) {
  const issuer = String(row?.issuer ?? "").trim();
  const account = String(row?.account ?? "").trim();
  if (issuer) {
    return account ? `${issuer} (${account})` : issuer;
  }
  return account;
}

/** 原生 NasAppOtpDvo.getInitial：发行方或账号首字母，缺失显示 #。 */
function initial(row) {
  const source = String(row?.issuer ?? "").trim() || String(row?.account ?? "").trim();
  return source ? source.charAt(0).toUpperCase() : "#";
}

function legacyInput(entry) {
  return {
    nasId: String(entry?.nasId ?? ""),
    syncTime: Number(entry?.syncTime ?? 0) || 0,
    issuer: String(entry?.issuer ?? ""),
    account: String(entry?.account ?? ""),
    secret: String(entry?.secret ?? ""),
    algorithm: Number(entry?.algorithm ?? 1) || 1,
    digits: Number(entry?.digits ?? 6) || 6,
    period: Number(entry?.period ?? 30) || 30,
  };
}

/** 旧版把令牌存在 settings 的 app.totp.entries，首次进入时一次性导入本地表。 */
async function migrateLegacy() {
  if (legacyTried) {
    return;
  }
  legacyTried = true;

  try {
    if (await getSetting(MIGRATED_KEY)) {
      return;
    }
  } catch {
    return;
  }

  let entries = [];
  try {
    const text = await getSetting(LEGACY_KEY);
    entries = text ? JSON.parse(text) : [];
  } catch {
    entries = [];
  }

  try {
    if (Array.isArray(entries) && entries.length) {
      await otpImport(entries.map(legacyInput));
    }
    await setSetting(MIGRATED_KEY, "1");
  } catch (e) {
    error.value = errorText(e);
  }
}

async function load() {
  try {
    await migrateLegacy();
    rows.value = (await otpList()) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

async function refreshCode() {
  const item = current.value;
  if (!item) {
    return;
  }
  const token = ++refreshToken;
  const value = await generateCode(item, now.value);
  if (token === refreshToken) {
    code.value = value;
  }
}

function syncClock() {
  now.value = Date.now();
  refreshCode();
}

function startTimer() {
  stopTimer();
  timer = setInterval(syncClock, 1000);
}

function stopTimer() {
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
}

function onRowDown(row) {
  clearTimeout(longPressTimer);
  longPressTimer = setTimeout(() => {
    suppressClick = true;
    requestDelete(row);
  }, 600);
}

function onRowUp() {
  clearTimeout(longPressTimer);
}

function openInfo(row) {
  if (suppressClick) {
    suppressClick = false;
    return;
  }
  openDetail(row);
}

/** 详情页每次打开都重新取库，避免展示已被同步覆盖的旧值。 */
async function openDetail(row) {
  let item = row;
  try {
    item = (await otpGet(row.id)) ?? null;
  } catch (e) {
    error.value = errorText(e);
  }
  if (!item) {
    error.value = t("app.totp.notFound");
    await load();
    return;
  }
  current.value = item;
  now.value = Date.now();
  view.value = "info";
  syncClock();
  startTimer();
}

function backToList() {
  stopTimer();
  current.value = null;
  code.value = "";
  view.value = "list";
  load();
}

function openChoice() {
  dialog.value = "choice";
}

function cleanupScan() {
  if (scanFrameId) cancelAnimationFrame(scanFrameId);
  scanFrameId = 0;
  clearTimeout(scanResumeTimer);
  scanResumeTimer = null;
  scanStream?.getTracks().forEach((track) => track.stop());
  scanStream = null;
  if (scanVideo.value) scanVideo.value.srcObject = null;
}

function closeScan() {
  scanVisible.value = false;
  scanBusy.value = false;
  cleanupScan();
}

function resumeScanLater() {
  clearTimeout(scanResumeTimer);
  scanResumeTimer = setTimeout(() => {
    scanBusy.value = false;
    if (scanVisible.value) scanFrameId = requestAnimationFrame(decodeScanFrame);
  }, 1200);
}

async function saveScanned(text) {
  const parsed = parseOtpAuthUri(text);
  if (!parsed || !isValidSecret(parsed.secret)) {
    scanError.value = t("app.totp.invalidUri");
    return false;
  }
  if (accountExists(parsed.secret, null)) {
    scanError.value = t("app.totp.duplicate");
    return false;
  }

  try {
    await otpSave(parsed);
    notice.value = t("app.totp.added");
    closeScan();
    view.value = "list";
    await load();
    return true;
  } catch (e) {
    scanError.value = errorText(e);
    return false;
  }
}

function decodeScanFrame() {
  const video = scanVideo.value;
  if (!scanVisible.value || !video || scanBusy.value) return;
  if (!video.videoWidth || !scanDecoder) {
    scanFrameId = requestAnimationFrame(decodeScanFrame);
    return;
  }

  if (!scanCanvas) scanCanvas = document.createElement("canvas");
  const scale = Math.max(video.videoWidth, video.videoHeight) > 640
    ? 640 / Math.max(video.videoWidth, video.videoHeight)
    : 1;
  const width = Math.round(video.videoWidth * scale);
  const height = Math.round(video.videoHeight * scale);
  if (scanCanvas.width !== width) scanCanvas.width = width;
  if (scanCanvas.height !== height) scanCanvas.height = height;

  try {
    const ctx = scanCanvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(video, 0, 0, width, height);
    const image = ctx.getImageData(0, 0, width, height);
    const result = scanDecoder(image.data, width, height);
    if (result?.data) {
      scanBusy.value = true;
      scanError.value = "";
      saveScanned(result.data).then((added) => {
        if (!added && scanVisible.value) resumeScanLater();
      });
      return;
    }
  } catch {
    // 首帧尚未就绪时等待下一帧
  }
  scanFrameId = requestAnimationFrame(decodeScanFrame);
}

async function scan() {
  dialog.value = null;
  scanVisible.value = true;
  scanPreparing.value = true;
  scanBusy.value = false;
  scanError.value = "";

  try {
    if (!scanDecoder) {
      const { default: jsQR } = await import("jsqr");
      scanDecoder = jsQR;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      scanError.value = t("app.totp.scanUnsupported");
      return;
    }

    await nextTick();
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 }, height: { ideal: 720 } },
      audio: false,
    });
    // 权限弹窗期间用户可能已关闭扫码页，避免遗留相机流。
    if (!scanVisible.value) {
      stream.getTracks().forEach((track) => track.stop());
      return;
    }

    scanStream = stream;
    scanVideo.value.srcObject = stream;
    await scanVideo.value.play();
    scanFrameId = requestAnimationFrame(decodeScanFrame);
  } catch (e) {
    cleanupScan();
    scanError.value = errorText(e);
  } finally {
    scanPreparing.value = false;
  }
}

function openUri() {
  dialog.value = null;
  uriText.value = "";
  uriError.value = "";
  navigator.clipboard
    ?.readText?.()
    .then((text) => {
      // 原生只在剪贴板内容可解析时预填。
      if (text && parseOtpAuthUri(text)) {
        uriText.value = text;
      }
    })
    .catch(() => {});
  view.value = "uri";
}

function openManual() {
  dialog.value = null;
  form.value = blankForm();
  formError.value = { account: "", secret: "" };
  view.value = "edit";
}

function openEditor(row) {
  if (!row) {
    return;
  }
  stopTimer();
  form.value = {
    id: String(row.id ?? ""),
    issuer: row.issuer || "",
    account: row.account || "",
    secret: row.secret || "",
    algorithm: Number(row.algorithm) || 1,
    digits: Number(row.digits) || 6,
    period: Number(row.period) || 30,
  };
  formError.value = { account: "", secret: "" };
  view.value = "edit";
}

/** 编辑页返回：从详情进来的回详情（原生 finish 后回到详情页），否则回列表。 */
function closeEditor() {
  if (form.value.id && current.value) {
    view.value = "info";
    syncClock();
    startTimer();
    return;
  }
  backToList();
}

function normalizeSecret(value) {
  return String(value ?? "")
    .replace(/\s/g, "")
    .toUpperCase();
}

/** 原生 AppTotpEditActivity.parsePeriod：非整数、小于 1 或达到 1000 时按 30 处理。 */
function parsePeriod(value) {
  const text = String(value ?? "").trim();
  if (!/^\d+$/.test(text)) {
    return 30;
  }
  const period = Number(text);
  return period < 1 || period >= 1000 ? 30 : period;
}

function accountExists(secret, selfId) {
  return rows.value.some(
    (row) => normalizeSecret(row.secret) === secret && String(row.id) !== String(selfId ?? ""),
  );
}

/** 对应原生 save：账号必填、密钥非空且 Base32 合法，新增按密钥去重。 */
async function save() {
  formError.value = { account: "", secret: "" };
  const account = String(form.value.account ?? "").trim();
  const secret = normalizeSecret(form.value.secret);
  const editing = Boolean(form.value.id);

  if (!account) {
    formError.value = { ...formError.value, account: t("app.totp.accountRequired") };
    return;
  }
  if (!secret) {
    formError.value = { ...formError.value, secret: t("app.totp.secretRequired") };
    return;
  }
  if (!isValidSecret(secret)) {
    formError.value = { ...formError.value, secret: t("app.totp.secretInvalid") };
    return;
  }
  if (!editing && accountExists(secret, null)) {
    formError.value = { ...formError.value, secret: t("app.totp.duplicate") };
    return;
  }

  const input = {
    issuer: String(form.value.issuer ?? "").trim(),
    account,
    secret,
    algorithm: Number(form.value.algorithm) || 1,
    digits: Number(form.value.digits) || 6,
    period: parsePeriod(form.value.period),
  };
  if (editing) {
    input.id = form.value.id;
  }

  try {
    const saved = await otpSave(input);
    notice.value = editing ? t("app.totp.saved") : t("app.totp.added");
    await load();
    if (editing) {
      current.value = saved ?? (await otpGet(form.value.id));
      if (current.value) {
        view.value = "info";
        syncClock();
        startTimer();
        return;
      }
    }
    view.value = "list";
  } catch (e) {
    error.value = errorText(e);
  }
}

async function addFromUri() {
  uriError.value = "";
  const parsed = parseOtpAuthUri(uriText.value);
  if (!parsed || !isValidSecret(parsed.secret)) {
    uriError.value = t("app.totp.invalidUri");
    return;
  }
  if (accountExists(parsed.secret, null)) {
    uriError.value = t("app.totp.duplicate");
    return;
  }
  try {
    await otpSave(parsed);
    notice.value = t("app.totp.added");
    view.value = "list";
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function copyCode() {
  if (!current.value) {
    return;
  }
  const value = await generateCode(current.value, Date.now());
  if (!value || value.includes("-")) {
    error.value = t("app.totp.codeError");
    return;
  }
  try {
    await navigator.clipboard.writeText(value);
    notice.value = t("app.totp.copied");
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row) {
  if (!row) {
    return;
  }
  current.value = { ...row };
  dialog.value = "delete";
}

async function confirmDelete() {
  const row = current.value;
  dialog.value = null;
  if (!row) {
    return;
  }
  try {
    await otpDelete([String(row.id)]);
    if (view.value === "info") {
      stopTimer();
      current.value = null;
      code.value = "";
      view.value = "list";
    }
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function sync() {
  if (syncing.value) {
    return;
  }
  syncing.value = true;
  try {
    await otpSync();
    notice.value = t("app.syncDone");
    await load();
  } catch (e) {
    // 未绑定设备时给原生同款提示，其余错误保留服务端原文便于排查。
    const message = errorText(e);
    error.value = /未绑定|绑定设备/.test(message) ? t("app.totp.syncUnbound") : message;
  } finally {
    syncing.value = false;
  }
}

function onMenu(key) {
  if (key === "sync") {
    sync();
  }
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(() => {
  active.value = true;
  if (view.value === "list") {
    load();
  }
});
onDeactivated(() => {
  active.value = false;
  stopTimer();
  closeScan();
});
onBeforeUnmount(() => {
  active.value = false;
  stopTimer();
  clearTimeout(longPressTimer);
  cleanupScan();
});
</script>

<template>
  <div class="ap-page totp-page">
    <Teleport v-if="active && view === 'list'" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <!-- 列表：对应 activity_app_totp + item_app_totp -->
    <template v-if="view === 'list'">
      <div class="ap-card-list totp-list">
        <div v-for="row in rows" :key="row.id" class="ap-card totp-card">
          <button
            type="button"
            class="ap-card-btn totp-row"
            @click="openInfo(row)"
            @touchstart.passive="onRowDown(row)"
            @touchend="onRowUp"
            @touchcancel="onRowUp"
            @contextmenu.prevent="requestDelete(row)"
          >
            <span class="ap-avatar totp-avatar">{{ initial(row) }}</span>
            <span class="ap-body">
              <span class="totp-issuer">{{ row.issuer || $t("app.totp.untitled") }}</span>
              <span class="totp-account">{{ row.account }}</span>
            </span>
            <AppIcon class="ap-arrow" name="chevron-right" />
          </button>
        </div>
      </div>
      <button v-if="!rows.length" type="button" class="totp-empty" @click="openChoice">
        {{ $t("app.totp.empty") }}
      </button>
      <button type="button" class="ap-fab" :aria-label="$t('app.totp.addTitle')" @click="openChoice">
        <AppIcon name="plus" />
      </button>
    </template>

    <!-- 详情：对应 activity_app_totp_info -->
    <div v-else-if="view === 'info'" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="backToList">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ barTitle }}</span>
        <button type="button" :aria-label="$t('common.edit')" @click="openEditor(current)">
          <AppIcon name="edit" />
        </button>
      </div>
      <div class="ap-subbody totp-info-body">
        <div class="totp-info-card">
          <span class="ap-avatar totp-hero-avatar">{{ initial(current) }}</span>
          <span class="totp-hero-issuer">{{ current?.issuer || $t("app.totp.untitled") }}</span>
          <span class="totp-hero-account">{{ current?.account }}</span>
          <span class="totp-code">{{ displayCode }}</span>
          <span class="totp-countdown">{{ $t("app.totp.remaining", { count: remaining }) }}</span>
          <div class="totp-progress"><i :style="{ width: `${progress}%` }"></i></div>
        </div>
        <p class="totp-tip">{{ $t("app.totp.detailTip") }}</p>
      </div>
      <div class="totp-actions">
        <button type="button" class="btn btn-primary totp-action" @click="copyCode">
          {{ $t("app.totp.copy") }}
        </button>
        <button type="button" class="btn btn-danger totp-action" @click="requestDelete(current)">
          {{ $t("common.delete") }}
        </button>
      </div>
    </div>

    <!-- 手动添加/编辑：对应 activity_app_totp_edit -->
    <div v-else-if="view === 'edit'" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="closeEditor">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">
          {{ form.id ? $t("app.totp.editTitle") : $t("app.totp.addTitle") }}
        </span>
        <span class="totp-bar-gap"></span>
      </div>
      <div class="totp-form">
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.issuer") }}</span>
          <input v-model="form.issuer" class="totp-input" :placeholder="$t('app.totp.issuerHint')" maxlength="64" />
        </label>
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.account") }}</span>
          <input v-model="form.account" class="totp-input" :placeholder="$t('app.totp.accountHint')" maxlength="128" />
          <span v-if="formError.account" class="totp-error">{{ formError.account }}</span>
        </label>
        <label class="totp-field">
          <span class="totp-label danger">{{ $t("app.totp.secret") }}</span>
          <input
            v-model="form.secret"
            class="totp-input totp-secret"
            :placeholder="$t('app.totp.secretHint')"
            maxlength="128"
            autocapitalize="characters"
            spellcheck="false"
          />
          <span v-if="formError.secret" class="totp-error">{{ formError.secret }}</span>
          <span class="totp-helper">{{ $t("app.totp.secretHelper") }}</span>
        </label>
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.algorithm") }}</span>
          <select v-model.number="form.algorithm" class="totp-input">
            <option :value="1">SHA1</option>
            <option :value="2">SHA256</option>
            <option :value="3">SHA512</option>
          </select>
        </label>
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.digits") }}</span>
          <select v-model.number="form.digits" class="totp-input">
            <option :value="4">4</option>
            <option :value="6">6</option>
            <option :value="8">8</option>
          </select>
        </label>
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.period") }}</span>
          <input
            v-model="form.period"
            class="totp-input"
            type="number"
            inputmode="numeric"
            min="1"
            max="999"
            maxlength="3"
            :placeholder="$t('app.totp.periodHint')"
          />
        </label>
      </div>
      <div class="totp-footer">
        <button type="button" class="btn btn-primary btn-block totp-save" @click="save">{{ $t("common.save") }}</button>
      </div>
    </div>

    <!-- 链接添加：对应 activity_app_totp_uri -->
    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="backToList">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ $t("app.totp.addTitle") }}</span>
        <span class="totp-bar-gap"></span>
      </div>
      <div class="totp-form">
        <label class="totp-field">
          <span class="totp-label">{{ $t("app.totp.uriLabel") }}</span>
          <textarea
            v-model="uriText"
            class="totp-input totp-uri"
            rows="4"
            :placeholder="$t('app.totp.uriHint')"
            spellcheck="false"
          ></textarea>
          <span v-if="uriError" class="totp-error">{{ uriError }}</span>
          <span class="totp-helper">{{ $t("app.totp.uriHelper") }}</span>
        </label>
      </div>
      <div class="totp-footer">
        <button type="button" class="btn btn-primary btn-block totp-save" @click="addFromUri">{{ $t("app.totp.add") }}</button>
      </div>
    </div>

    <!-- 相机直扫：解析并校验 otpauth:// 后直接添加 -->
    <div v-if="scanVisible" class="totp-scan-mask">
      <video ref="scanVideo" class="totp-scan-video" playsinline muted autoplay></video>
      <div class="totp-scan-overlay">
        <div class="totp-scan-frame"></div>
        <p class="totp-scan-hint">{{ $t("app.totp.scanHint") }}</p>
        <p v-if="scanError" class="totp-scan-error">{{ scanError }}</p>
        <p v-else-if="scanPreparing" class="totp-scan-status">{{ $t("app.totp.scanPreparing") }}</p>
        <p v-else-if="scanBusy" class="totp-scan-status">{{ $t("app.totp.scanBusy") }}</p>
        <button type="button" class="totp-scan-close" :aria-label="$t('common.close')" @click="closeScan">
          <AppIcon name="close" />
        </button>
      </div>
    </div>

    <!-- 添加方式：原生 AlertDialog.setItems 的三项列表 -->
    <div v-if="dialog === 'choice'" class="ap-dialog-mask totp-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog totp-chooser">
        <h3>{{ $t("app.totp.addTitle") }}</h3>
        <div class="totp-chooser-list">
          <button type="button" @click="scan">{{ $t("app.totp.scan") }}</button>
          <button type="button" @click="openUri">{{ $t("app.totp.uri") }}</button>
          <button type="button" @click="openManual">{{ $t("app.totp.manual") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask ap-center-mask totp-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.totp.deleteConfirm", { title: displayTitle(current) }) }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.totp-page {
  position: relative;
}

/* 列表：RecyclerView paddingTop 4 / paddingBottom 80，item margin 12×4 */
.totp-list {
  gap: 0;
  padding: 4px 0 80px;
}

.totp-card {
  margin: 4px 12px;
  border: 0.5px solid var(--border);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
}

.totp-row {
  min-height: 0;
  padding: 12px;
  gap: 12px;
}

.totp-row:active {
  background: var(--hover);
}

.totp-avatar {
  width: 40px;
  height: 40px;
  font-size: 18px;
}

.totp-issuer {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 700;
  line-height: 1.25;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.totp-account {
  margin-top: 2px;
  overflow: hidden;
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.totp-empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  border: 0;
  background: transparent;
  color: var(--brand);
  font-size: 16px;
}

/* 详情：卡片 margin 16，内边距 20×24 */
.totp-info-body {
  padding: 0;
}

.totp-info-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  margin: 16px 16px 0;
  padding: 24px 20px;
  border: 0.5px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
  text-align: center;
}

.totp-hero-avatar {
  width: 80px;
  height: 80px;
  font-size: 36px;
}

.totp-hero-issuer {
  margin-top: 12px;
  color: var(--text);
  font-size: 20px;
  font-weight: 700;
  line-height: 1.25;
}

.totp-hero-account {
  margin-top: 2px;
  color: var(--text-hint, var(--muted));
  font-size: 14px;
  line-height: 1.3;
}

.totp-code {
  margin-top: 20px;
  color: var(--brand-strong, var(--brand));
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 40px;
  font-weight: 700;
  letter-spacing: 0.15em;
  line-height: 1.1;
  font-variant-numeric: tabular-nums;
}

.totp-countdown {
  margin-top: 8px;
  color: var(--text-soft);
  font-size: 13px;
}

.totp-progress {
  width: 100%;
  height: 6px;
  margin-top: 12px;
  overflow: hidden;
  border-radius: 3px;
  background: var(--border);
}

.totp-progress > i {
  display: block;
  height: 100%;
  background: var(--brand);
  transition: width 0.9s linear;
}

.totp-tip {
  margin: 24px 24px 0;
  color: var(--text-hint, var(--muted));
  font-size: 12px;
  line-height: 1.6;
  text-align: center;
}

/* 底部操作栏：白底，padding 16×8，按钮高 48 */
.totp-actions {
  display: flex;
  flex: none;
  gap: 8px;
  padding: 8px 16px calc(8px + var(--inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.totp-action {
  flex: 1;
  min-height: 48px;
  border-radius: 8px;
  font-size: 14px;
  font-weight: 600;
}

/* 编辑 / 链接：整页表单 + 底部通栏按钮 */
.totp-form {
  flex: 1;
  overflow-y: auto;
  padding: 16px;
}

.totp-field {
  display: flex;
  flex-direction: column;
  margin-bottom: 16px;
}

.totp-label {
  color: var(--text-soft);
  font-size: 13px;
}

.totp-label.danger {
  color: var(--danger);
}

.totp-input {
  width: 100%;
  min-height: 44px;
  margin-top: 4px;
  padding: 8px 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  outline: none;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
}

.totp-input:focus {
  border-color: var(--brand);
}

.totp-secret {
  letter-spacing: 0.1em;
  text-transform: uppercase;
}

.totp-uri {
  min-height: 96px;
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 13px;
  line-height: 1.5;
  resize: vertical;
}

.totp-error {
  margin-top: 4px;
  color: var(--danger);
  font-size: 12px;
}

.totp-helper {
  margin-top: 4px;
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.4;
}

.totp-footer {
  flex: none;
  padding: 8px 16px calc(8px + var(--inset-bottom));
  background: var(--bg);
}

.totp-save {
  min-height: 48px;
  border-radius: 8px;
  font-size: 15px;
  font-weight: 600;
}

.totp-bar-gap {
  width: 40px;
  height: 40px;
}

/* 相机扫码：视频铺满，扫描框与状态层独立，关闭按钮避开状态栏 */
.totp-scan-mask {
  position: fixed;
  inset: 0;
  z-index: 1000;
  background: #000;
}

.totp-scan-video {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.totp-scan-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: #fff;
  pointer-events: none;
}

.totp-scan-frame {
  width: min(64vw, 240px);
  aspect-ratio: 1;
  border: 2px solid rgba(255, 255, 255, 0.85);
  border-radius: 12px;
  box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.45);
}

.totp-scan-hint {
  margin-top: 24px;
  padding: 0 24px;
  font-size: 14px;
  text-align: center;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6);
}

.totp-scan-error,
.totp-scan-status {
  max-width: calc(100vw - 48px);
  margin-top: 12px;
  padding: 6px 12px;
  border-radius: 6px;
  background: rgba(0, 0, 0, 0.65);
  font-size: 12px;
  text-align: center;
}

.totp-scan-error {
  background: rgba(214, 69, 69, 0.9);
}

.totp-scan-close {
  position: absolute;
  top: calc(16px + var(--inset-top));
  right: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border: 0;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.55);
  color: #fff;
  pointer-events: auto;
}

.totp-scan-close svg {
  width: 24px;
  height: 24px;
}

/* 添加方式：原生 setItems 列表，行高 48、文字 16sp、左右 24、分割线 */
.totp-mask {
  align-items: center;
  padding: 24px;
}

.totp-chooser {
  max-height: 70vh;
  padding: 24px 0 8px;
}

.totp-chooser h3 {
  margin: 0;
  padding: 0 24px 16px;
  font-size: 18px;
  font-weight: 600;
}

.totp-chooser-list {
  display: flex;
  flex-direction: column;
  border-top: 1px solid var(--border);
}

.totp-chooser-list button {
  min-height: 48px;
  padding: 0 24px;
  border: 0;
  border-bottom: 1px solid var(--border);
  background: transparent;
  color: var(--text);
  font-size: 16px;
  text-align: left;
}

.totp-chooser-list button:last-child {
  border-bottom: 0;
}

.totp-chooser-list button:active {
  background: var(--hover);
}
</style>
