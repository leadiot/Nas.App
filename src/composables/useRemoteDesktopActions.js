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
 * @param {() => void} [options.onUnauthorized] 鉴权 / 私密令牌失效回调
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
    onUnauthorized,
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
    requestMoveInSecret: move.requestMoveInSecret,
    requestMove: move.requestMove,
  };
}
