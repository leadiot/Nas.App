/**
* 设置视图
*/
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import ScIcon from "@/components/ScIcon.vue";
import ServerAddressDialog from "@/views/common/ServerAddressDialog.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import { onMounted, reactive, ref } from "vue";
import ScPage from "@/components/ScPage.vue";
import { getConfig, saveConfig, autostartGet, autostartSet } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { isMobile } from "@/platform";
import { errorCode, errorText } from "@/utils/format";
import { applyPalette, paletteOptions, palettePreference } from "@/palettes";
import { loadPreferences, updateConfig } from "@/preferences";
import { applyTheme, themePreference } from "@/theme";
import { showToast } from "@/composables/useToast";
import { isDesktop, updateConfigured } from "@/update";
import { useUpdate } from "@/composables/useUpdate";
import { session, switchServer } from "@/session";

const form = reactive({
  sync: { concurrency: 4, chunk_size_mb: 4 },
  backup: { auto_clean: true, retain_days: 30 },
  trash: { auto_clean: true, retain_days: 30 },
  ui: {
    theme: "system",
    palette: "china",
    remember_window: true,
    context_menu: false,
    close_action: "ask",
  },
});

// 关闭行为的三个选项，key 与后端 UiConfig.close_action 一致。
const closeActionOptions = [
  { key: "ask", labelKey: "settings.closeActionAsk" },
  { key: "hide", labelKey: "settings.closeActionHide" },
  { key: "quit", labelKey: "settings.closeActionQuit" },
];

// 移动端没有窗口与开机自启概念，相关设置项直接隐藏
const mobile = isMobile();

const status = ref("");
const failed = ref(false);
const saving = ref(false);
const autostart = ref(false);
const autostartError = ref("");
const themeError = ref("");
const paletteError = ref("");
const addressDialogOpen = ref(false);
const switchingHost = ref(false);

async function onServerSelected(host) {
  switchingHost.value = true;
  try {
    const { verifyWarning } = await switchServer(host);
    if (verifyWarning) {
      showToast(t("server.switchVerifyFailed"));
    } else {
      showToast(t("server.switchSuccess"));
    }
  } catch (e) {
    const code = errorCode(e);
    if (code === "serverMismatch" || code === "unauthorized") {
      // 换成了另一台服务端：回绑定页，预填新地址由用户输入 codes/pass。
      session.error = errorText(e);
      session.phase = "bind";
    } else {
      showToast(errorText(e), "error");
    }
  } finally {
    switchingHost.value = false;
  }
}

const {
  check: checkUpdate,
  state: updateState,
  hasUpdate,
  openDialog: openUpdateDialog,
} = useUpdate();

onMounted(async () => {
  try {
    const config = await getConfig();
    Object.assign(form.sync, config.sync);
    Object.assign(form.backup, config.backup);
    Object.assign(form.trash, config.trash);
    Object.assign(form.ui, config.ui);
  } catch (e) {
    status.value = errorText(e);
    failed.value = true;
  }

  try {
    autostart.value = await autostartGet();
  } catch (e) {
    autostartError.value = errorText(e);
  }
});

async function toggleAutostart() {
  autostartError.value = "";

  try {
    await autostartSet(autostart.value);
  } catch (e) {
    autostart.value = !autostart.value;
    autostartError.value = errorText(e);
  }
}

function changeLocale(event) {
  setLocale(event.target.value);
}

// 颜色模式即时生效并单独保存，避免整页设置未保存时主题回退
async function changeTheme(event) {
  const value = event.target.value;
  const previous = themePreference.value;
  themeError.value = "";
  applyTheme(value);
  form.ui.theme = value;

  try {
    await updateConfig({ ui: { theme: value } });
  } catch (e) {
    applyTheme(previous);
    form.ui.theme = previous;
    themeError.value = errorText(e);
  }
}

// 界面主题同样即时生效：切换后立即保存，失败时回滚到原色板
async function changePalette(event) {
  const value = event.target.value;
  const previous = palettePreference.value;
  paletteError.value = "";
  applyPalette(value);
  form.ui.palette = value;

  try {
    await updateConfig({ ui: { palette: value } });
  } catch (e) {
    applyPalette(previous);
    form.ui.palette = previous;
    paletteError.value = errorText(e);
  }
}

