// 私密口令表单公共逻辑：状态查询、长度/一致性校验、解锁提交与清空。
// 桌面锁屏卡片、移动端锁屏页、移入私密口令弹层共用，令牌由调用方持有且仅存内存。
import { ref } from "vue";
import { secretStatus, secretUnlock } from "@/api";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { PASSCODE_MIN_LENGTH, PASSCODE_MAX_LENGTH } from "@/enums";

/**
 * @param {Object} [options]
 * @param {(needSetup: boolean) => void} [options.onStatus] 状态查询完成后回调
 */
export function useSecretPasscodeForm(options = {}) {
  const { onStatus } = options;

  const passcode = ref("");
  const confirmText = ref("");
  const message = ref("");
  const statusError = ref("");
  const busy = ref(false);
  const checking = ref(false);
  const needSetup = ref(false);

  function clear() {
    passcode.value = "";
    confirmText.value = "";
    message.value = "";
  }

  async function loadStatus() {
    checking.value = true;
    statusError.value = "";
    message.value = "";
    try {
      const status = await secretStatus();
      needSetup.value = !status.hasPasscode;
      onStatus?.(needSetup.value);
    } catch (e) {
      statusError.value = errorText(e);
      message.value = statusError.value;
    } finally {
      checking.value = false;
    }
  }

  /** 校验并提交解锁；成功返回鉴权结果，失败返回 null（错误文案见 message）。 */
  async function submit(onSuccess) {
    if (busy.value) return null;
    message.value = "";

    if (!passcode.value) {
      message.value = t("files.private.enterPasscode");
      return null;
    }
    if (needSetup.value) {
      if (passcode.value.length < PASSCODE_MIN_LENGTH || passcode.value.length > PASSCODE_MAX_LENGTH) {
        message.value = t("files.private.lengthHint");
        return null;
      }
      if (passcode.value !== confirmText.value) {
        message.value = t("files.private.mismatch");
        return null;
      }
    }

    busy.value = true;
    try {
      const auth = await secretUnlock(passcode.value, needSetup.value);
      if (!auth.token) {
        message.value = t("files.private.unlockFailed");
        return null;
      }
      needSetup.value = false;
      clear();
      await onSuccess?.(auth);
      return auth;
    } catch (e) {
      message.value = errorText(e);
      return null;
    } finally {
      busy.value = false;
    }
  }

  return {
    passcode,
    confirmText,
    message,
    statusError,
    busy,
    checking,
    needSetup,
    clear,
    loadStatus,
    submit,
  };
}
