<!-- 动态口令：对应 Nas.Android AppTotpActivity / Info / Edit / Uri。 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { getSetting, setSetting, syncPull, syncPush } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { asArray } from "../shared";
import { generateCode, parseOtpAuthUri, remainingSeconds } from "./totp";
import "../app.css";

const STORAGE_KEY = "app.totp.entries";
const SYNC_KEY = "app.totp.syncTime";

const rows = ref([]);
const codes = ref({});
const now = ref(Date.now());
const detail = ref(null);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const editor = ref(false);
const active = ref(false);
const uriText = ref("");
const form = ref({ id: "", issuer: "", account: "", secret: "", algorithm: 1, digits: 6, period: 30 });
const original = ref("");
const toastMode = usePageToast({ error, notice });

let timer = null;
let seq = 0;
let refreshToken = 0;
let longPressTimer = null;
let suppressClick = false;

const menuItems = computed(() => [{ key: "sync", label: t("app.sync") }]);

function nextId() {
  seq += 1;
  return `otp-${Date.now()}-${seq}`;
}

async function persist() {
  await setSetting(STORAGE_KEY, JSON.stringify(rows.value));
}

function blankForm() {
  form.value = { id: "", issuer: "", account: "", secret: "", algorithm: 1, digits: 6, period: 30 };
  original.value = "";
}

