<!--
 * 我的（移动端）：账户信息、同步配置、外观、关于与内置文档。
 * 同步配置 / 颜色模式 / 界面语言 / 检测更新在本页弹窗；
 * 关于 / 帮助 / 协议 / 隐私 / 官网在全屏内置窗口中打开，不跳出应用。
 -->
<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import DialogShell from "@/components/DialogShell.vue";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import ChoiceDialog from "@/views/mobile/profiles/ChoiceDialog.vue";
import { getAppInfo, getConfig } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { usePageToast } from "@/composables/useToast";
import { HELP_URL, SITE_URL } from "@/links";
import { openMobilePage } from "@/mobileNav";
import { logout, session } from "@/session";
import { applyPalette, paletteOptions, palettePreference } from "@/palettes";
import { updateConfig } from "@/preferences";
import { applyTheme, themePreference } from "@/theme";
import { errorText } from "@/utils/format";
import { useBackHandler } from "@/composables/useBackHandler";

// 协议与隐私随应用打包（public/），帮助页只有线上地址。
const DOCS = {
  help: { titleKey: "mine.help", src: HELP_URL },
  terms: { titleKey: "mine.terms", src: "/terms.html" },
  privacy: { titleKey: "mine.privacy", src: "/privacy.html" },
};

const THEME_OPTIONS = [
  { value: "system", titleKey: "settings.followSystem" },
  { value: "light", titleKey: "settings.themeLight" },
  { value: "dark", titleKey: "settings.themeDark" },
];

const version = ref("");
const doc = ref(null);
const themeOpen = ref(false);
const themeSaving = ref(false);
const themeError = ref("");
const paletteOpen = ref(false);
const paletteSaving = ref(false);
const paletteError = ref("");
const languageOpen = ref(false);
const updateOpen = ref(false);
const syncOpen = ref(false);
const syncSaving = ref(false);
const syncError = ref("");

useBackHandler(themeOpen, () => { themeOpen.value = false; });
useBackHandler(paletteOpen, () => { paletteOpen.value = false; });
useBackHandler(languageOpen, () => { languageOpen.value = false; });
useBackHandler(syncOpen, () => { syncOpen.value = false; });
useBackHandler(doc, () => { doc.value = null; });

usePageToast({ themeError, paletteError, syncError });
const syncForm = reactive({
  concurrency: 4,
  chunk_size_mb: 4,
  wifi_only: true,
  backup_auto_clean: true,
  backup_retain_days: 30,
  trash_auto_clean: true,
  trash_retain_days: 30,
});

const displayName = computed(
  () => session.info?.user_names || session.info?.terminal_names || "",
);
const terminalName = computed(() => session.info?.terminal_names || "");
const terminalCodes = computed(() => session.info?.terminal_codes || "");
const userCodes = computed(() => session.info?.user_codes || "");
const themeLabel = computed(() => {
  const option = THEME_OPTIONS.find((item) => item.value === themePreference.value);
  return t(option?.titleKey ?? "settings.followSystem");
});
const paletteLabel = computed(() => {
  const option = paletteOptions.find((item) => item.value === palettePreference.value);
  return t(option?.labelKey ?? "settings.accentColorChinaBlue");
});
const languageLabel = computed(() => {
  const option = localeOptions.find((item) => item.value === localePreference.value);
  return option ? (option.label ?? t(option.labelKey)) : t("settings.followSystem");
});

// 三个选择弹窗只负责展示，label 在此按当前语言展开
const themeChoices = computed(() =>
  THEME_OPTIONS.map((option) => ({ value: option.value, label: t(option.titleKey) })),
);
const paletteChoices = computed(() =>
  paletteOptions.map((option) => ({ value: option.value, label: t(option.labelKey) })),
);
const languageChoices = computed(() =>
  localeOptions.map((option) => ({
    value: option.value,
    label: option.label ?? t(option.labelKey),
  })),
);

onMounted(loadInfo);

async function loadInfo() {
  try {
    const info = await getAppInfo();
    version.value = info?.version ? `v${info.version}` : "";
  } catch {
    version.value = "";
  }
}

function openPage(key) {
  openMobilePage(key);
}

function openDoc(key) {
  doc.value = DOCS[key];
}

// 移动端不支持应用内更新，引导到官网手动下载最新版
function openSite() {
  updateOpen.value = false;
  doc.value = { titleKey: "about.site", src: SITE_URL };
}

function openPalette() {
  paletteError.value = "";
  paletteOpen.value = true;
}

async function choosePalette(value) {
  if (paletteSaving.value) {
    return;
  }
  if (value === palettePreference.value) {
    paletteOpen.value = false;
    return;
  }

  const previous = palettePreference.value;
  paletteError.value = "";
  applyPalette(value);
  paletteSaving.value = true;

  try {
    await updateConfig({ ui: { palette: value } });
    paletteOpen.value = false;
  } catch (error) {
    applyPalette(previous);
    paletteError.value = errorText(error);
  } finally {
    paletteSaving.value = false;
  }
}

function openTheme() {
  themeError.value = "";
  themeOpen.value = true;
}

