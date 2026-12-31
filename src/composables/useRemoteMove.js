// 远端空间移动能力：跨空间「移动到…」/「移出私密」、仅私密目录的「移动到」、
// 非私密可选子目录「移入私密」、同名覆盖确认与口令解锁。
// 目标目录采用懒加载树（ScTree），每层按需分页拉取直接子目录，不做全树扫描。
import { computed, reactive, ref } from "vue";
import {
  remoteDirChildren,
  remoteMove,
  remoteMoveCheck,
  remoteMoveInSecret,
} from "@/api";
import { t } from "@/i18n";
import { toastError } from "@/composables/useToast";
import { errorState, errorText, isUnauthorized } from "@/utils/format";
import { API_STATE, PAGE, ROOT_DIR_ID } from "@/enums";
import {
  isDevicesRootLayer,
  isSpaceRootPath,
  isWriteParentBlocked,
  pathDepth,
  MOVE_TARGET_SPACES,
  REMOTE_SPACES,
  SECRET_TARGET_SPACES,
} from "@/composables/useRemoteCapabilities";
import { SPACE_LABEL_KEY } from "@/composables/useRemoteExplorer";

const MOVE_MODE = Object.freeze({
  MOVE: "move",
  MOVE_IN_SECRET: "moveInSecret",
  MOVE_WITHIN_SECRET: "moveWithinSecret",
});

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
  const roots = ref([]);
  const treeKey = ref(0);
  const targetId = ref("");
  const loadingDirs = ref(false);
  const mode = ref(MOVE_MODE.MOVE);
  // 非私密空间解锁后令牌仅存内存：供跨空间目标树与本次移动复用，绝不持久化。
  const unlockedToken = ref("");
  const targetNode = ref(null);

  let pendingIds = [];
  let pendingTargetId = "";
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
    if (errorState(e) === API_STATE.SECRET_LOCKED) {
      unlockedToken.value = "";
      passcodeOpen.value = true;
    }
    return message;
  }

  /** 仅加载各空间的根项；子目录由 ScTree 展开时按层懒加载。 */
  async function loadRoots() {
    const secret = currentSecret();
    const pages = await Promise.all(pendingSpaces.map((item) =>
      remoteDirChildren(item, ROOT_DIR_ID, 1, 1, secret)));
    roots.value = pages.flatMap((page, index) =>
      (page.items || []).map((item) => ({ ...item, space: pendingSpaces[index] })));
    treeKey.value += 1;
    targetId.value = "";
    targetNode.value = null;
  }

  function startTargets(nextMode) {
    roots.value = [];
    targetId.value = "";
    targetNode.value = null;
    confirmOpen.value = false;
    leaveSecretOpen.value = false;
    conflictNames.value = [];
    mode.value = nextMode;
    pendingSpaces = nextMode === MOVE_MODE.MOVE_IN_SECRET
      || nextMode === MOVE_MODE.MOVE_WITHIN_SECRET
      ? SECRET_TARGET_SPACES
      : MOVE_TARGET_SPACES;
    moveOpen.value = true;
    loadingDirs.value = true;
    loadRoots()
      .catch((e) => {
        fail(e);
        moveOpen.value = false;
      })
      .finally(() => {
        loadingDirs.value = false;
      });
  }

  /** ScTree 懒加载回调：按父节点分页返回直接子目录，并标记所属空间。
   *  服务端已按 type 过滤（total 只统计目录），此处每页 500 条，配合树的「加载更多」翻页。 */
  async function loadChildren(node, page) {
    const result = await remoteDirChildren(
      node.space, node.id, page, PAGE.DIR_TREE, currentSecret(),
    );
    return {
      items: (result.items || []).map((item) => ({ ...item, space: node.space })),
      total: result.total,
      hasMore: result.hasMore,
    };
  }

  /** 层级只读目录、设备根与终端一级目录不可作为移动目标，但允许展开进入其内部子目录。 */
  function isTargetSelectable(node) {
    if (isWriteParentBlocked(node.space, pathDepth(node.space, node.path))) {
      return false;
    }
    if (node.space === REMOTE_SPACES.DEVICES) {
      return !isSpaceRootPath(node.path) && !isDevicesRootLayer(node.path);
    }
    return true;
  }

  // 树节点文案与服务端 Dvo 一致：优先显示名 label，缺省回退文件名 name；
  // 顶层节点是 dir_id=0 的合成项（Rust 侧 name / label 均为空），回退为空间名称。
  function nodeLabel(node) {
    if (node.label || node.name) return node.label || node.name;
    return t(SPACE_LABEL_KEY[node.space] || "files.remote.rootDir");
  }

  function onTreeSelect(node) {
    targetNode.value = node;
  }

  function onTreeError(e) {
    fail(e);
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

  /** 私密空间内重选目录：目标树仅列私密空间，不触发离开私密确认。 */
  function requestMoveWithinSecret() {
    const ids = getSelectedIds();
    if (!ids.length || busy.value) return;
    pendingIds = [...ids];
    startTargets(MOVE_MODE.MOVE_WITHIN_SECRET);
  }

  /** 执行移动：先做服务端同名冲突预检，再由用户确认是否覆盖。 */
  async function proceedMove(overwrite) {
    const secret = currentSecret();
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

  // 仅「移出私密」离开私密保护前要求二次确认；「移入私密」与「移动到」（私密内）均无需确认
  function needLeaveSecretConfirm() {
    return space === REMOTE_SPACES.SECRET && mode.value === MOVE_MODE.MOVE;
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

  function cancelOverwrite() {
    confirmOpen.value = false;
    conflictNames.value = [];
  }

  async function onUnlocked(token) {
    if (token) unlockedToken.value = token;
    passcodeOpen.value = false;
    if (awaitingUnlock) {
      awaitingUnlock = false;
      if (mode.value === MOVE_MODE.MOVE_IN_SECRET) {
        startTargets(MOVE_MODE.MOVE_IN_SECRET);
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
    targetNode.value = null;
    awaitingUnlock = false;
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
    roots,
    treeKey,
    targetId,
    loadingDirs,
    loadChildren,
    isTargetSelectable,
    nodeLabel,
    onTreeSelect,
    onTreeError,
    requestMoveInSecret,
    onUnlocked,
    requestMove,
    requestMoveWithinSecret,
    confirmMove,
    confirmLeaveSecret,
    cancelLeaveSecret,
    confirmOverwrite,
    cancelOverwrite,
    closeMove,
  });

  return {
    dialogs,
    busy,
    requestMoveInSecret,
    requestMove,
    requestMoveWithinSecret,
  };
}
