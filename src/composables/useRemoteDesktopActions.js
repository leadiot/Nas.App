// 桌面端远端三视图共享的上传 / 移动接线，避免设备、公共与私密视图各自复制一套状态与回调。
import { useRemoteUpload } from "@/composables/useRemoteUpload";
import { useRemoteMove } from "@/composables/useRemoteMove";
import { t } from "@/i18n";

/**
 * @param {string} space 远端空间标识
 * @param {Object} options
 * @param {() => string} [options.getSecret] 私密令牌读取函数
 * @param {import("vue").Ref<string>} [options.notice] 成功提示 ref
 * @param {() => boolean} [options.canUpload] 上传启用条件
 * @param {() => boolean} [options.isRoot] 当前是否位于空间根目录
 * @param {() => string[]} options.getSelectedIds
 * @param {(msg: string) => void} options.onError
 * @param {() => Promise<void> | void} options.onLoad
 * @param {() => void} [options.onUnauthorized]
 */
export function useRemoteDesktopActions(space, options = {}) {
  const {
    getSecret = () => "",
    notice,
    canUpload = () => true,
    isRoot,
    getSelectedIds,
    onError,
    onLoad,
    onUnauthorized,
  } = options;

  const upload = useRemoteUpload(space, getSecret, {
    canUpload,
    isRoot,
    onError,
    onSuccess: onLoad,
  });

  function setNotice(key) {
    if (notice) notice.value = t(key);
  }

  const move = useRemoteMove(space, getSecret, {
    getSelectedIds,
    onError,
    onSuccess: async (mode) => {
      setNotice(mode === "moveInSecret"
        ? "files.remote.moveToSecretSuccess"
        : "files.remote.moveSuccess");
      await onLoad?.();
    },
    onUnauthorized,
  });

  return {
    ...upload,
    moveDialogs: move.dialogs,
    busy: move.busy,
    passcodeOpen: move.passcodeOpen,
    moveOpen: move.moveOpen,
    moveTitle: move.moveTitle,
    confirmOpen: move.confirmOpen,
    conflictNames: move.conflictNames,
    dirs: move.dirs,
    targetId: move.targetId,
    loadingDirs: move.loadingDirs,
    loadingMore: move.loadingMore,
    hasMoreDirs: move.hasMoreDirs,
    secretHint: move.secretHint,
    requestMoveInSecret: move.requestMoveInSecret,
    onUnlocked: move.onUnlocked,
    requestMove: move.requestMove,
    confirmMove: move.confirmMove,
    confirmOverwrite: move.confirmOverwrite,
    cancelOverwrite: move.cancelOverwrite,
    closeMove: move.closeMove,
    loadMoreDirs: move.loadMoreDirs,
    unlockSecretTargets: move.unlockSecretTargets,
    dirLabel: move.dirLabel,
  };
}