async function onCheckUpdate() {
  if (["checking", "downloading", "installing"].includes(updateState.status)) {
    return;
  }

  if (!isDesktop()) {
    showToast(t("settings.updatePreviewOnly"), "error");
    return;
  }

  if (!(await updateConfigured())) {
    showToast(t("settings.updateNotConfigured"), "error");
    return;
  }

  // 检查与后续下载/安装统一交给全局对话框处理；这里只提示"已是最新"。
  const info = await checkUpdate({ silent: false });
  if (!info && updateState.status !== "error") {
    showToast(t("settings.updateLatest"), "success");
  }
}

async function save() {
  saving.value = true;
  status.value = "";

  try {
    await saveConfig({
      sync: { ...form.sync },
      backup: { ...form.backup },
      trash: { ...form.trash },
      ui: { ...form.ui, theme: themePreference.value, palette: palettePreference.value },
    });
    await loadPreferences();
    status.value = t("settings.saved");
    failed.value = false;
  } catch (e) {
    status.value = errorText(e);
    failed.value = true;
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <ScPage :title="$t('settings.title')" :description="$t('settings.description')">
    <div class="settings">
      <section class="settings-section">
        <h2 class="section-title">{{ $t("mine.group.terminal") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("mine.terminalName") }}</span>
            </div>
            <div class="setting-control">
              <span class="setting-value">{{ session.info?.terminal_names || "—" }}</span>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("mine.terminalCodes") }}</span>
            </div>
            <div class="setting-control">
              <span class="setting-value">{{ session.info?.terminal_codes || "—" }}</span>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("bind.host") }}</span>
            </div>
            <div class="setting-control setting-control--host">
              <span class="setting-value">{{ session.info?.host || "—" }}</span>
              <ScButton icon variant="text" :title="$t('server.changeHostAction')"
                :aria-label="$t('server.changeHostAction')" :disabled="switchingHost"
                @click="addressDialogOpen = true">
                <ScIcon name="edit" />
              </ScButton>
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.general") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.appearance") }}</span>
              <span class="setting-desc">{{ $t("settings.appearanceHint") }}</span>
              <span v-if="themeError" class="setting-message error">{{ themeError }}</span>
            </div>
            <div class="setting-control">
              <select class="select" :value="themePreference" @change="changeTheme">
                <option value="system">{{ $t("settings.followSystem") }}</option>
                <option value="light">{{ $t("settings.themeLight") }}</option>
                <option value="dark">{{ $t("settings.themeDark") }}</option>
              </select>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.accentColor") }}</span>
              <span class="setting-desc">{{ $t("settings.accentColorHint") }}</span>
              <span v-if="paletteError" class="setting-message error">{{ paletteError }}</span>
            </div>
            <div class="setting-control">
              <select class="select" :value="palettePreference" @change="changePalette">
                <option v-for="option in paletteOptions" :key="option.value" :value="option.value">
                  {{ $t(option.labelKey) }}
                </option>
              </select>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.language") }}</span>
              <span class="setting-desc">{{ $t("settings.languageHint") }}</span>
            </div>
            <div class="setting-control">
              <select class="select" :value="localePreference" @change="changeLocale">
                <option v-for="option in localeOptions" :key="option.value" :value="option.value">
                  {{ option.label ?? $t(option.labelKey) }}
                </option>
              </select>
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.sync") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.syncConcurrency") }}</span>
              <span class="setting-desc">{{ $t("settings.syncConcurrencyHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.sync.concurrency"
                class="input"
                type="number"
                min="1"
                :aria-label="$t('settings.syncConcurrency')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.chunkSize") }}</span>
              <span class="setting-desc">{{ $t("settings.chunkSizeHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.sync.chunk_size_mb"
                class="input"
                type="number"
                min="1"
                :aria-label="$t('settings.chunkSize')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.backupAutoClean") }}</span>
              <span class="setting-desc">{{ $t("settings.backupAutoCleanHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.backup.auto_clean" :aria-label="$t('settings.backupAutoClean')" />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.backupRetainDays") }}</span>
              <span class="setting-desc">{{ $t("settings.backupRetainDaysHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.backup.retain_days"
                class="input"
                type="number"
                min="1"
                max="365"
                :disabled="!form.backup.auto_clean"
                :aria-label="$t('settings.backupRetainDays')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.trashAutoClean") }}</span>
              <span class="setting-desc">{{ $t("settings.trashAutoCleanHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.trash.auto_clean" :aria-label="$t('settings.trashAutoClean')" />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.trashRetainDays") }}</span>
              <span class="setting-desc">{{ $t("settings.trashRetainDaysHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.trash.retain_days"
                class="input"
                type="number"
                min="1"
                max="365"
                :disabled="!form.trash.auto_clean"
                :aria-label="$t('settings.trashRetainDays')"
              />
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.system") }}</h2>
        <ScCard flush>
          <!-- 自动启动 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.autostart") }}</span>
              <span class="setting-desc">{{ $t("settings.autostartHint") }}</span>
              <span v-if="autostartError" class="setting-message error">{{ autostartError }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="autostart" :aria-label="$t('settings.autostart')" @change="toggleAutostart" />
            </div>
          </div>

          <!-- 记住窗口 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.rememberWindow") }}</span>
              <span class="setting-desc">{{ $t("settings.rememberWindowHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.ui.remember_window" :aria-label="$t('settings.rememberWindow')" />
            </div>
          </div>

          <!-- 关闭操作 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.closeAction") }}</span>
              <span class="setting-desc">{{ $t("settings.closeActionHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSegmented
                v-model="form.ui.close_action"
                :items="closeActionOptions"
                :aria-label="$t('settings.closeAction')"
              />
            </div>
          </div>

          <!-- 检测更新 -->
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.updateSection") }}</span>
              <span class="setting-desc">{{ $t("settings.updateHint") }}</span>
            </div>
            <div class="setting-control">
              <ScButton
                :disabled="['checking', 'downloading', 'installing'].includes(updateState.status)"
                :loading="updateState.status === 'checking'"
                :aria-busy="updateState.status === 'checking'"
                @click="onCheckUpdate"
              >
                {{ updateState.status === "checking" ? $t("settings.checkingUpdate") : $t("settings.checkUpdate") }}
              </ScButton>
              <ScButton v-if="hasUpdate" @click="openUpdateDialog">{{ $t("update.openDialog") }}</ScButton>
            </div>
          </div>
        </ScCard>
      </section>

      <div class="settings-actions">
        <ScButton type="primary" :disabled="saving" :loading="saving" :aria-busy="saving" @click="save">
          {{ saving ? $t("settings.saving") : $t("settings.saveButton") }}
        </ScButton>
        <span class="form-status" :class="{ error: failed }">{{ status }}</span>
      </div>
    </div>
  </ScPage>

  <ServerAddressDialog v-model:open="addressDialogOpen" :host="session.info?.host || ''"
    @confirm="onServerSelected" />
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 22px;
  width: 100%;
  max-width: 760px;
}

.settings-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.section-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 14px 18px;
}

.setting-row + .setting-row {
  border-top: 1px dashed var(--border);
}

.setting-text {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.setting-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
}

.setting-desc {
  font-size: 12px;
  line-height: 1.5;
  color: var(--text-soft);
}

.setting-message {
  font-size: 12px;
  line-height: 1.5;
  color: var(--text-soft);
}

.setting-message.error {
  color: var(--danger);
}

.setting-control {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}

.setting-control--host {
  min-width: 0;
  flex: 1;
}

.setting-control--host .setting-value {
  min-width: 0;
  overflow-wrap: anywhere;
}

.setting-control .select {
  min-width: 160px;
}

.setting-control .input {
  width: 120px;
}

.setting-value {
  font-size: 13px;
  color: var(--text-soft);
  overflow-wrap: anywhere;
}

.settings-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

/* 窄屏 / 移动端：说明与控件改为纵向排列，控件占满整行 */
@media (max-width: 640px) {
  .settings {
    gap: 18px;
  }

  .setting-row {
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
    padding: 12px 14px;
  }

  .setting-control {
    justify-content: flex-start;
    flex-wrap: wrap;
  }

  .setting-control .select,
  .setting-control .input {
    width: 100%;
    min-width: 0;
  }

  .settings-actions {
    flex-wrap: wrap;
  }
}
</style>