async function chooseTheme(value) {
  if (themeSaving.value) {
    return;
  }
  if (value === themePreference.value) {
    themeOpen.value = false;
    return;
  }

  const previous = themePreference.value;
  themeError.value = "";
  applyTheme(value);
  themeSaving.value = true;

  try {
    await updateConfig({ ui: { theme: value } });
    themeOpen.value = false;
  } catch (error) {
    applyTheme(previous);
    themeError.value = errorText(error);
  } finally {
    themeSaving.value = false;
  }
}

// 界面语言保存在本地（localStorage），切换后立即生效
function chooseLanguage(value) {
  setLocale(value);
  languageOpen.value = false;
}

// 同步参数：并发数与分片大小，先亮出弹窗再读取当前配置
async function openSync() {
  syncError.value = "";
  syncOpen.value = true;

  try {
    const config = await getConfig();
    syncForm.concurrency = config?.sync?.concurrency ?? 4;
    syncForm.chunk_size_mb = config?.sync?.chunk_size_mb ?? 4;
    syncForm.wifi_only = config?.sync?.wifi_only ?? true;
    syncForm.backup_auto_clean = config?.backup?.auto_clean ?? true;
    syncForm.backup_retain_days = config?.backup?.retain_days ?? 30;
    syncForm.trash_auto_clean = config?.trash?.auto_clean ?? true;
    syncForm.trash_retain_days = config?.trash?.retain_days ?? 30;
  } catch (error) {
    syncError.value = errorText(error);
  }
}

async function saveSync() {
  if (syncSaving.value) {
    return;
  }

  syncSaving.value = true;
  syncError.value = "";

  try {
    await updateConfig({
      sync: {
        concurrency: syncForm.concurrency,
        chunk_size_mb: syncForm.chunk_size_mb,
        wifi_only: syncForm.wifi_only,
      },
      backup: {
        auto_clean: syncForm.backup_auto_clean,
        retain_days: syncForm.backup_retain_days,
      },
      trash: {
        auto_clean: syncForm.trash_auto_clean,
        retain_days: syncForm.trash_retain_days,
      },
    });
    syncOpen.value = false;
  } catch (error) {
    syncError.value = errorText(error);
  } finally {
    syncSaving.value = false;
  }
}

async function handleLogout() {
  try {
    await logout();
  } catch {
    // 本地登出失败不阻塞界面切换
  }
}
</script>