async function load() {
  try {
    const text = await getSetting(STORAGE_KEY);
    rows.value = text ? JSON.parse(text) : [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
  await refreshCodes();
}

async function refreshCodes() {
  now.value = Date.now();
  const token = ++refreshToken;
  const values = {};
  await Promise.all(
    rows.value.map(async (row) => {
      values[row.id] = await generateCode(row, now.value);
    }),
  );
  if (token === refreshToken) {
    codes.value = values;
  }
}

function progress(row) {
  const period = Number(row?.period || 30);
  return Math.round(((remainingSeconds(row, now.value) / period) * 100));
}

function avatar(row) {
  return String(row?.issuer || row?.account || "?").trim().charAt(0).toUpperCase();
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

function openRow(row) {
  if (suppressClick) {
    suppressClick = false;
    return;
  }
  detail.value = row;
}

function openCreate() {
  dialog.value = "choice";
}

function openUri() {
  blankForm();
  navigator.clipboard?.readText?.().then((text) => {
    uriText.value = text || "";
  }).catch(() => {
    uriText.value = "";
  });
  dialog.value = "uri";
}

function openManual() {
  blankForm();
  dialog.value = null;
  editor.value = true;
}

function addFromUri() {
  const parsed = parseOtpAuthUri(uriText.value);
  if (!parsed) {
    error.value = t("app.totp.invalidUri");
    return;
  }
  if (rows.value.some((row) => row.secret === parsed.secret)) {
    error.value = t("app.totp.duplicate");
    return;
  }
  rows.value.unshift({ ...parsed, id: nextId(), modifyTime: Date.now() });
  persist().then(refreshCodes);
  dialog.value = null;
  notice.value = t("app.saved");
}

function openEdit(row = detail.value) {
  if (!row) {
    return;
  }
  form.value = { ...row };
  original.value = JSON.stringify(form.value);
  dialog.value = null;
  editor.value = true;
}

async function save() {
  const secret = form.value.secret.replace(/\s/g, "").toUpperCase();
  if (!secret) {
    error.value = t("app.totp.secret");
    return;
  }
  if (rows.value.some((row) => row.secret === secret && row.id !== form.value.id)) {
    error.value = t("app.totp.duplicate");
    return;
  }

  const record = {
    ...form.value,
    id: form.value.id || nextId(),
    secret,
    algorithm: Number(form.value.algorithm),
    digits: Number(form.value.digits),
    period: Number(form.value.period),
    modifyTime: Date.now(),
  };
  const index = rows.value.findIndex((row) => row.id === record.id);
  if (index >= 0) {
    rows.value.splice(index, 1, record);
  } else {
    rows.value.unshift(record);
  }
  await persist();
  await refreshCodes();
  if (detail.value?.id === record.id) {
    detail.value = record;
  }
  editor.value = false;
  notice.value = t("app.saved");
}

function requestCloseEditor() {
  if (JSON.stringify(form.value) !== original.value) {
    dialog.value = "discard";
    return;
  }
  editor.value = false;
}

async function copyCode(row = detail.value) {
  const code = codes.value[row?.id];
  if (!code || !navigator.clipboard) {
    return;
  }
  try {
    await navigator.clipboard.writeText(code);
    notice.value = t("app.totp.copied");
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestDelete(row = detail.value) {
  form.value = { ...row };
  dialog.value = "delete";
}

async function confirmDelete() {
  rows.value = rows.value.filter((row) => row.id !== form.value.id);
  await persist();
  await refreshCodes();
  if (detail.value?.id === form.value.id) {
    detail.value = null;
  }
  dialog.value = null;
}

async function sync() {
  try {
    const last = Number((await getSetting(SYNC_KEY)) ?? 0);
    const result = await syncPull("Otp", last, 1, 100);
    const incoming = asArray(result);
    for (const record of incoming) {
      const id = String(record.nasId ?? record.id ?? nextId());
      const index = rows.value.findIndex((row) => row.id === id || row.secret === record.secret);
      const item = {
        ...record,
        id,
        secret: String(record.secret ?? ""),
        algorithm: Number(record.algorithm || 1),
        digits: Number(record.digits || 6),
        period: Number(record.period || 30),
      };
      if (index >= 0) {
        rows.value.splice(index, 1, item);
      } else {
        rows.value.unshift(item);
      }
    }
    await setSetting(SYNC_KEY, String(Date.now()));
    await persist();
    await refreshCodes();
    notice.value = t("app.syncDone");
  } catch (e) {
    error.value = errorText(e);
  }
}

async function push(row) {
  try {
    await syncPush("Otp", {
      issuer: row.issuer,
      account: row.account,
      secret: row.secret,
      secretAlg: 1,
      algorithm: row.algorithm,
      digits: row.digits,
      period: row.period,
    });
    notice.value = t("app.syncDone");
  } catch (e) {
    error.value = errorText(e);
  }
}

function onMenu(key) {
  if (key === "sync") {
    sync();
  } else if (key === "push") {
    push(detail.value);
  }
}

function startTimer() {
  if (!timer) {
    timer = setInterval(refreshCodes, 1000);
  }
}

onMounted(() => {
  active.value = true;
  load();
  startTimer();
});
onActivated(() => {
  load();
  startTimer();
});
onDeactivated(() => {
  active.value = false;
});
onBeforeUnmount(() => {
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
  clearTimeout(longPressTimer);
});
</script>

<template>
  <div class="ap-page">
    <Teleport v-if="active && !editor && !detail" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor && !detail">
      <div class="ap-card-list">
        <div v-for="row in rows" :key="row.id" class="ap-card">
          <button
            type="button"
            class="ap-card-btn"
            @click="openRow(row)"
            @touchstart.passive="onRowDown(row)"
            @touchend="onRowUp"
            @touchcancel="onRowUp"
          >
            <span class="ap-avatar">{{ avatar(row) }}</span>
            <span class="ap-body">
              <span class="ap-name" style="font-weight: 700">{{ row.issuer || $t("app.totp.title") }}</span>
              <span class="ap-desc">{{ row.account || "—" }}</span>
            </span>
            <AppIcon class="ap-arrow" name="chevron-right" />
          </button>
        </div>
        <p v-if="!rows.length" class="ap-empty">{{ $t("app.totp.empty") }}</p>
      </div>
      <button type="button" class="ap-fab" :aria-label="$t('app.totp.add')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
    </template>

    <div v-else-if="detail && !editor" class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="detail = null"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ $t("app.totp.detail") }}</span>
        <button type="button" :aria-label="$t('common.edit')" @click="openEdit(detail)"><AppIcon name="edit" /></button>
      </div>
      <div class="ap-subbody">
        <div class="ap-card">
          <div class="ap-detail-hero">
            <span class="ap-avatar">{{ avatar(detail) }}</span>
            <span class="ap-hero-name">{{ detail.issuer || $t("app.totp.title") }}</span>
            <span class="ap-hero-sub">{{ detail.account || "—" }}</span>
            <span class="ap-totp-code">{{ codes[detail.id] || "------" }}</span>
            <span class="ap-desc">{{ $t("app.totp.remaining", { count: remainingSeconds(detail, now) }) }}</span>
            <div class="ap-progress" style="width: 100%"><i :style="{ width: `${progress(detail)}%` }"></i></div>
          </div>
        </div>
      </div>
      <div class="ap-bottom-actions">
        <button type="button" class="ap-btn" @click="copyCode(detail)">{{ $t("app.totp.copy") }}</button>
        <button type="button" class="ap-btn danger" @click="requestDelete(detail)">{{ $t("common.delete") }}</button>
      </div>
    </div>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="requestCloseEditor"><AppIcon name="arrow-back" /></button>
        <span class="ap-subtitle">{{ form.id ? $t("common.edit") : $t("app.totp.add") }}</span>
        <button type="button" style="width: auto; padding: 0 12px" @click="save">{{ $t("common.save") }}</button>
      </div>
      <div class="ap-subbody">
        <label class="ap-field"><span>{{ $t("app.totp.issuer") }}</span><input v-model="form.issuer" class="ap-input" /></label>
        <label class="ap-field"><span>{{ $t("app.totp.account") }}</span><input v-model="form.account" class="ap-input" /></label>
        <label class="ap-field"><span>{{ $t("app.totp.secret") }}</span><input v-model="form.secret" class="ap-input" /></label>
        <label class="ap-field">
          <span>{{ $t("app.totp.algorithm") }}</span>
          <select v-model.number="form.algorithm" class="ap-select">
            <option :value="1">SHA1</option>
            <option :value="2">SHA256</option>
            <option :value="3">SHA512</option>
          </select>
        </label>
        <label class="ap-field">
          <span>{{ $t("app.totp.digits") }}</span>
          <select v-model.number="form.digits" class="ap-select">
            <option :value="6">6</option>
            <option :value="8">8</option>
          </select>
        </label>
        <label class="ap-field"><span>{{ $t("app.totp.period") }}</span><input v-model.number="form.period" class="ap-input" type="number" /></label>
      </div>
    </div>

    <div v-if="dialog === 'choice'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.totp.addChoice") }}</h3>
        <p class="ap-hint">{{ $t("app.scanUnsupported") }}</p>
        <div class="ap-dialog-actions" style="flex-wrap: wrap">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn" @click="openUri">{{ $t("app.totp.uri") }}</button>
          <button type="button" class="ap-btn primary" @click="openManual">{{ $t("app.totp.manual") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'uri'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.totp.uri") }}</h3>
        <label class="ap-field">
          <span>otpauth://</span>
          <textarea v-model="uriText" class="ap-textarea" />
        </label>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn primary" @click="addFromUri">{{ $t("app.add") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'delete'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.totp.deleteConfirm") }}</p>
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
  </div>
</template>
