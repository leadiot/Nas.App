/**
* 设置视图
*/
<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { getConfig, saveConfig, autostartGet, autostartSet } from "@/api";
import { localeOptions, localePreference, setLocale, t } from "@/i18n";
import { loadPreferences } from "@/preferences";
import {
  checkForUpdate,
  installUpdate,
  isDesktop,
  progressPercent,
  updateConfigured,
} from "@/update";

const form = reactive({
  server: { host: "", port: 8080, use_https: false },
  sync: { concurrency: 4, chunk_size_mb: 4 },
  ui: {
    theme: "system",
    remember_window: true,
    context_menu: false,
    browser_shortcuts: false,
    app_shortcuts: true,
  },
});

const status = ref("");
const failed = ref(false);
const saving = ref(false);
const autostart = ref(false);
const autostartError = ref("");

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
    Object.assign(form.server, config.server);
    Object.assign(form.sync, config.sync);
    Object.assign(form.ui, config.ui);
  } catch (e) {
    status.value = String(e);
    failed.value = true;
  }

  try {
    autostart.value = await autostartGet();
  } catch (e) {
    autostartError.value = String(e);
  }
});

async function toggleAutostart() {
  autostartError.value = "";

  try {
    await autostartSet(autostart.value);
  } catch (e) {
    autostart.value = !autostart.value;
    autostartError.value = String(e);
  }
}

function changeLocale(event) {
  setLocale(event.target.value);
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
    updateMessage.value = String(e);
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
    updateMessage.value = String(e);
  }
}

async function save() {
  saving.value = true;
  status.value = "";

  try {
    await saveConfig({
      server: { ...form.server },
      sync: { ...form.sync },
      ui: { ...form.ui },
    });
    await loadPreferences();
    status.value = t("settings.saved");
    failed.value = false;
  } catch (e) {
    status.value = String(e);
    failed.value = true;
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <PageShell :title="$t('settings.title')" :description="$t('settings.description')">
    <div class="form">
      <div class="form-grid">
        <div class="form-row">
          <label for="server-host">{{ $t("settings.serverHost") }}</label>
          <input id="server-host" v-model="form.server.host" class="input" placeholder="nas.example.com" />
        </div>
        <div class="form-row">
          <label for="server-port">{{ $t("settings.serverPort") }}</label>
          <input id="server-port" v-model.number="form.server.port" class="input" type="number" />
        </div>
      </div>

      <label class="checkbox">
        <input v-model="form.server.use_https" type="checkbox" />
        {{ $t("settings.useHttps") }}
      </label>

      <div class="form-grid">
        <div class="form-row">
          <label for="sync-concurrency">{{ $t("settings.syncConcurrency") }}</label>
          <input id="sync-concurrency" v-model.number="form.sync.concurrency" class="input" type="number" min="1" />
        </div>
        <div class="form-row">
          <label for="sync-chunk">{{ $t("settings.chunkSize") }}</label>
          <input id="sync-chunk" v-model.number="form.sync.chunk_size_mb" class="input" type="number" min="1" />
        </div>
      </div>

      <div class="form-grid">
        <div class="form-row">
          <label for="ui-theme">{{ $t("settings.theme") }}</label>
          <select id="ui-theme" v-model="form.ui.theme" class="select">
            <option value="system">{{ $t("settings.followSystem") }}</option>
            <option value="light">{{ $t("settings.themeLight") }}</option>
            <option value="dark">{{ $t("settings.themeDark") }}</option>
          </select>
        </div>
        <div class="form-row">
          <label for="ui-locale">{{ $t("settings.language") }}</label>
          <select id="ui-locale" class="select" :value="localePreference" @change="changeLocale">
            <option v-for="option in localeOptions" :key="option.value" :value="option.value">
              {{ option.label ?? $t(option.labelKey) }}
            </option>
          </select>
        </div>
      </div>

      <p class="form-status">{{ $t("settings.languageHint") }}</p>

      <label class="checkbox">
        <input v-model="form.ui.remember_window" type="checkbox" />
        {{ $t("settings.rememberWindow") }}
      </label>

      <label class="checkbox">
        <input v-model="form.ui.context_menu" type="checkbox" />
        {{ $t("settings.contextMenu") }}
      </label>

      <label class="checkbox">
        <input v-model="form.ui.browser_shortcuts" type="checkbox" />
        {{ $t("settings.browserShortcuts") }}
      </label>

      <label class="checkbox">
        <input v-model="form.ui.app_shortcuts" type="checkbox" />
        {{ $t("settings.appShortcuts") }}
      </label>
      <p class="form-status">{{ $t("settings.shortcutHint") }}</p>

      <label class="checkbox">
        <input v-model="autostart" type="checkbox" @change="toggleAutostart" />
        {{ $t("settings.autostart") }}
      </label>
      <p v-if="autostartError" class="form-status error">{{ autostartError }}</p>

      <div class="update-block">
        <p class="update-title">{{ $t("settings.updateSection") }}</p>
        <p class="form-status">{{ $t("settings.updateHint") }}</p>
        <div class="form-actions">
          <button type="button" class="btn" :disabled="updateBusy" @click="checkUpdate">
            {{ updateState === "checking" ? $t("settings.checkingUpdate") : $t("settings.checkUpdate") }}
          </button>
          <button v-if="available" type="button" class="btn primary" :disabled="updateBusy" @click="installAvailable">
            {{
              updateState === "downloading"
                ? $t("settings.updateDownloading", { percent: updateProgress })
                : $t("settings.installUpdate")
            }}
          </button>
          <span v-if="updateMessage" class="form-status" :class="{ error: updateFailed }">
            {{ updateMessage }}
          </span>
        </div>
      </div>

      <div class="form-actions">
        <button type="button" class="btn primary" :disabled="saving" @click="save">
          {{ saving ? $t("settings.saving") : $t("settings.saveButton") }}
        </button>
        <span class="form-status" :class="{ error: failed }">{{ status }}</span>
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.update-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 16px;
  border-top: 1px solid var(--border);
}

.update-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
}
</style>
