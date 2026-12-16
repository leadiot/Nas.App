<!--
 * 我的（移动端）：账户信息、同步配置、外观、关于与内置文档。
 * 同步配置 / 颜色模式 / 界面语言 / 检测更新在本页弹窗；
 * 关于 / 帮助 / 协议 / 隐私 / 官网在全屏内置窗口中打开，不跳出应用。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onMounted, reactive, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScChoiceDialog from "@/components/ScChoiceDialog.vue";
import ScPage from "@/components/ScPage.vue";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import { getAppInfo, getConfig } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { usePageToast, toastError } from "@/composables/useToast";
import { noteDebugTap } from "@/debug";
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

const THEME_ITEMS = [
  { key: "system", labelKey: "settings.followSystem" },
  { key: "light", labelKey: "settings.themeLight" },
  { key: "dark", labelKey: "settings.themeDark" },
];

const version = ref("");
const notice = ref("");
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

useBackHandler(doc, () => { doc.value = null; });

usePageToast({ themeError, paletteError, syncError, notice });
const syncForm = reactive({
  sync: { concurrency: 4, chunk_size_mb: 4, wifi_only: true },
  backup: { auto_clean: true, retain_days: 30 },
  trash: { auto_clean: true, retain_days: 30 },
});

const displayName = computed(
  () => session.info?.user_names || session.info?.terminal_names || "",
);
const terminalName = computed(() => session.info?.terminal_names || "");
const terminalCodes = computed(() => session.info?.terminal_codes || "");
const userCodes = computed(() => session.info?.user_codes || "");
const themeLabel = computed(() => {
  const option = THEME_ITEMS.find((item) => item.key === themePreference.value);
  return t(option?.labelKey ?? "settings.followSystem");
});
const paletteLabel = computed(() => {
  const option = paletteOptions.find((item) => item.value === palettePreference.value);
  return t(option?.labelKey ?? "settings.accentColorChinaBlue");
});
const languageLabel = computed(() => {
  const option = localeOptions.find((item) => item.value === localePreference.value);
  return option ? (option.label ?? t(option.labelKey)) : t("settings.followSystem");
});

// 单选弹层的 items 用标准契约 { key, labelKey | label }，文案由 ScChoiceDialog 内 $t 展开
const PALETTE_ITEMS = paletteOptions.map((option) => ({
  key: option.value,
  labelKey: option.labelKey,
}));
const LANGUAGE_ITEMS = localeOptions.map((option) => ({
  key: option.value,
  labelKey: option.labelKey,
  label: option.label,
}));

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
    Object.assign(syncForm.sync, config?.sync);
    Object.assign(syncForm.backup, config?.backup);
    Object.assign(syncForm.trash, config?.trash);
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
      sync: { ...syncForm.sync },
      backup: { ...syncForm.backup },
      trash: { ...syncForm.trash },
    });
    syncOpen.value = false;
  } catch (error) {
    syncError.value = errorText(error);
  } finally {
    syncSaving.value = false;
  }
}

