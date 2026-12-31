<!--
 * 移入私密时的口令弹层：令牌仅存内存，用完即弃，不写入任何本地持久化。
-->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import { watch } from "vue";
import { useSecretPasscodeForm } from "@/composables/useSecretPasscodeForm";

const open = defineModel("open", { type: Boolean, default: false });
const emit = defineEmits(["unlocked"]);

const {
  passcode,
  confirmText,
  message,
  busy,
  needSetup,
  clear,
  loadStatus,
  submit,
} = useSecretPasscodeForm();

watch(open, (value) => {
  if (!value) return;
  clear();
  loadStatus();
});

function onSubmit() {
  submit((auth) => {
    open.value = false;
    emit("unlocked", auth.token);
  });
}
</script>

<template>
  <ScDialog :open="open" :title="$t('files.private.moveToSecret')" @close="open = false">
    <p class="dialog-text">{{ $t("files.private.enterTip") }}</p>
    <div class="form-row">
      <label for="secret-move-pass">{{ $t("files.private.passcode") }}</label>
      <input id="secret-move-pass" v-model="passcode" class="input" type="password" autocomplete="off"
        @keyup.enter="onSubmit" />
    </div>
    <div v-if="needSetup" class="form-row">
      <label for="secret-move-confirm">{{ $t("files.private.confirmPasscode") }}</label>
      <input id="secret-move-confirm" v-model="confirmText" class="input" type="password" autocomplete="off"
        @keyup.enter="onSubmit" />
    </div>
    <p v-if="message" class="form-status error">{{ message }}</p>
    <template #actions>
      <ScButton :disabled="busy" @click="open = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="busy" :loading="busy" :aria-busy="busy" @click="onSubmit">
        <ScIcon name="lockopen" />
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
