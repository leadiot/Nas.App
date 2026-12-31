// 远端空间手动上传能力：选文件 → 确认弹层（队列）→ 分片进度 → 取消 / 同名覆盖。
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { computed } from "vue";
import { useUploadQueue } from "@/composables/useUploadQueue";
import { toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import { ROOT_DIR_ID, remoteCapabilities } from "@/composables/useRemoteCapabilities";

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => boolean} [options.canUpload] 是否允许上传（如私密已解锁）
 * @param {() => boolean} [options.isRoot] 当前是否位于空间根目录（决定根层级上传权限）
 * @param {(msg: string) => void} [options.onError] 错误回调，缺省用 toast
 * @param {() => void} [options.onUnauthorized] 鉴权 / 私密令牌失效回调
 * @param {() => Promise<void> | void} [options.onSuccess] 上传完成后刷新
 */
export function useRemoteUpload(space, getSecret, options = {}) {
  const {
    canUpload = () => true,
    isRoot = () => true,
    onError,
    onUnauthorized,
    onSuccess,
  } = options;

  const queue = useUploadQueue(space, getSecret, {
    onSuccess,
    onUnauthorized,
    onError: (message) => {
      if (onError) {
        onError(message);
      } else {
        toastError(message);
      }
    },
  });

  // 设备根层级只读；非根目录沿用空间通用上传能力。
  const canUploadHere = computed(() =>
    canUpload() && (!isRoot() || remoteCapabilities(space).rootUpload));
  const uploading = computed(() => queue.busy);

  /** 打开系统选择框；选中后进入确认弹层，不直接上传。 */
  async function onUpload(dirId) {
    if (uploading.value || !canUploadHere.value) {
      return;
    }

    let picked;
    try {
      picked = await openFileDialog({ multiple: true, directory: false });
    } catch (e) {
      const message = errorText(e);
      if (onError) {
        onError(message);
      } else {
        toastError(message);
      }
      return;
    }

    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (!paths.length) {
      return;
    }
    await queue.open(paths, { dirId: dirId || ROOT_DIR_ID });
  }

  return { uploading, canUploadHere, onUpload, queue };
}
