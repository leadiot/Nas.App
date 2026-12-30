// 远端空间移动能力：跨空间「移动到…」、可选子目录「移入私密」、同名覆盖确认与口令解锁。
import { computed, reactive, ref } from "vue";
import {
  remoteDirTree,
  remoteMove,
  remoteMoveCheck,
  remoteMoveInSecret,
} from "@/api";
import { t } from "@/i18n";
import { toastError } from "@/composables/useToast";
import { errorState, errorText, isUnauthorized } from "@/utils/format";
import { PAGE } from "@/enums";
import {
  MOVE_TARGET_SPACES,
  REMOTE_ROOT_PATH,
  REMOTE_SPACES,
  SECRET_TARGET_SPACES,
} from "@/composables/useRemoteCapabilities";
import { SPACE_LABEL_KEY } from "@/composables/useRemoteExplorer";

const INDENT_CHAR = "　";
const SECRET_LOCKED_STATE = "api.state.secret.locked";
const MOVE_MODE = Object.freeze({ MOVE: "move", MOVE_IN_SECRET: "moveInSecret" });
const PUBLIC_TARGET_SPACES = Object.freeze(MOVE_TARGET_SPACES.filter(
  (key) => key !== REMOTE_SPACES.SECRET,
));

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => string[]} options.getSelectedIds
 * @param {(msg: string) => void} [options.onError]
 * @param {(mode: string) => Promise<void> | void} [options.onSuccess]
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
  const confirmOpen = ref(false);
  const leaveSecretOpen = ref(false);
  const conflictNames = ref([]);
  const dirs = ref([]);
  const targetId = ref("");
  const loadingDirs = ref(false);
  const loadingMore = ref(false);
  const hasMoreDirs = ref(false);
  const secretHint = ref(false);
  const mode = ref(MOVE_MODE.MOVE);
  // 非私密空间解锁后令牌仅存内存：供跨空间目标树与本次移动复用，绝不持久化。
  const unlockedToken = ref("");

  let pendingIds = [];
  let pendingTargetId = "";
  let pendingPage = 1;
  let pendingSpaces = MOVE_TARGET_SPACES;
  let awaitingUnlock = false;

  const moveTitle = computed(() =>
    mode.value === MOVE_MODE.MOVE_IN_SECRET
      ? t("files.private.moveToSecret")
      : t("files.remote.moveToTitle"),
  );

  const currentSecret = () => getSecret() || unlockedToken.value;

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
    if (errorState(e) === SECRET_LOCKED_STATE) {
      unlockedToken.value = "";
      passcodeOpen.value = true;
    }
    return message;
  }

  function isSecretDir(dir) {
    return (dir?.path || "").startsWith(REMOTE_ROOT_PATH[REMOTE_SPACES.SECRET]);
  }

  async function loadTargets(page) {
    const result = await remoteDirTree(pendingSpaces, currentSecret(), page, PAGE.SIZE);
    if (page === 1) {
      dirs.value = result.items || [];
    } else {
      dirs.value = [...dirs.value, ...(result.items || [])];
    }
    hasMoreDirs.value = Boolean(result.hasMore);
    pendingPage = page;
  }

  function startTargets(nextMode) {
    dirs.value = [];
    targetId.value = "";
    hasMoreDirs.value = false;
    confirmOpen.value = false;
    leaveSecretOpen.value = false;
    conflictNames.value = [];
    mode.value = nextMode;
    secretHint.value = nextMode === MOVE_MODE.MOVE && !currentSecret();
    pendingSpaces = nextMode === MOVE_MODE.MOVE_IN_SECRET
      ? SECRET_TARGET_SPACES
      : (secretHint.value ? PUBLIC_TARGET_SPACES : MOVE_TARGET_SPACES);
    moveOpen.value = true;
    loadingDirs.value = true;
    loadTargets(1)
      .catch((e) => {
        fail(e);
        moveOpen.value = false;
      })
      .finally(() => {
        loadingDirs.value = false;
      });
  }

  function requestMoveInSecret() {
    const ids = getSelectedIds();
    if (!ids.length || busy.value) return;
    pendingIds = [...ids];
    mode.value = MOVE_MODE.MOVE_IN_SECRET;
    if (!currentSecret()) {
      awaitingUnlock = true;
      passcodeOpen.value = true;
      return;
    }
    startTargets(MOVE_MODE.MOVE_IN_SECRET);
  }

  function requestMove() {
    const ids = getSelectedIds();
    if (!ids.length || busy.value) return;
    pendingIds = [...ids];
    startTargets(MOVE_MODE.MOVE);
  }

  function unlockSecretTargets() {
    if (currentSecret()) return;
    awaitingUnlock = true;
    passcodeOpen.value = true;
  }

  async function loadMoreDirs() {
    if (loadingMore.value || !hasMoreDirs.value || loadingDirs.value) return;
    loadingMore.value = true;
    try {
      await loadTargets(pendingPage + 1);
    } catch (e) {
      fail(e);
    } finally {
      loadingMore.value = false;
    }
  }

  /** 执行移动：先做服务端同名冲突预检，再由用户确认是否覆盖。 */
  async function proceedMove(overwrite) {
    const secret = currentSecret();
    if (isSecretDir(dirs.value.find((d) => d.id === pendingTargetId)) && !secret) {
      awaitingUnlock = true;
      passcodeOpen.value = true;
      return;
    }

    busy.value = true;
    if (onError) onError("");
    try {
      const conflicts = await remoteMoveCheck(pendingIds, pendingTargetId, secret);
      if (conflicts.length > 0 && !overwrite) {
        conflictNames.value = conflicts;
        confirmOpen.value = true;
        return;
      }
      if (mode.value === MOVE_MODE.MOVE_IN_SECRET) {
        await remoteMoveInSecret(secret, pendingIds, pendingTargetId, overwrite);
      } else {
        await remoteMove(pendingIds, pendingTargetId, secret, overwrite);
      }
      confirmOpen.value = false;
      moveOpen.value = false;
      await onSuccess?.(mode.value);
    } catch (e) {
      fail(e);
    } finally {
      busy.value = false;
    }
  }

  // 从私密空间移出到公共 / 设备时，离开私密保护前要求二次确认
  function needLeaveSecretConfirm() {
    return space === REMOTE_SPACES.SECRET
      && !isSecretDir(dirs.value.find((d) => d.id === pendingTargetId));
  }

  function confirmMove() {
    if (!targetId.value || busy.value) return;
    pendingTargetId = targetId.value;
    if (needLeaveSecretConfirm()) {
      leaveSecretOpen.value = true;
      return;
    }
    proceedMove(false);
  }

  function confirmLeaveSecret() {
    leaveSecretOpen.value = false;
    proceedMove(false);
  }

  function cancelLeaveSecret() {
    leaveSecretOpen.value = false;
  }

  function confirmOverwrite() {
    if (!pendingTargetId || busy.value) return;
    proceedMove(true);
  }

  async function onUnlocked(token) {
    if (token) unlockedToken.value = token;
    passcodeOpen.value = false;
    if (awaitingUnlock) {
      awaitingUnlock = false;
      if (mode.value === MOVE_MODE.MOVE_IN_SECRET) {
        startTargets(MOVE_MODE.MOVE_IN_SECRET);
      } else {
        secretHint.value = false;
        pendingSpaces = MOVE_TARGET_SPACES;
        if (moveOpen.value) {
          loadingDirs.value = true;
          try {
            await loadTargets(1);
          } catch (e) {
            fail(e);
          } finally {
            loadingDirs.value = false;
          }
        }
      }
      return false;
    }
    if (!pendingTargetId || busy.value) return false;
    await proceedMove(false);
    return !moveOpen.value;
  }

  function closeMove() {
    moveOpen.value = false;
    confirmOpen.value = false;
    leaveSecretOpen.value = false;
    conflictNames.value = [];
    awaitingUnlock = false;
  }

  function dirLabel(dir) {
    if (!dir.name) {
      const space = Object.keys(REMOTE_ROOT_PATH)
        .find((key) => (dir.path || "").startsWith(REMOTE_ROOT_PATH[key]));
      return `${t(SPACE_LABEL_KEY[space] || "files.remote.rootDir")} / ${t("files.remote.rootDir")}`;
    }
    // 以路径缩进表达层级，避免额外递归组件
    const depth = (dir.path || "").split("/").filter(Boolean).length;
    return `${INDENT_CHAR.repeat(Math.max(0, depth - 1))}${dir.label || dir.name}`;
  }

  // 供 RemoteMoveDialogs 统一消费的响应式视图状态，避免四个视图各写一遍弹层绑定。
  const dialogs = reactive({
    busy,
    passcodeOpen,
    moveOpen,
    moveTitle,
    confirmOpen,
    leaveSecretOpen,
    conflictNames,
    dirs,
    targetId,
    loadingDirs,
    loadingMore,
    hasMoreDirs,
    secretHint,
    requestMoveInSecret,
    onUnlocked,
    requestMove,
    confirmMove,
    confirmLeaveSecret,
    cancelLeaveSecret,
    confirmOverwrite,
    cancelOverwrite,
    closeMove: () => { closeMove(); },
    loadMoreDirs,
    unlockSecretTargets,
    dirLabel,
  });

  return {
    dialogs,
    busy,
    passcodeOpen,
    moveOpen,
    moveTitle,
    confirmOpen,
    leaveSecretOpen,
    conflictNames,
    dirs,
    targetId,
    loadingDirs,
    loadingMore,
    hasMoreDirs,
    secretHint,
    requestMoveInSecret,
    onUnlocked,
    requestMove,
    confirmMove,
    confirmLeaveSecret,
    cancelLeaveSecret,
    confirmOverwrite,
    closeMove: () => { closeMove(); },
    cancelOverwrite: () => { confirmOpen.value = false; conflictNames.value = []; },
    loadMoreDirs,
    unlockSecretTargets,
    dirLabel,
  };
}
