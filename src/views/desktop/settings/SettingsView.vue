/**
* 设置视图
*/
<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { getConfig, saveConfig, autostartGet, autostartSet } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { isMobile } from "@/platform";
import { errorText } from "@/utils/format";
import { applyPalette, paletteOptions, palettePreference } from "@/palettes";
import { loadPreferences, updateConfig } from "@/preferences";
import { applyTheme, themePreference } from "@/theme";
import {
  checkForUpdate,
  installUpdate,
  isDesktop,
  progressPercent,
  updateConfigured,
} from "@/update";

const form = reactive({
  sync: { concurrency: 4, chunk_size_mb: 4 },
  backup: { auto_clean: true, retain_days: 30 },
  trash: { auto_clean: true, retain_days: 30 },
  ui: {
    theme: "system",
    palette: "china",
    remember_window: true,
    context_menu: false,
    browser_shortcuts: false,
    app_shortcuts: true,
  },
});

// 移动端没有窗口与开机自启概念，相关设置项直接隐藏
const mobile = isMobile();

const status = ref("");
const failed = ref(false);
const saving = ref(false);
const autostart = ref(false);
const autostartError = ref("");
const themeError = ref("");
const paletteError = ref("");

const updateState = ref("idle");
const updateMessage = ref("");
const updateFailed = ref(false);
const available = ref(null);
const updateProgress = ref(0);
let progressState = { downloaded: 0, total: 0 };

const updateBusy = computed(
  () => updateState.value === "checking" || updateState.value === "downloading",
);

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

async function checkUpdate() {
  if (updateBusy.value) {
    return;
  }

  if (!isDesktop()) {
    updateFailed.value = true;
    updateMessage.value = t("settings.updatePreviewOnly");
    return;
  }

  if (!(await updateConfigured())) {
    updateFailed.value = true;
    updateMessage.value = t("settings.updateNotConfigured");
    return;
  }

  updateState.value = "checking";
  updateFailed.value = false;
  updateMessage.value = "";
  available.value = null;

  try {
    const update = await checkForUpdate();
    if (!update) {
      updateState.value = "idle";
      updateMessage.value = t("settings.updateLatest");
      return;
    }

    available.value = update;
    updateState.value = "available";
    updateMessage.value = t("settings.updateAvailable", {
      version: update.version,
      current: update.currentVersion,
    });
  } catch (e) {
    updateState.value = "idle";
    updateFailed.value = true;
    updateMessage.value = errorText(e);
  }
}

async function installAvailable() {
  if (!available.value || updateBusy.value) {
    return;
  }

  updateState.value = "downloading";
  updateFailed.value = false;
  updateProgress.value = 0;
  progressState = { downloaded: 0, total: 0 };

  try {
    await installUpdate(available.value, (event) => {
      const percent = progressPercent(progressState, event);
      if (percent !== null) {
        updateProgress.value = percent;
      }
    });
    updateState.value = "idle";
    updateMessage.value = t("settings.updateRestarting");
  } catch (e) {
    updateState.value = "available";
    updateFailed.value = true;
    updateMessage.value = errorText(e);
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
  <PageShell :title="$t('settings.title')" :description="$t('settings.description')">
    <div class="settings">
      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.general") }}</h2>
        <div class="settings-card">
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

          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.rememberWindow") }}</span>
              <span class="setting-desc">{{ $t("settings.rememberWindowHint") }}</span>
            </div>
            <div class="setting-control">
              <label class="switch">
                <input
                  v-model="form.ui.remember_window"
                  type="checkbox"
                  :aria-label="$t('settings.rememberWindow')"
                />
                <span class="switch-track"></span>
              </label>
            </div>
          </div>
        </div>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.sync") }}</h2>
        <div class="settings-card">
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
              <label class="switch">
                <input
                  v-model="form.backup.auto_clean"
                  type="checkbox"
                  :aria-label="$t('settings.backupAutoClean')"
                />
                <span class="switch-track"></span>
              </label>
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
              <label class="switch">
                <input
                  v-model="form.trash.auto_clean"
                  type="checkbox"
                  :aria-label="$t('settings.trashAutoClean')"
                />
                <span class="switch-track"></span>
              </label>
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
        </div>
      </section>

      <section class="settings-section">
        <h2 class="section-title">{{ $t("settings.section.system") }}</h2>
        <div class="settings-card">
          <div v-if="!mobile" class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.autostart") }}</span>
              <span class="setting-desc">{{ $t("settings.autostartHint") }}</span>
              <span v-if="autostartError" class="setting-message error">{{ autostartError }}</span>
            </div>
            <div class="setting-control">
              <label class="switch">
                <input
                  v-model="autostart"
                  type="checkbox"
                  :aria-label="$t('settings.autostart')"
                  @change="toggleAutostart"
                />
                <span class="switch-track"></span>
              </label>
            </div>
          </div>

          <div class="setting-row">
            <div class="setting-text">
              <span class="setting-label">{{ $t("settings.updateSection") }}</span>
              <span class="setting-desc">{{ $t("settings.updateHint") }}</span>
              <span v-if="updateMessage" class="setting-message" :class="{ error: updateFailed }">
                {{ updateMessage }}
              </span>
            </div>
            <div class="setting-control">
              <button type="button" class="btn" :disabled="updateBusy" :loading="updateBusy" :aria-busy="updateBusy" @click="checkUpdate">
                {{ updateState === "checking" ? $t("settings.checkingUpdate") : $t("settings.checkUpdate") }}
              </button>
              <button v-if="available" type="button" class="btn btn-primary" :disabled="updateBusy" :loading="updateBusy" :aria-busy="updateBusy" @click="installAvailable">
                {{
                  updateState === "downloading"
                    ? $t("settings.updateDownloading", { percent: updateProgress })
                    : $t("settings.installUpdate")
                }}
              </button>
            </div>
          </div>
        </div>
      </section>

      <div class="settings-actions">
        <button type="button" class="btn btn-primary" :disabled="saving" :loading="saving" :aria-busy="saving" @click="save">
          {{ saving ? $t("settings.saving") : $t("settings.saveButton") }}
        </button>
        <span class="form-status" :class="{ error: failed }">{{ status }}</span>
      </div>
    </div>
  </PageShell>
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

.settings-card {
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--panel);
  overflow: hidden;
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

.setting-control .select {
  min-width: 160px;
}

.setting-control .input {
  width: 120px;
}

.settings-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.switch {
  position: relative;
  display: inline-flex;
  flex: 0 0 auto;
  width: 40px;
  height: 22px;
}

.switch input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.switch-track {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 999px;
  background: var(--border);
  transition: background-color 0.15s ease;
}

.switch-track::after {
  content: "";
  position: absolute;
  top: 3px;
  left: 3px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  transition: transform 0.15s ease;
}

.switch input:checked + .switch-track {
  background: var(--accent);
}

.switch input:checked + .switch-track::after {
  transform: translateX(18px);
}

.switch input:focus-visible + .switch-track {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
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
