<!--
 * 我的（移动端）：账户信息、同步配置、外观、关于与内置文档。
 * 同步配置 / 颜色模式 / 界面语言在本页弹窗；检测更新走全局更新对话框（由 MobileLayout 挂载）；
 * 关于 / 帮助 / 协议 / 隐私在全屏内置窗口中打开，不跳出应用。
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
import { getAppInfo, getConfig } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { usePageToast, toastError, toastSuccess } from "@/composables/useToast";
import { useUpdate } from "@/composables/useUpdate";
import { noteDebugTap } from "@/debug";
import { runtimeConfig } from "@/runtime";
import { HELP_URL } from "@/links";
import { openMobilePage } from "@/mobileNav";
import { logout, session, switchServer } from "@/session";
import {
  applyHighlight,
  applyPalette,
  highlightOptions,
  highlightPreference,
  isHighlightConflict,
  paletteOptions,
  palettePreference,
} from "@/palettes";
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
const highlightOpen = ref(false);
const highlightSaving = ref(false);
const highlightError = ref("");
const languageOpen = ref(false);
const imageSwipeOpen = ref(false);
const imageSwipeSaving = ref(false);
const imageSwipeError = ref("");
// 更新状态与对话框由 useUpdate 全局单例维护，与桌面端同一套流程（对话框挂 MobileLayout）。
const {
  state: updateState,
  hasUpdate,
  check: checkUpdate,
  openDialog: openUpdateDialog,
} = useUpdate();
const syncOpen = ref(false);
const syncSaving = ref(false);
const syncError = ref("");
const addressDialogOpen = ref(false);
const switchingHost = ref(false);
const hostError = ref("");

useBackHandler(doc, () => { doc.value = null; });

usePageToast({ themeError, paletteError, highlightError, imageSwipeError, syncError, hostError, notice });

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
  () => ["checking", "downloading", "installing"].includes(updateState.status),
);
// 有新版本 / 下载中 / 待安装 / 下载失败待重试都亮起图标，失败后不再退回「看不出有更新」。
const showUpdateHint = computed(
  () => hasUpdate.value || updateState.status === "error",
);
const themeLabel = computed(() => {
  const option = THEME_ITEMS.find((item) => item.key === themePreference.value);
  return t(option?.labelKey ?? "settings.language.followSystem");
});
const paletteLabel = computed(() => {
  const option = paletteOptions.find((item) => item.value === palettePreference.value);
  return t(option?.labelKey ?? "settings.appearance.accentColorChinaBlue");
});
const highlightLabel = computed(() => {
  const option = highlightOptions.find((item) => item.value === highlightPreference.value);
  return t(option?.labelKey ?? "settings.appearance.highlightOrange");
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
const HIGHLIGHT_ITEMS = computed(() => highlightOptions.map((option) => ({
  key: option.value,
  labelKey: option.labelKey,
  disabled: isHighlightConflict(palettePreference.value, option.value),
})));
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

// 与桌面顶栏同口径：已有可用 / 进行中的更新时直接打开对话框（再次检测会丢掉已下载的包），
// 否则重新检测；无新版本时 toast 提示，检测失败由对话框展示错误。
async function openUpdate() {
  if (["available", "downloading", "downloaded", "installing"].includes(updateState.status)) {
    openUpdateDialog();
    return;
  }
  if (updateState.status === "checking") return;

  const info = await checkUpdate({ silent: false });
  if (!info && updateState.status !== "error") {
    toastSuccess(t("settings.update.latest"));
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

  const previousPalette = palettePreference.value;
  const previousHighlight = highlightPreference.value;
  paletteError.value = "";
  highlightError.value = "";
  const applied = applyPalette(value);
  const highlightChanged = applied.highlight !== previousHighlight;
  paletteSaving.value = true;

  try {
    await updateConfig(
      highlightChanged
        ? { ui: { palette: applied.palette, highlight: applied.highlight } }
        : { ui: { palette: applied.palette } },
    );
    paletteOpen.value = false;
  } catch (error) {
    applyPalette(previousPalette, previousHighlight);
    paletteError.value = errorText(error);
  } finally {
    paletteSaving.value = false;
  }
}

function openHighlight() {
  highlightError.value = "";
  highlightOpen.value = true;
}

async function chooseHighlight(value) {
  if (highlightSaving.value) {
    return;
  }
  if (value === highlightPreference.value) {
    highlightOpen.value = false;
    return;
  }

  const previous = highlightPreference.value;
  highlightError.value = "";
  const applied = applyHighlight(value);
  highlightSaving.value = true;

  try {
    await updateConfig({ ui: { highlight: applied } });
    highlightOpen.value = false;
  } catch (error) {
    applyHighlight(previous);
    highlightError.value = errorText(error);
  } finally {
    highlightSaving.value = false;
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
          <ScIcon name="person" />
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
          <!-- 强调色配置暂不显示：保留配色与自动避让逻辑，后续需要时恢复此项 -->
          <!--
          <ScListItem :title="$t('settings.appearance.highlightColor')" @click="openHighlight">
            <template #trailing>{{ highlightLabel }}</template>
          </ScListItem>
          -->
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
          <ScListItem
            :title="$t('mine.update.check')"
            :arrow="!updateBusy"
            @click="openUpdate"
          >
            <!-- 有新版本、待安装或下载失败待重试时右侧亮出信息图标 -->
            <template v-if="showUpdateHint" #trailing>
              <span class="update-hint">
                <ScIcon name="info" :size="18" color="var(--sc-primary)" />
              </span>
            </template>
          </ScListItem>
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
    <!-- 强调色选择弹层暂不显示，与上方设置项一同恢复 -->
    <!--
    <ScChoiceDialog v-model:open="highlightOpen" :title="$t('settings.appearance.highlightColor')"
      :items="HIGHLIGHT_ITEMS" :value="highlightPreference" @select="chooseHighlight" />
    -->

    <!-- 语言选择 -->
    <ScChoiceDialog v-model:open="languageOpen" :title="$t('settings.language.language')" :items="LANGUAGE_ITEMS"
      :value="localePreference" @select="chooseLanguage" />

    <!-- 图片查看器滑动切换方向 -->
    <ScChoiceDialog v-model:open="imageSwipeOpen" :title="$t('settings.viewer.imageSwipe')" :items="IMAGE_SWIPE_ITEMS"
      :value="preferences.imageSwipe" @select="chooseImageSwipe" />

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

/* 更新提示图标：inline-flex 抵消 svg 基线对齐带来的上下偏移，视觉上与行标题居中 */
.update-hint {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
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
