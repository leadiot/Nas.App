<!--
 * 移入私密时的口令弹层：令牌仅存内存，用完即弃，不写入任何本地持久化。
-->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { ref, watch } from "vue";
import { secretStatus, secretUnlock } from "@/api";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const open = defineModel("open", { type: Boolean, default: false });
const emit = defineEmits(["unlocked"]);

const needSetup = ref(false);
const passcode = ref("");
const confirmText = ref("");
const message = ref("");
const busy = ref(false);

watch(open, async (value) => {
  if (!value) return;
  passcode.value = "";
  confirmText.value = "";
  message.value = "";
  try {
    const status = await secretStatus();
    needSetup.value = !status.hasPasscode;
  } catch (e) {
    message.value = errorText(e);
  }
});

async function submit() {
  if (busy.value) return;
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
    passcode.value = "";
    confirmText.value = "";
    open.value = false;
    emit("unlocked", auth.token);
  } catch (e) {
    message.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ScDialog :open="open" :title="$t('files.private.moveToSecret')" @close="open = false">
    <p class="dialog-text">{{ $t("files.private.enterTip") }}</p>
    <div class="form-row">
      <label for="secret-move-pass">{{ $t("files.private.passcode") }}</label>
      <input id="secret-move-pass" v-model="passcode" class="input" type="password" autocomplete="off"
        @keyup.enter="submit" />
    </div>
    <div v-if="needSetup" class="form-row">
      <label for="secret-move-confirm">{{ $t("files.private.confirmPasscode") }}</label>
      <input id="secret-move-confirm" v-model="confirmText" class="input" type="password" autocomplete="off"
        @keyup.enter="submit" />
    </div>
    <p v-if="message" class="form-status error">{{ message }}</p>
    <template #actions>
      <ScButton :disabled="busy" @click="open = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="busy" :loading="busy" :aria-busy="busy" @click="submit">
        {{ needSetup ? $t("files.private.setupUnlock") : $t("files.private.unlock") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.form-row {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 10px;
}

.form-row label {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.form-status {
  margin-top: 8px;
  font-size: 12px;
}

.form-status.error {
  color: var(--sc-error);
}
</style>
