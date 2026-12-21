<!--
 * 我的（移动端）：账户信息、同步配置、外观、关于与内置文档。
 * 同步配置 / 颜色模式 / 界面语言 / 检测更新在本页弹窗；
 * 关于 / 帮助 / 协议 / 隐私 / 官网在全屏内置窗口中打开，不跳出应用。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onMounted, reactive, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ServerAddressDialog from "@/views/common/ServerAddressDialog.vue";
import ScCard from "@/components/ScCard.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScChoiceDialog from "@/components/ScChoiceDialog.vue";
import ScPage from "@/components/ScPage.vue";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import {
  createChannel,
  getAppInfo,
  getConfig,
  mobileCanInstall,
  mobileDownloadApk,
  mobileInstallApk,
  mobileOpenInstallSettings,
  mobileUpdateCheck,
  mobileVerifyApk,
} from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { usePageToast, toastError } from "@/composables/useToast";
import { noteDebugTap } from "@/debug";
import { runtimeConfig } from "@/runtime";
import { HELP_URL, SITE_URL } from "@/links";
import { openMobilePage } from "@/mobileNav";
import { logout, session, switchServer } from "@/session";
import { applyPalette, paletteOptions, palettePreference } from "@/palettes";
import { preferences, updateConfig } from "@/preferences";
import { applyTheme, themePreference } from "@/theme";
import { errorCode, errorText } from "@/utils/format";
import { useBackHandler } from "@/composables/useBackHandler";

// 协议与隐私随应用打包（public/），帮助页只有线上地址。
const DOCS = {
  help: { titleKey: "common.action.help", src: HELP_URL },
  terms: { titleKey: "mine.link.terms", src: "/terms.html" },
  privacy: { titleKey: "mine.link.privacy", src: "/privacy.html" },
};

const THEME_ITEMS = [
  { key: "system", labelKey: "settings.language.followSystem" },
  { key: "light", labelKey: "settings.appearance.themeLight" },
  { key: "dark", labelKey: "settings.appearance.themeDark" },
];