// 版本号连点 5 次切换调试模式：开启后后端日志级别变为 DEBUG
async function onVersionTap() {
  try {
    const enabled = await noteDebugTap();
    if (enabled === null) {
      return;
    }
    notice.value = t(enabled ? "mine.debugOn" : "mine.debugOff");
  } catch (error) {
    toastError(errorText(error));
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
  <ScPage :title="$t('mobile.nav.mine')">
      <!-- 用户信息 -->
      <section class="mobile-card profile">
        <span class="avatar">
          <ScIcon name="avatar" />
        </span>
        <div class="profile-text">
          <p class="name">{{ displayName || "—" }}</p>
          <p class="code">{{ userCodes || "—" }}</p>
        </div>
      </section>

      <!-- 终端信息 -->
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

      <!-- 同步参数 -->
      <section class="group">
        <h2 class="group-title">{{ $t("menu.group.sync") }}</h2>
        <div class="mobile-card">
          <button type="button" class="row action" @click="openSync">
            <span class="label">{{ $t("sync.config.title") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
        </div>
      </section>

      <!-- 一般设置 -->
      <section class="group">
        <h2 class="group-title">{{ $t("mine.group.general") }}</h2>
        <div class="mobile-card">
          <button type="button" class="row action" @click="openTheme">
            <span class="label">{{ $t("mine.appearance") }}</span>
            <span class="row-side">
              <span class="value">{{ themeLabel }}</span>
              <ScIcon class="chevron" name="chevron-right" />
            </span>
          </button>
          <button type="button" class="row action" @click="openPalette">
            <span class="label">{{ $t("settings.accentColor") }}</span>
            <span class="row-side">
              <span class="value">{{ paletteLabel }}</span>
              <ScIcon class="chevron" name="chevron-right" />
            </span>
          </button>
          <button type="button" class="row action" @click="languageOpen = true">
            <span class="label">{{ $t("settings.language") }}</span>
            <span class="row-side">
              <span class="value">{{ languageLabel }}</span>
              <ScIcon class="chevron" name="chevron-right" />
            </span>
          </button>
        </div>
      </section>

      <!-- 关于 -->
      <section class="group">
        <h2 class="group-title">{{ $t("menu.about") }}</h2>
        <div class="mobile-card">
          <button type="button" class="row action" @click="openPage('scGallery')">
            <span class="label">{{ $t("menu.scGallery") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <button type="button" class="row action" @click="openPage('about')">
            <span class="label">{{ $t("menu.about") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <button type="button" class="row action" @click="openDoc('help')">
            <span class="label">{{ $t("mine.help") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <button type="button" class="row action" @click="openDoc('terms')">
            <span class="label">{{ $t("mine.terms") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <button type="button" class="row action" @click="openDoc('privacy')">
            <span class="label">{{ $t("mine.privacy") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <button type="button" class="row action" @click="updateOpen = true">
            <span class="label">{{ $t("mine.checkUpdate") }}</span>
            <ScIcon class="chevron" name="chevron-right" />
          </button>
          <div class="row" @click="onVersionTap">
            <span class="label">{{ $t("mine.version") }}</span>
            <span class="value">{{ version || "—" }}</span>
          </div>
        </div>
      </section>

      <ScButton type="primary" block @click="handleLogout">
        {{ $t("layout.logout") }}
      </ScButton>

      <!-- 主题选择 -->
      <ScChoiceDialog v-model:open="themeOpen" :title="$t('mine.appearance')" :items="THEME_ITEMS"
        :value="themePreference" @select="chooseTheme" />

      <!-- 颜色选择 -->
      <ScChoiceDialog v-model:open="paletteOpen" :title="$t('settings.accentColor')" :items="PALETTE_ITEMS"
        :value="palettePreference" @select="choosePalette" />
      
      <!-- 语言选择 -->
      <ScChoiceDialog v-model:open="languageOpen" :title="$t('settings.language')" :items="LANGUAGE_ITEMS"
        :value="localePreference" @select="chooseLanguage" />

      <!-- 更新检查 -->
      <ScDialog v-model:open="updateOpen" :title="$t('mine.checkUpdate')">
        <p class="dialog-text">
          {{ $t("mine.updateHint", { version: version || "—" }) }}
        </p>
        <template #actions>
          <ScButton @click="updateOpen = false">
            {{ $t("common.cancel") }}
          </ScButton>
          <ScButton type="primary" @click="openSite">
            {{ $t("mine.openSite") }}
          </ScButton>
        </template>
      </ScDialog>

      <!-- 同步参数 -->
      <ScDialog :open="syncOpen" :title='$t("sync.config.title")' @close="syncOpen = false">
        <div class="sync-body">
          <section class="config-section">
            <h4 class="section-title">{{ $t("sync.config.section.transfer") }}</h4>
            <div class="config-row">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.syncConcurrency") }}</span>
                <span class="config-hint">{{ $t("settings.syncConcurrencyHint") }}</span>
              </div>
              <input v-model.number="syncForm.sync.concurrency" class="config-number"
                type="number" min="1" inputmode="numeric"
                :aria-label="$t('settings.syncConcurrency')" />
            </div>
            <div class="config-row">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.chunkSize") }}</span>
                <span class="config-hint">{{ $t("settings.chunkSizeHint") }}</span>
              </div>
              <input v-model.number="syncForm.sync.chunk_size_mb" class="config-number"
                type="number" min="1" inputmode="numeric"
                :aria-label="$t('settings.chunkSize')" />
            </div>
            <div class="config-row">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.wifiOnly") }}</span>
                <span class="config-hint">{{ $t("settings.wifiOnlyHint") }}</span>
              </div>
              <ScSwitch v-model="syncForm.sync.wifi_only" :aria-label="$t('settings.wifiOnly')" />
            </div>
          </section>

          <section class="config-section">
            <h4 class="section-title">{{ $t("sync.config.section.backup") }}</h4>
            <div class="config-row">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.backupAutoClean") }}</span>
              </div>
              <ScSwitch v-model="syncForm.backup.auto_clean" :aria-label="$t('settings.backupAutoClean')" />
            </div>
            <div class="config-row" :class="{ off: !syncForm.backup.auto_clean }">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.backupRetainDays") }}</span>
              </div>
              <span class="unit-field">
                <input v-model.number="syncForm.backup.retain_days" class="config-number"
                  type="number" min="1" max="365" inputmode="numeric"
                  :disabled="!syncForm.backup.auto_clean" />
                <span class="unit">{{ $t("sync.config.days") }}</span>
              </span>
            </div>
          </section>

          <section class="config-section">
            <h4 class="section-title">{{ $t("sync.config.section.trash") }}</h4>
            <div class="config-row">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.trashAutoClean") }}</span>
              </div>
              <ScSwitch v-model="syncForm.trash.auto_clean" :aria-label="$t('settings.trashAutoClean')" />
            </div>
            <div class="config-row" :class="{ off: !syncForm.trash.auto_clean }">
              <div class="row-main">
                <span class="config-label">{{ $t("settings.trashRetainDays") }}</span>
              </div>
              <span class="unit-field">
                <input v-model.number="syncForm.trash.retain_days" class="config-number"
                  type="number" min="1" max="365" inputmode="numeric"
                  :disabled="!syncForm.trash.auto_clean" />
                <span class="unit">{{ $t("sync.config.days") }}</span>
              </span>
            </div>
          </section>
        </div>
        <template #actions>
          <ScButton :disabled="syncSaving" @click="syncOpen = false">
            {{ $t("common.cancel") }}
          </ScButton>
          <ScButton type="primary" :disabled="syncSaving" :loading="syncSaving"
            :aria-busy="syncSaving" @click="saveSync">
            {{ syncSaving ? $t("settings.saving") : $t("common.save") }}
          </ScButton>
        </template>
      </ScDialog>

      <MobileDocViewer v-if="doc" :title="$t(doc.titleKey)" :src="doc.src" @close="doc = null" />
  </ScPage>
</template>

<style scoped>
.profile {
  display: flex;
  flex-direction: column;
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

.sync-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow-y: auto;
  margin: 0 -4px;
  padding: 4px;
}

.config-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel-alt);
}

.section-title {
  margin: 0;
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}

.config-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.config-row.off {
  opacity: 0.55;
}

.row-main {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.config-label {
  font-size: 14px;
  color: var(--text);
}

.config-hint {
  font-size: 12px;
  line-height: 1.4;
  color: var(--muted);
}

.config-number {
  flex: none;
  width: 72px;
  height: 34px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
  text-align: center;
}

.config-number:focus {
  border-color: var(--accent);
  outline: none;
}

.unit-field {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.unit {
  font-size: 13px;
  color: var(--muted);
}

</style>
