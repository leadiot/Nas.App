// 远端空间移动能力：移入私密（口令弹层）+ 当前空间目录间移动（目标目录选择）。
import { ref } from "vue";
import { remoteDirTree, remoteMove, remoteMoveInSecret } from "@/api";
import { t } from "@/i18n";
import { toastError } from "@/composables/useToast";
import { errorText, isUnauthorized } from "@/utils/format";

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => string[]} options.getSelectedIds
 * @param {(msg: string) => void} [options.onError]
 * @param {() => Promise<void> | void} [options.onSuccess]
 * @param {() => void} [options.onUnauthorized]
 */
export function useRemoteMove(space, getSecret, options = {}) {
  const {
    getSelectedIds,
    onError,
    onSuccess,
    onUnauthorized,
  } = options;

  const busy = ref(false);
  const passcodeOpen = ref(false);
  const moveOpen = ref(false);
  const dirs = ref([]);
  const targetId = ref("");
  const loadingDirs = ref(false);
  let pendingIds = [];

  function fail(e) {
    const message = errorText(e);
    if (onError) {
      onError(message);
    } else {
      toastError(message);
    }
    if (isUnauthorized(e)) {
      onUnauthorized?.();
    }
    return message;
  }

  async function doMoveInSecret(secret) {
    busy.value = true;
    if (onError) onError("");
    try {
      await remoteMoveInSecret(secret, pendingIds, "0");
      await onSuccess?.();
      return true;
    } catch (e) {
      fail(e);
      return false;
    } finally {
      busy.value = false;
    }
  }

  function requestMoveInSecret() {
    const ids = getSelectedIds();
    if (!ids.length || busy.value) return;
    pendingIds = [...ids];
    const secret = getSecret();
    if (secret) {
      doMoveInSecret(secret);
    } else {
      passcodeOpen.value = true;
    }
  }

  async function onUnlocked(token) {
    passcodeOpen.value = false;
    return doMoveInSecret(token);
  }

  async function requestMove() {
    const ids = getSelectedIds();
    if (!ids.length || busy.value) return;
    pendingIds = [...ids];
    targetId.value = "";
    dirs.value = [];
    moveOpen.value = true;
    loadingDirs.value = true;
    try {
      dirs.value = await remoteDirTree(space, getSecret());
    } catch (e) {
      fail(e);
      moveOpen.value = false;
    } finally {
      loadingDirs.value = false;
    }
  }

  async function confirmMove() {
    if (!targetId.value || busy.value) return;
    busy.value = true;
    if (onError) onError("");
    try {
      await remoteMove(pendingIds, targetId.value, getSecret());
      moveOpen.value = false;
      await onSuccess?.();
    } catch (e) {
      fail(e);
    } finally {
      busy.value = false;
    }
  }

  function dirLabel(dir) {
    if (!dir.name) {
      return t(space === "secret" ? "common.space.secret" : "files.remote.rootDir");
    }
    // 以路径缩进表达层级，避免额外递归组件
    const depth = (dir.path || "").split("/").filter(Boolean).length;
    return `${"　".repeat(Math.max(0, depth - 1))}${dir.label || dir.name}`;
  }

  return {
    busy,
    passcodeOpen,
    moveOpen,
    dirs,
    targetId,
    loadingDirs,
    requestMoveInSecret,
    onUnlocked,
    requestMove,
    confirmMove,
    closeMove: () => { moveOpen.value = false; },
    dirLabel,
  };
}