// key 与后端 UiConfig.image_swipe 一致：默认上下，仅移动端图片查看器读取。
const IMAGE_SWIPE_ITEMS = [
  { key: "vertical", labelKey: "settings.viewer.imageSwipeVertical" },
  { key: "horizontal", labelKey: "settings.viewer.imageSwipeHorizontal" },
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
const imageSwipeOpen = ref(false);
const imageSwipeSaving = ref(false);
const imageSwipeError = ref("");
const updateOpen = ref(false);
const updateState = ref("idle");
const updateInfo = ref(null);
const updateProgress = ref(0);
const updateError = ref("");
const syncOpen = ref(false);
const syncSaving = ref(false);
const syncError = ref("");
const addressDialogOpen = ref(false);
const switchingHost = ref(false);
const hostError = ref("");

useBackHandler(doc, () => { doc.value = null; });

usePageToast({ themeError, paletteError, imageSwipeError, syncError, updateError, hostError, notice });

async function onServerSelected(host) {
  switchingHost.value = true;
  hostError.value = "";
  try {
    const { verifyWarning } = await switchServer(host);
    notice.value = verifyWarning ? t("server.address.switchVerifyFailed") : t("server.address.switchSuccess");
  } catch (e) {
    const code = errorCode(e);
    if (code === "serverMismatch" || code === "unauthorized") {
      // 换成了另一台服务端：回绑定页，预填新地址由用户输入 codes/pass。
      hostError.value = errorText(e);
      session.error = hostError.value;
      session.phase = "bind";
    } else {
      hostError.value = errorText(e);
      toastError(hostError.value);
    }
  } finally {
    switchingHost.value = false;
  }
}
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
const updateBusy = computed(
  () => ["checking", "downloading", "installing"].includes(updateState.value),
);
const themeLabel = computed(() => {
  const option = THEME_ITEMS.find((item) => item.key === themePreference.value);
  return t(option?.labelKey ?? "settings.language.followSystem");
});
const paletteLabel = computed(() => {
  const option = paletteOptions.find((item) => item.value === palettePreference.value);
  return t(option?.labelKey ?? "settings.appearance.accentColorChinaBlue");
});
const languageLabel = computed(() => {
  const option = localeOptions.find((item) => item.value === localePreference.value);
  return option ? (option.label ?? t(option.labelKey)) : t("settings.language.followSystem");
});
const imageSwipeLabel = computed(() => {
  const item = IMAGE_SWIPE_ITEMS.find((option) => option.key === preferences.imageSwipe);
  return t(item?.labelKey ?? "settings.viewer.imageSwipeVertical");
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

// 发布说明常以版本号开头（如 "v2.0.20 移动端升级测试包"），展示时去掉这段重复信息。
function stripVersionPrefix(notes, version) {
  let text = String(notes ?? "").trim();
  const v = String(version ?? "").trim();
  if (!v) return text;
  for (const prefix of [`v${v}`, v]) {
    if (!text.toLowerCase().startsWith(prefix.toLowerCase())) continue;
    const remainder = text.slice(prefix.length);
    const rest = remainder.trim();
    if (!rest || /^[\s:：,，。、\-—]/.test(remainder)) {
      text = rest.replace(/^[\s:：,，。、\-—]+/, "");
    }
    break;
  }
  return text;
}

const updateNotes = computed(() =>
  stripVersionPrefix(updateInfo.value?.notes, updateInfo.value?.version),
);
const updateMessage = computed(() => {
  const info = updateInfo.value;
  if (!info) return "";
  return updateNotes.value
    ? t("mine.update.available", { version: info.version, notes: updateNotes.value })
    : t("mine.update.availablePlain", { version: info.version });
});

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

// 应用内更新：检查 → 下载校验 → 调起系统安装器；官网入口保留作兜底。
function openSite() {
  updateOpen.value = false;
  doc.value = { titleKey: "about.link.site", src: SITE_URL };
}

function openUpdate() {
  updateError.value = "";
  updateOpen.value = true;
  checkUpdate();
}

async function checkUpdate() {
  if (updateBusy.value) {
    return;
  }
  updateError.value = "";
  updateInfo.value = null;
  updateProgress.value = 0;
  updateState.value = "checking";

  try {
    const info = await mobileUpdateCheck();
    updateInfo.value = info;
    updateState.value = info ? "available" : "idle";
    if (!info) {
      notice.value = t("settings.update.latest");
    }
  } catch (error) {
    updateState.value = "idle";
    updateError.value = errorText(error);
  }
}

async function installUpdate() {
  const info = updateInfo.value;
  if (!info || updateBusy.value) {
    return;
  }

  updateError.value = "";
  try {
    if (!(await mobileCanInstall())) {
      updateError.value = t("mine.update.permission");
      await mobileOpenInstallSettings();
      return;
    }

    updateState.value = "downloading";
    updateProgress.value = 0;
    const channel = createChannel();
    channel.onmessage = (event) => {
      if (event.event === "Progress" && event.total > 0) {
        updateProgress.value = Math.min(
          100,
          Math.round((event.downloaded * 100) / event.total),
        );
      } else if (event.event === "Finished") {
        updateProgress.value = 100;
      }
    };

    const path = await mobileDownloadApk({
      url: info.url,
      sha256: info.sha256,
      fileName: info.fileName,
      channel,
    });
    if (!(await mobileVerifyApk(path))) {
      updateError.value = t("mine.update.signatureMismatch");
      updateState.value = "available";
      return;
    }

    updateState.value = "installing";
    await mobileInstallApk(path);
    updateOpen.value = false;
    notice.value = t("mine.update.installStarted");
  } catch (error) {
    updateState.value = "available";
    updateError.value = errorText(error);
  }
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

// 图片查看器滑动方向：改响应式偏好立即生效，再持久化到系统配置；失败回滚。
function openImageSwipe() {
  imageSwipeError.value = "";
  imageSwipeOpen.value = true;
}

async function chooseImageSwipe(value) {
  if (imageSwipeSaving.value) {
    return;
  }
  if (value === preferences.imageSwipe) {
    imageSwipeOpen.value = false;
    return;
  }

  const previous = preferences.imageSwipe;
  imageSwipeError.value = "";
  preferences.imageSwipe = value;
  imageSwipeSaving.value = true;

  try {
    await updateConfig({ ui: { image_swipe: value } });
    imageSwipeOpen.value = false;
  } catch (error) {
    preferences.imageSwipe = previous;
    imageSwipeError.value = errorText(error);
  } finally {
    imageSwipeSaving.value = false;
  }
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
    notice.value = t(enabled ? "mine.debug.on" : "mine.debug.off");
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
  <ScPage :title="$t('menu.nav.mine')">
    <!-- 用户信息：原生风格的圆形头像 + 两行资料 -->
    <ScCard>
      <div class="profile">
        <span class="avatar">
          <ScIcon name="avatar" />
        </span>
        <div class="profile-text">
          <p class="name">{{ displayName || "—" }}</p>
          <p class="code">{{ userCodes || "—" }}</p>
        </div>
      </div>
    </ScCard>

    <!-- 终端信息 -->
    <section class="group">
      <h2 class="group-title">{{ $t("mine.group.terminal") }}</h2>
      <ScCard flush>
        <ScList :divided="false">
          <ScListItem :title="$t('mine.terminal.name')" :arrow="false">
            <template #trailing>{{ terminalName || "—" }}</template>
          </ScListItem>
          <ScListItem :title="$t('common.field.terminalCodes')" :arrow="false">
            <template #trailing>{{ terminalCodes || "—" }}</template>
          </ScListItem>
          <ScListItem :title="$t('bind.form.host')" :disabled="switchingHost" @click="addressDialogOpen = true">
            <template #trailing>{{ session.info?.host || "—" }}</template>
          </ScListItem>
        </ScList>
      </ScCard>
    </section>

    <!-- 同步参数 -->
    <section class="group">
      <h2 class="group-title">{{ $t("common.action.sync") }}</h2>
      <ScCard flush>
        <ScList :divided="false">
          <ScListItem :title="$t('sync.config.title')" @click="openSync" />
        </ScList>
      </ScCard>
    </section>

    <!-- 一般设置 -->
    <section class="group">
      <h2 class="group-title">{{ $t("common.option.general") }}</h2>
      <ScCard flush>
        <ScList :divided="false">
          <ScListItem :title="$t('settings.appearance.mode')" @click="openTheme">
            <template #trailing>{{ themeLabel }}</template>
          </ScListItem>
          <ScListItem :title="$t('settings.appearance.accentColor')" @click="openPalette">
            <template #trailing>{{ paletteLabel }}</template>
          </ScListItem>
          <ScListItem :title="$t('settings.language.language')" @click="languageOpen = true">
            <template #trailing>{{ languageLabel }}</template>
          </ScListItem>
          <ScListItem :title="$t('settings.viewer.imageSwipe')" @click="openImageSwipe">
            <template #trailing>{{ imageSwipeLabel }}</template>
          </ScListItem>
        </ScList>
      </ScCard>
    </section>

    <!-- 关于 -->
    <section class="group">
      <h2 class="group-title">{{ $t("menu.system.about") }}</h2>
      <ScCard flush>
        <ScList :divided="false">
          <ScListItem :title="$t('menu.system.about')" @click="openPage('about')" />
          <ScListItem :title="$t('common.action.help')" @click="openDoc('help')" />
          <ScListItem :title="$t('mine.link.terms')" @click="openDoc('terms')" />
          <ScListItem :title="$t('mine.link.privacy')" @click="openDoc('privacy')" />
          <ScListItem :title="$t('mine.update.check')" @click="openUpdate" />
          <ScListItem :title="$t('mine.base.version')" :arrow="false" @click="onVersionTap">
            <template #trailing>{{ version || "—" }}</template>
          </ScListItem>
        </ScList>
      </ScCard>
    </section>

    <!-- 开发分组：与桌面端一致，由应用模式配置控制，与调试模式独立 -->
    <section v-if="runtimeConfig.showDevMenu" class="group">
      <h2 class="group-title">{{ $t("menu.group.dev") }}</h2>
      <ScCard flush>
        <ScList :divided="false">
          <ScListItem :title="$t('menu.system.scGallery')" @click="openPage('scGallery')" />
        </ScList>
      </ScCard>
    </section>

    <ScButton type="primary" block class="logout" @click="handleLogout">
      {{ $t("layout.base.logout") }}
    </ScButton>

    <!-- 主题选择 -->
    <ScChoiceDialog v-model:open="themeOpen" :title="$t('settings.appearance.mode')" :items="THEME_ITEMS"
      :value="themePreference" @select="chooseTheme" />

    <!-- 颜色选择 -->
    <ScChoiceDialog v-model:open="paletteOpen" :title="$t('settings.appearance.accentColor')" :items="PALETTE_ITEMS"
      :value="palettePreference" @select="choosePalette" />

    <!-- 语言选择 -->
    <ScChoiceDialog v-model:open="languageOpen" :title="$t('settings.language.language')" :items="LANGUAGE_ITEMS"
      :value="localePreference" @select="chooseLanguage" />

    <!-- 图片查看器滑动切换方向 -->
    <ScChoiceDialog v-model:open="imageSwipeOpen" :title="$t('settings.viewer.imageSwipe')" :items="IMAGE_SWIPE_ITEMS"
      :value="preferences.imageSwipe" @select="chooseImageSwipe" />

    <!-- 更新检查：Android 直接下载 APK，其他平台保留官网入口 -->
    <ScDialog v-model:open="updateOpen" :title="$t('mine.update.check')">
      <p class="dialog-text">
        {{ $t("mine.update.hint", { version: version || "—" }) }}
      </p>
      <p v-if="updateState === 'checking'" class="dialog-text">
        {{ $t("mine.update.checking") }}
      </p>
      <p v-else-if="updateState === 'available' && updateInfo" class="dialog-text">
        {{ updateMessage }}
      </p>
      <p v-else-if="updateState === 'downloading'" class="dialog-text">
        {{ $t("settings.update.downloading", { percent: updateProgress }) }}
      </p>
      <p v-else-if="updateState === 'installing'" class="dialog-text">
        {{ $t("mine.update.installing") }}
      </p>
      <p v-if="updateError" class="dialog-error">{{ updateError }}</p>
      <template #actions>
        <ScButton :disabled="updateBusy" @click="updateOpen = false">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton @click="openSite">
          {{ $t("mine.link.site") }}
        </ScButton>
        <ScButton
          v-if="updateState === 'available' && updateInfo"
          type="primary"
          @click="installUpdate"
        >
          {{ $t("settings.update.downloadAndInstall") }}
        </ScButton>
        <ScButton v-else type="primary" :disabled="updateBusy" :loading="updateBusy" @click="checkUpdate">
          {{ updateState === "checking" ? $t("mine.update.checking") : $t("mine.update.check") }}
        </ScButton>
      </template>
    </ScDialog>

    <!-- 同步参数 -->
    <ScDialog :open="syncOpen" :title="$t('sync.config.title')" @close="syncOpen = false">
      <div class="sync-body">
        <section class="config-section">
          <h4 class="section-title">{{ $t("sync.config.sectionTransfer") }}</h4>
          <div class="config-row">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.sync.concurrency") }}</span>
              <span class="config-hint">{{ $t("settings.sync.concurrencyHint") }}</span>
            </div>
            <input v-model.number="syncForm.sync.concurrency" class="config-number" type="number" min="1"
              inputmode="numeric" :aria-label="$t('settings.sync.concurrency')" />
          </div>
          <div class="config-row">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.sync.chunkSize") }}</span>
              <span class="config-hint">{{ $t("settings.sync.chunkSizeHint") }}</span>
            </div>
            <input v-model.number="syncForm.sync.chunk_size_mb" class="config-number" type="number" min="1"
              inputmode="numeric" :aria-label="$t('settings.sync.chunkSize')" />
          </div>
          <div class="config-row">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.sync.wifiOnly") }}</span>
              <span class="config-hint">{{ $t("settings.sync.wifiOnlyHint") }}</span>
            </div>
            <ScSwitch v-model="syncForm.sync.wifi_only" :aria-label="$t('settings.sync.wifiOnly')" />
          </div>
        </section>

        <section class="config-section">
          <h4 class="section-title">{{ $t("sync.config.sectionBackup") }}</h4>
          <div class="config-row">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.backup.autoClean") }}</span>
            </div>
            <ScSwitch v-model="syncForm.backup.auto_clean" :aria-label="$t('settings.backup.autoClean')" />
          </div>
          <div class="config-row" :class="{ off: !syncForm.backup.auto_clean }">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.backup.retainDays") }}</span>
            </div>
            <span class="unit-field">
              <input v-model.number="syncForm.backup.retain_days" class="config-number" type="number" min="1" max="365"
                inputmode="numeric" :disabled="!syncForm.backup.auto_clean" />
              <span class="unit">{{ $t("sync.config.days") }}</span>
            </span>
          </div>
        </section>

        <section class="config-section">
          <h4 class="section-title">{{ $t("sync.config.sectionTrash") }}</h4>
          <div class="config-row">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.trash.autoClean") }}</span>
            </div>
            <ScSwitch v-model="syncForm.trash.auto_clean" :aria-label="$t('settings.trash.autoClean')" />
          </div>
          <div class="config-row" :class="{ off: !syncForm.trash.auto_clean }">
            <div class="row-main">
              <span class="config-label">{{ $t("settings.trash.retainDays") }}</span>
            </div>
            <span class="unit-field">
              <input v-model.number="syncForm.trash.retain_days" class="config-number" type="number" min="1" max="365"
                inputmode="numeric" :disabled="!syncForm.trash.auto_clean" />
              <span class="unit">{{ $t("sync.config.days") }}</span>
            </span>
          </div>
        </section>
      </div>
      <template #actions>
        <ScButton :disabled="syncSaving" @click="syncOpen = false">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="primary" :disabled="syncSaving" :loading="syncSaving" :aria-busy="syncSaving" @click="saveSync">
          {{ syncSaving ? $t("common.state.saving") : $t("common.action.save") }}
        </ScButton>
      </template>
    </ScDialog>

    <MobileDocViewer v-if="doc" :title="$t(doc.titleKey)" :src="doc.src" @close="doc = null" />
  </ScPage>

  <ServerAddressDialog v-model:open="addressDialogOpen" :host="session.info?.host || ''"
    @confirm="onServerSelected" />
</template>

<style scoped>
/* 用户资料：圆形头像 + 两行资料，对齐 Nas.Android 账号头图 */
.profile {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--sc-space-3);
}

.avatar {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  border-radius: 50%;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.profile-text {
  flex: 1;
  min-width: 0;
}

.name {
  text-align: center;
  font-size: var(--sc-font-lg);
  font-weight: 600;
  color: var(--sc-on-surface);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.code {
  text-align: center;
  margin-top: 2px;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-variant);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-2);
}

.group-title {
  padding: 0 var(--sc-space-1);
  font-size: var(--sc-font-xs);
  font-weight: 500;
  color: var(--sc-on-surface-hint);
}

/* ScListItem 的尾部值（终端名 / 主题语言 / 版本号）过长时省略，不挤压标题 */
.sc-list :deep(.sc-list-item__trailing) {
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logout {
  margin-top: var(--sc-space-2);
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
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface-variant);
}

.section-title {
  margin: 0;
  font-size: var(--sc-font-xs);
  font-weight: 600;
  color: var(--sc-on-surface-hint);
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
  font-size: var(--sc-font-md);
  color: var(--sc-on-surface);
}

.config-hint {
  font-size: var(--sc-font-xs);
  line-height: 1.4;
  color: var(--sc-on-surface-hint);
}

.config-number {
  flex: none;
  width: 72px;
  height: 34px;
  padding: 0 6px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  text-align: center;
}

.config-number:focus {
  border-color: var(--sc-primary);
  outline: none;
}

.unit-field {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.unit {
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface-hint);
}
</style>
