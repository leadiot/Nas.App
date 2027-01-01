// 远端空间手动上传入口：上传按钮统一打开上传弹层，拖拽 / 选择文件都在弹层内完成。
import { computed } from "vue";
import { useUploadQueue } from "@/composables/useUploadQueue";
import { toastError } from "@/composables/useToast";
import { isWriteParentBlocked, ROOT_DIR_ID } from "@/composables/useRemoteCapabilities";

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => boolean} [options.canUpload] 是否允许上传（如私密已解锁）
 * @param {() => number} [options.depth] 当前目录层级（空间根为 1），决定层级只读规则
 * @param {(msg: string) => void} [options.onError] 错误回调，缺省用 toast
 * @param {() => void} [options.onUnauthorized] 鉴权 / 私密令牌失效回调
 * @param {() => Promise<void> | void} [options.onSuccess] 上传完成后刷新
 */
export function useRemoteUpload(space, getSecret, options = {}) {
  const {
    canUpload = () => true,
    depth = () => 1,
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

  // 设备根 / 设备节点与公共根不可上传；私密根、同步根及其内部可上传。
  const canUploadHere = computed(() => canUpload() && !isWriteParentBlocked(space, depth()));
  const uploading = computed(() => queue.busy);

  /** 上传的唯一入口：不可上传时直接返回（按钮本身也置灰），拖拽也受此约束。 */
  function onUpload(dirId) {
    if (uploading.value || !canUploadHere.value) {
      return;
    }
    queue.open({ dirId: dirId || ROOT_DIR_ID });
  }

  return { uploading, canUploadHere, onUpload, queue };
}
