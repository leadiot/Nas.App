<!--
 * 私密空间口令卡片（桌面端）：首次设置或解锁，成功后返回访问令牌。
 * 移动端使用 views/mobile/remote/SecretView.vue 内的原生锁屏样式。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import { onMounted, ref } from "vue";
import { secretStatus, secretUnlock } from "@/api";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const emit = defineEmits(["unlocked"]);

const needSetup = ref(false);
const passcode = ref("");
const confirmText = ref("");
const message = ref("");
const unlocking = ref(false);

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

  unlocking.value = true;
  try {
    const auth = await secretUnlock(passcode.value, needSetup.value);
    if (!auth.token) {
      message.value = t("files.private.unlockFailed");
      return;
    }

    needSetup.value = false;
    passcode.value = "";
    confirmText.value = "";
    emit("unlocked", auth.token, auth.expire_in);
  } catch (e) {
    message.value = errorText(e);
  } finally {
    unlocking.value = false;
  }
}
</script>

<template>
  <ScCard class="lock-card">
    <p class="lock-tip">
      {{ needSetup ? $t("files.private.setupTip") : $t("files.private.enterTip") }}
    </p>

    <div class="form-row">
      <label for="secret-pass">{{ $t("files.private.passcode") }}</label>
      <input id="secret-pass" v-model="passcode" class="input" type="password" autocomplete="off"
        @keyup.enter="unlock" />
    </div>

    <div v-if="needSetup" class="form-row">
      <label for="secret-confirm">{{ $t("files.private.confirmPasscode") }}</label>
      <input id="secret-confirm" v-model="confirmText" class="input" type="password" autocomplete="off"
        @keyup.enter="unlock" />
    </div>

    <div class="form-actions">
      <ScButton type="primary" :disabled="unlocking" :loading="unlocking" :aria-busy="unlocking" @click="unlock">
        {{ needSetup ? $t("files.private.setupUnlock") : $t("files.private.unlock") }}
      </ScButton>
      <span v-if="message" class="form-status error">{{ message }}</span>
    </div>
  </ScCard>
</template>

<style scoped>
/* 外壳描边 / 圆角由 ScCard 提供，这里只留本卡片特有的尺寸与留白。
   重复类名用于压过组件 scoped 的 .sc-card（同为 (0,2,0) 时顺序不稳）。 */
.lock-card {
  max-width: 420px;
  /* 页面无四周边衬，卡片自行居中留白 */
  margin: 14px auto;
  padding: var(--sc-space-6);
  background: var(--sc-row);
}

.lock-card :deep(.sc-card__body) {
  /* @compat[webview83] flex gap polyfill 需跨规则识别 flex 容器 */
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-4);
}

.lock-tip {
  font-size: 14px;
  color: var(--text-soft);
}
</style>
