<script setup>
import { onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import RemoteBrowser from "@/components/RemoteBrowser.vue";
import { secretStatus, secretUnlock } from "@/api";
import { t } from "@/i18n";

const locked = ref(true);
const needSetup = ref(false);
const passcode = ref("");
const confirmText = ref("");
const token = ref("");
const message = ref("");
const busy = ref(false);

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

onMounted(async () => {
  try {
    const status = await secretStatus();
    needSetup.value = !status.hasPasscode;
    message.value = needSetup.value ? t("files.private.setupHint") : "";
  } catch (e) {
    message.value = errorText(e);
  }
});

async function unlock() {
  message.value = "";

  if (!passcode.value) {
    message.value = t("files.private.enterPasscode");
    return;
  }
  if (needSetup.value) {
    if (passcode.value.length < 4 || passcode.value.length > 32) {
      message.value = t("files.private.lengthHint");
      return;
    }
    if (passcode.value !== confirmText.value) {
      message.value = t("files.private.mismatch");
      return;
    }
  }

  busy.value = true;
  try {
    const auth = await secretUnlock(passcode.value, needSetup.value);
    if (!auth.token) {
      message.value = t("files.private.unlockFailed");
      return;
    }

    token.value = auth.token;
    needSetup.value = false;
    locked.value = false;
    passcode.value = "";
    confirmText.value = "";
  } catch (e) {
    message.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function lock() {
  token.value = "";
  locked.value = true;
  message.value = needSetup.value ? t("files.private.setupHint") : "";
}
</script>

<template>
  <PageShell
    :title="$t('files.private.title')"
    :description="$t('files.private.description')"
  >
    <div v-if="locked" class="lock-card">
      <p class="lock-tip">
        {{
          needSetup
            ? $t("files.private.setupTip")
            : $t("files.private.enterTip")
        }}
      </p>

      <div class="form-row">
        <label for="secret-pass">{{ $t("files.private.passcode") }}</label>
        <input
          id="secret-pass"
          v-model="passcode"
          class="input"
          type="password"
          autocomplete="off"
          @keyup.enter="unlock"
        />
      </div>

      <div v-if="needSetup" class="form-row">
        <label for="secret-confirm">{{ $t("files.private.confirmPasscode") }}</label>
        <input
          id="secret-confirm"
          v-model="confirmText"
          class="input"
          type="password"
          autocomplete="off"
          @keyup.enter="unlock"
        />
      </div>

      <div class="form-actions">
        <button type="button" class="btn primary" :disabled="busy" @click="unlock">
          {{ needSetup ? $t("files.private.setupUnlock") : $t("files.private.unlock") }}
        </button>
        <span v-if="message" class="form-status error">{{ message }}</span>
      </div>
    </div>

    <template v-else>
      <div class="toolbar">
        <span class="toolbar-text">{{ $t("files.private.unlocked") }}</span>
        <button type="button" class="btn" @click="lock">
          {{ $t("files.private.lock") }}
        </button>
      </div>
      <RemoteBrowser :space="'secret'" :secret="token" @unauthorized="lock" />
    </template>
  </PageShell>
</template>

<style scoped>
.lock-card {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 420px;
  padding: 20px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel-alt);
}

.lock-tip {
  font-size: 14px;
  color: var(--text-soft);
}
</style>