<template>
  <div class="mobile-page mine">
    <section class="mobile-card profile">
      <span class="avatar">
        <AppIcon name="avatar" />
      </span>
      <div class="profile-text">
        <p class="name">{{ displayName || "—" }}</p>
        <p class="code">{{ userCodes || "—" }}</p>
      </div>
    </section>

    <section class="mobile-card">
      <div class="row">
        <span class="label">{{ $t("mine.terminalName") }}</span>
        <span class="value">{{ terminalName || "—" }}</span>
      </div>
      <div class="row">
        <span class="label">{{ $t("mine.terminalCodes") }}</span>
        <span class="value">{{ terminalCodes || "—" }}</span>
      </div>
      <div class="row">
        <span class="label">{{ $t("bind.host") }}</span>
        <span class="value">{{ session.info?.host || "—" }}</span>
      </div>
    </section>

    <section class="group">
      <h2 class="group-title">{{ $t("menu.group.sync") }}</h2>
      <div class="mobile-card">
        <button type="button" class="row action" @click="openSync">
          <span class="label">{{ $t("sync.config.title") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
      </div>
    </section>

    <section class="group">
      <h2 class="group-title">{{ $t("mine.group.general") }}</h2>
      <div class="mobile-card">
        <button type="button" class="row action" @click="openTheme">
          <span class="label">{{ $t("mine.appearance") }}</span>
          <span class="row-side">
            <span class="value">{{ themeLabel }}</span>
            <AppIcon class="chevron" name="chevron-right" />
          </span>
        </button>
        <button type="button" class="row action" @click="openPalette">
          <span class="label">{{ $t("settings.accentColor") }}</span>
          <span class="row-side">
            <span class="value">{{ paletteLabel }}</span>
            <AppIcon class="chevron" name="chevron-right" />
          </span>
        </button>
        <button type="button" class="row action" @click="languageOpen = true">
          <span class="label">{{ $t("settings.language") }}</span>
          <span class="row-side">
            <span class="value">{{ languageLabel }}</span>
            <AppIcon class="chevron" name="chevron-right" />
          </span>
        </button>
      </div>
    </section>

    <section class="group">
      <h2 class="group-title">{{ $t("menu.about") }}</h2>
      <div class="mobile-card">
        <button type="button" class="row action" @click="openPage('about')">
          <span class="label">{{ $t("menu.about") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('help')">
          <span class="label">{{ $t("mine.help") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('terms')">
          <span class="label">{{ $t("mine.terms") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('privacy')">
          <span class="label">{{ $t("mine.privacy") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="updateOpen = true">
          <span class="label">{{ $t("mine.checkUpdate") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <div class="row">
          <span class="label">{{ $t("mine.version") }}</span>
          <span class="value">{{ version || "—" }}</span>
        </div>
      </div>
    </section>

    <button type="button" class="btn btn-primary btn-block" @click="handleLogout">
      {{ $t("layout.logout") }}
    </button>

    <ChoiceDialog v-if="themeOpen" :title="$t('mine.appearance')" :options="themeChoices" :value="themePreference"
      @close="themeOpen = false" @select="chooseTheme" />

    <ChoiceDialog v-if="paletteOpen" :title="$t('settings.accentColor')" :options="paletteChoices"
      :value="palettePreference" @close="paletteOpen = false" @select="choosePalette" />

    <ChoiceDialog v-if="languageOpen" :title="$t('settings.language')" :options="languageChoices"
      :value="localePreference" @close="languageOpen = false" @select="chooseLanguage" />

    <DialogShell v-model:open="updateOpen" :title="$t('mine.checkUpdate')">
      <p class="dialog-text">
        {{ $t("mine.updateHint", { version: version || "—" }) }}
      </p>
      <template #actions>
        <button type="button" class="btn" @click="updateOpen = false">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-primary" @click="openSite">
          {{ $t("mine.openSite") }}
        </button>
      </template>
    </DialogShell>

    <div v-if="syncOpen" class="dialog-mask" @click.self="syncOpen = false">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("sync.config.title") }}</h3>
        <label class="config-field">
          <span class="config-label">{{ $t("settings.syncConcurrency") }}</span>
          <input v-model.number="syncForm.concurrency" class="dialog-input" type="number" min="1" />
          <span class="config-hint">{{ $t("settings.syncConcurrencyHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label">{{ $t("settings.chunkSize") }}</span>
          <input v-model.number="syncForm.chunk_size_mb" class="dialog-input" type="number" min="1" />
          <span class="config-hint">{{ $t("settings.chunkSizeHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label config-check">
            <input v-model="syncForm.wifi_only" type="checkbox" />
            {{ $t("settings.wifiOnly") }}
          </span>
          <span class="config-hint">{{ $t("settings.wifiOnlyHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label config-check">
            <input v-model="syncForm.backup_auto_clean" type="checkbox" />
            {{ $t("settings.backupAutoClean") }}
          </span>
          <span class="config-hint">{{ $t("settings.backupAutoCleanHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label">{{ $t("settings.backupRetainDays") }}</span>
          <input v-model.number="syncForm.backup_retain_days" class="dialog-input" type="number" min="1" max="365"
            :disabled="!syncForm.backup_auto_clean" />
          <span class="config-hint">{{ $t("settings.backupRetainDaysHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label config-check">
            <input v-model="syncForm.trash_auto_clean" type="checkbox" />
            {{ $t("settings.trashAutoClean") }}
          </span>
          <span class="config-hint">{{ $t("settings.trashAutoCleanHint") }}</span>
        </label>
        <label class="config-field">
          <span class="config-label">{{ $t("settings.trashRetainDays") }}</span>
          <input v-model.number="syncForm.trash_retain_days" class="dialog-input" type="number" min="1" max="365"
            :disabled="!syncForm.trash_auto_clean" />
          <span class="config-hint">{{ $t("settings.trashRetainDaysHint") }}</span>
        </label>
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="syncSaving" @click="syncOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-primary" :disabled="syncSaving" :loading="syncSaving" :aria-busy="syncSaving" @click="saveSync">
            {{ syncSaving ? $t("settings.saving") : $t("common.save") }}
          </button>
        </div>
      </div>
    </div>

    <MobileDocViewer v-if="doc" :title="$t(doc.titleKey)" :src="doc.src" @close="doc = null" />
  </div>
</template>

<style scoped>
.mine {
  display: flex;
  flex-direction: column;
  gap: 14px;
  width: 100%;
  max-width: 560px;
  margin: 0 auto;
  padding: 10px 12px 24px;
}

.profile {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 14px;
}

.avatar {
  flex: none;
  width: 48px;
  height: 48px;
  color: var(--brand);
}

.profile-text {
  flex: 1;
  min-width: 0;
}

.name {
  font-size: 16px;
  font-weight: 600;
  text-align: center;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.code {
  margin-top: 2px;
  font-size: 12px;
  color: var(--muted);
  text-align: center;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.group-title {
  padding: 0 4px;
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  width: 100%;
  padding: 13px 14px;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
}

.row+.row {
  border-top: 1px solid var(--border);
}

.row.action {
  font: inherit;
}

.row.action:active {
  background: var(--brand-soft);
}

.label {
  flex: none;
  font-size: 15px;
  font-weight: 500;
  color: var(--text);
}

.value {
  min-width: 0;
  font-size: 13px;
  color: var(--muted);
  word-break: break-all;
  text-align: right;
}

.row-side {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
}

.chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.config-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.config-field+.config-field {
  margin-top: 12px;
}

.config-label {
  font-size: 13px;
  color: var(--text);
}

.config-check {
  display: flex;
  align-items: center;
  gap: 8px;
}

.config-check input {
  width: 16px;
  height: 16px;
  accent-color: var(--accent);
}

.config-hint {
  font-size: 12px;
  line-height: 1.4;
  color: var(--muted);
}
</style>
