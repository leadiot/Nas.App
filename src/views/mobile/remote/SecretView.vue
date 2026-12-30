<!--
 * 私密空间（移动端）：居中口令面板（首次设置 / 解锁），验证后进入文件列表。
 * 布局对齐 Nas.Android ResSecretActivity：图标 + 标题 + 说明 + 48dp 输入 + 全宽按钮。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { onBeforeUnmount, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScPage from "@/components/ScPage.vue";
import RemoteSpaceView from "@/views/mobile/remote/RemoteSpaceView.vue";
import { secretClearOpenCache, secretStatus, secretUnlock } from "@/api";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const locked = ref(true);
const token = ref("");
let expireTimer = null;

// 状态查询完成前不渲染表单，避免「解锁」与「设置」两种文案闪现
const checking = ref(true);
const needSetup = ref(false);
const statusError = ref("");

const passcode = ref("");
const confirmText = ref("");
const message = ref("");
const submitting = ref(false);

onMounted(loadStatus);

async function loadStatus() {
  checking.value = true;
  statusError.value = "";
  message.value = "";

  try {
    const status = await secretStatus();
    needSetup.value = !status.hasPasscode;
  } catch (e) {
    statusError.value = errorText(e);
  } finally {
    checking.value = false;
  }
}

async function unlock() {
  if (submitting.value) {
    return;
  }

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

  submitting.value = true;
  try {
    const auth = await secretUnlock(passcode.value, needSetup.value);
    if (!auth.token) {
      message.value = t("files.private.unlockFailed");
      return;
    }

    needSetup.value = false;
    token.value = auth.token;
    locked.value = false;
    if (expireTimer) clearTimeout(expireTimer);
    expireTimer = setTimeout(() => lock(), Math.max(1, Number(auth.expire_in) || 600) * 1000);
  } catch (e) {
    message.value = errorText(e);
  } finally {
    submitting.value = false;
  }
}

// 手动锁定 / 令牌失效：清空输入并重新确认口令状态（可能已在其它端修改）
function lock() {
  if (expireTimer) {
    clearTimeout(expireTimer);
    expireTimer = null;
  }
  token.value = "";
  locked.value = true;
  passcode.value = "";
  confirmText.value = "";
  secretClearOpenCache().catch(() => {});
  loadStatus();
}

onBeforeUnmount(() => {
  if (expireTimer) clearTimeout(expireTimer);
});
</script>

<template>
  <ScPage v-if="locked" body-class="secret-lock">
    <div class="secret-hero">
      <span class="secret-badge" aria-hidden="true">
        <ScIcon name="lock" />
      </span>
      <h2 class="secret-title">
        {{ !checking && needSetup ? $t("files.private.setupTitle") : $t("common.space.secret") }}
      </h2>
      <p v-if="checking" class="secret-desc">{{ $t("files.private.checking") }}</p>
      <p v-else-if="statusError" class="secret-desc danger">{{ statusError }}</p>
      <p v-else class="secret-desc">
        {{ needSetup ? $t("files.private.setupTip") : $t("files.private.enterTip") }}
      </p>
    </div>

    <ScButton type="primary" block v-if="statusError" class="secret-submit" @click="loadStatus">
      {{ $t("common.action.retry") }}
    </ScButton>

    <form v-else-if="!checking" class="secret-form" @submit.prevent="unlock">
      <ScInput
        v-model="passcode"
        class="secret-field"
        type="password"
        size="large"
        :placeholder="needSetup
          ? $t('files.private.newPasscode')
          : $t('files.private.enterPasscode')"
        :aria-label="needSetup
          ? $t('files.private.newPasscode')
          : $t('files.private.enterPasscode')"
        :autocomplete="needSetup ? 'new-password' : 'current-password'"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        maxlength="32"
        @update:model-value="message = ''"
      />
      <ScInput
        v-if="needSetup"
        v-model="confirmText"
        class="secret-field"
        type="password"
        size="large"
        :placeholder="$t('files.private.confirmPasscode')"
        :aria-label="$t('files.private.confirmPasscode')"
        autocomplete="new-password"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        maxlength="32"
        @update:model-value="message = ''"
      />
      <p v-if="needSetup" class="secret-hint">{{ $t("files.private.lengthHint") }}</p>
      <p v-if="message" class="secret-error" role="alert">{{ message }}</p>
      <ScButton type="primary" block native-type="submit" class="secret-submit" :disabled="submitting" :loading="submitting" :aria-busy="submitting">
        {{
          submitting
            ? $t("files.private.submitting")
            : needSetup
              ? $t("files.private.setupUnlock")
              : $t("files.private.unlock")
        }}
      </ScButton>
    </form>
  </ScPage>

  <RemoteSpaceView v-else space="secret" :secret="token" @unauthorized="lock" @lock="lock" />
</template>

<style scoped>
:deep(.secret-lock) {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 28px;
  width: 100%;
  max-width: 360px;
  min-height: 100%;
  margin: 0 auto;
  padding: 24px 20px 56px;
}

.secret-hero {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

.secret-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 64px;
  height: 64px;
  border-radius: 50%;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.secret-badge svg {
  width: 30px;
  height: 30px;
}

.secret-title {
  font-size: 20px;
  font-weight: 600;
  color: var(--sc-on-surface);
}

.secret-desc {
  max-width: 300px;
  font-size: 13px;
  line-height: 1.6;
  color: var(--sc-on-surface-hint);
  text-align: center;
  word-break: break-word;
}

.secret-desc.danger,
.secret-error {
  color: var(--sc-error);
}

.secret-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

/* 48px 输入 + 16px 字号：对齐原生输入高度，同时避免移动端聚焦缩放。
   沿用 ScInput 的边框/聚焦/令牌，只覆盖尺寸与口令字距。 */
:deep(.secret-field.sc-input) {
  width: 100%;
  height: 48px;
  padding: 0 16px;
  border-radius: var(--sc-radius-md);
}

:deep(.secret-field .sc-input__inner) {
  font-size: 16px;
  letter-spacing: 1px;
}

:deep(.secret-field .sc-input__inner::placeholder) {
  font-size: 14px;
  letter-spacing: 0;
}

.secret-hint {
  margin: -2px 2px 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--sc-on-surface-hint);
}

.secret-error {
  margin: 0 2px;
  font-size: 13px;
  line-height: 1.5;
}

.secret-submit {
  height: 48px;
  border-radius: 8px;
  font-size: 15px;
  font-weight: 500;
}
</style>
