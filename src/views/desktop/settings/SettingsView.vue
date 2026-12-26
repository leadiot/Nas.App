/**
* 设置视图
*/
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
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
import {
  applyHighlight,
  applyPalette,
  highlightOptions,
  highlightPreference,
  isHighlightConflict,
  paletteOptions,
  palettePreference,
} from "@/palettes";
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
  { key: "ask", labelKey: "settings.window.closeActionAsk" },
  { key: "hide", labelKey: "common.action.hideToTray" },
  { key: "quit", labelKey: "settings.window.closeActionQuit" },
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
const highlightError = ref("");
const addressDialogOpen = ref(false);
const switchingHost = ref(false);

async function onServerSelected(host) {
  switchingHost.value = true;
  try {
    const { verifyWarning } = await switchServer(host);
    if (verifyWarning) {
      showToast(t("server.address.switchVerifyFailed"));
    } else {
      showToast(t("server.address.switchSuccess"));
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

// 主题色与强调色均即时生效：切换后立即保存，冲突时自动避让，失败时回滚到原配色
async function changePalette(event) {
  const value = event.target.value;
  const previousPalette = palettePreference.value;
  const previousHighlight = highlightPreference.value;
  paletteError.value = "";
  highlightError.value = "";
  const applied = applyPalette(value);
  const highlightChanged = applied.highlight !== previousHighlight;
  form.ui.palette = applied.palette;
  if (highlightChanged) form.ui.highlight = applied.highlight;

  try {
    await updateConfig(
      highlightChanged
        ? { ui: { palette: applied.palette, highlight: applied.highlight } }
        : { ui: { palette: applied.palette } },
    );
  } catch (e) {
    applyPalette(previousPalette, previousHighlight);
    form.ui.palette = previousPalette;
    if (highlightChanged) form.ui.highlight = previousHighlight;
    paletteError.value = errorText(e);
  }
}

async function changeHighlight(event) {
  const value = event.target.value;
  const previous = highlightPreference.value;
  if (value === previous) return;
  highlightError.value = "";
  const applied = applyHighlight(value);
  form.ui.highlight = applied;

  try {
    await updateConfig({ ui: { highlight: applied } });
  } catch (e) {
    applyHighlight(previous);
    form.ui.highlight = previous;
    highlightError.value = errorText(e);
  }
}

async function onCheckUpdate() {
  if (["checking", "downloading", "installing"].includes(updateState.status)) {
    return;
  }

  if (!isDesktop()) {
    showToast(t("settings.update.previewOnly"), "error");
    return;
  }

  if (!(await updateConfigured())) {
    showToast(t("settings.update.notConfigured"), "error");
    return;
  }

  // 检查与后续下载/安装统一交给全局对话框处理；这里只提示"已是最新"。
  const info = await checkUpdate({ silent: false });
  if (!info && updateState.status !== "error") {
    showToast(t("settings.update.latest"), "success");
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
    status.value = t("settings.base.saved");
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
  <ScPage :title="$t('menu.system.settings')" :description="$t('settings.base.description')">
    <div class="settings">
      <section class="settings-section">
        <h2 class="section-title">{{ $t("mine.group.terminal") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("mine.terminal.name") }}</span>
            </div>
            <div class="setting-control">
              <span class="setting-value">{{ session.info?.terminal_names || "—" }}</span>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("common.field.terminalCodes") }}</span>
            </div>
            <div class="setting-control">
              <span class="setting-value">{{ session.info?.terminal_codes || "—" }}</span>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("bind.form.host") }}</span>
            </div>
            <div class="setting-control setting-control--host">
              <span class="setting-value">{{ session.info?.host || "—" }}</span>
              <ScButton icon variant="text" :title="$t('server.address.changeHostAction')"
                :aria-label="$t('server.address.changeHostAction')" :disabled="switchingHost"
                @click="addressDialogOpen = true">
                <ScIcon name="edit" />
              </ScButton>
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("common.option.general") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.appearance.mode") }}</span>
              <span class="setting-desc">{{ $t("settings.appearance.hint") }}</span>
              <span v-if="themeError" class="setting-message error">{{ themeError }}</span>
            </div>
            <div class="setting-control">
              <ScSelect :model-value="themePreference" @change="changeTheme">
                <option value="system">{{ $t("settings.language.followSystem") }}</option>
                <option value="light">{{ $t("settings.appearance.themeLight") }}</option>
                <option value="dark">{{ $t("settings.appearance.themeDark") }}</option>
              </ScSelect>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.appearance.accentColor") }}</span>
              <span class="setting-desc">{{ $t("settings.appearance.accentColorHint") }}</span>
              <span v-if="paletteError" class="setting-message error">{{ paletteError }}</span>
            </div>
            <div class="setting-control">
              <ScSelect :model-value="palettePreference" @change="changePalette">
                <option v-for="option in paletteOptions" :key="option.value" :value="option.value">
                  {{ $t(option.labelKey) }}
                </option>
              </ScSelect>
            </div>
          </div>

          <!-- 强调色配置暂不显示：保留配色与自动避让逻辑，后续需要时恢复此设置行 -->
          <!--
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.appearance.highlightColor") }}</span>
              <span class="setting-desc">{{ $t("settings.appearance.highlightColorHint") }}</span>
              <span v-if="highlightError" class="setting-message error">{{ highlightError }}</span>
            </div>
            <div class="setting-control">
              <ScSelect :model-value="highlightPreference" @change="changeHighlight">
                <option
                  v-for="option in highlightOptions"
                  :key="option.value"
                  :value="option.value"
                  :disabled="isHighlightConflict(palettePreference, option.value)"
                >
                  {{ $t(option.labelKey) }}
                  <template v-if="isHighlightConflict(palettePreference, option.value)">
                    — {{ $t("settings.appearance.highlightColorConflict") }}
                  </template>
                </option>
              </ScSelect>
            </div>
          </div>
          -->

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.language.language") }}</span>
              <span class="setting-desc">{{ $t("settings.language.hint") }}</span>
            </div>
            <div class="setting-control">
              <ScSelect :model-value="localePreference" @change="changeLocale">
                <option v-for="option in localeOptions" :key="option.value" :value="option.value">
                  {{ option.label ?? $t(option.labelKey) }}
                </option>
              </ScSelect>
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("common.action.sync") }}</h2>
        <ScCard flush>
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.sync.concurrency") }}</span>
              <span class="setting-desc">{{ $t("settings.sync.concurrencyHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.sync.concurrency"
                class="input"
                type="number"
                min="1"
                :aria-label="$t('settings.sync.concurrency')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.sync.chunkSize") }}</span>
              <span class="setting-desc">{{ $t("settings.sync.chunkSizeHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.sync.chunk_size_mb"
                class="input"
                type="number"
                min="1"
                :aria-label="$t('settings.sync.chunkSize')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.backup.autoClean") }}</span>
              <span class="setting-desc">{{ $t("settings.backup.autoCleanHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.backup.auto_clean" :aria-label="$t('settings.backup.autoClean')" />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.backup.retainDays") }}</span>
              <span class="setting-desc">{{ $t("settings.backup.retainDaysHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.backup.retain_days"
                class="input"
                type="number"
                min="1"
                max="365"
                :disabled="!form.backup.auto_clean"
                :aria-label="$t('settings.backup.retainDays')"
              />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.trash.autoClean") }}</span>
              <span class="setting-desc">{{ $t("settings.trash.autoCleanHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.trash.auto_clean" :aria-label="$t('settings.trash.autoClean')" />
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.trash.retainDays") }}</span>
              <span class="setting-desc">{{ $t("settings.trash.retainDaysHint") }}</span>
            </div>
            <div class="setting-control">
              <input
                v-model.number="form.trash.retain_days"
                class="input"
                type="number"
                min="1"
                max="365"
                :disabled="!form.trash.auto_clean"
                :aria-label="$t('settings.trash.retainDays')"
              />
            </div>
          </div>
        </ScCard>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("common.option.system") }}</h2>
        <ScCard flush>
          <!-- 自动启动 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.general.autostart") }}</span>
              <span class="setting-desc">{{ $t("settings.general.autostartHint") }}</span>
              <span v-if="autostartError" class="setting-message error">{{ autostartError }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="autostart" :aria-label="$t('settings.general.autostart')" @change="toggleAutostart" />
            </div>
          </div>

          <!-- 记住窗口 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.window.remember") }}</span>
              <span class="setting-desc">{{ $t("settings.window.rememberHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSwitch v-model="form.ui.remember_window" :aria-label="$t('settings.window.remember')" />
            </div>
          </div>

          <!-- 关闭操作 -->
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.window.closeAction") }}</span>
              <span class="setting-desc">{{ $t("settings.window.closeActionHint") }}</span>
            </div>
            <div class="setting-control">
              <ScSegmented
                v-model="form.ui.close_action"
                :items="closeActionOptions"
                :aria-label="$t('settings.window.closeAction')"
              />
            </div>
          </div>

          <!-- 检测更新 -->
          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.update.section") }}</span>
              <span class="setting-desc">{{ $t("settings.update.hint") }}</span>
            </div>
            <div class="setting-control">
              <ScButton
                :disabled="['checking', 'downloading', 'installing'].includes(updateState.status)"
                :loading="updateState.status === 'checking'"
                :aria-busy="updateState.status === 'checking'"
                @click="onCheckUpdate"
              >
                {{ updateState.status === "checking" ? $t("settings.update.checking") : $t("settings.update.check") }}
              </ScButton>
              <ScButton v-if="hasUpdate" @click="openUpdateDialog">{{ $t("settings.update.openDialog") }}</ScButton>
            </div>
          </div>
        </ScCard>
      </section>

      <div class="settings-actions">
        <ScButton type="primary" :disabled="saving" :loading="saving" :aria-busy="saving" @click="save">
          {{ saving ? $t("common.state.saving") : $t("settings.base.saveButton") }}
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

.setting-control .sc-select {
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

  .setting-control .sc-select,
  .setting-control .input {
    width: 100%;
    min-width: 0;
  }

  .settings-actions {
    flex-wrap: wrap;
  }
}
</style>
