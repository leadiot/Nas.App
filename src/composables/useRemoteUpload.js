// 远端空间手动上传能力：选文件、流式分片进度、锁屏中止与错误提示。
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { computed, ref } from "vue";
import { remoteUploadFiles } from "@/api";
import { t } from "@/i18n";
import { showToast, toastError } from "@/composables/useToast";
import { errorState, errorText, isUnauthorized } from "@/utils/format";
import { API_STATE } from "@/enums";
import { REMOTE_SPACES, ROOT_DIR_ID, remoteCapabilities } from "@/composables/useRemoteCapabilities";

const UPLOAD_EVENT = Object.freeze({
  HASHING: "Hashing",
  PROGRESS: "Progress",
  DONE: "Done",
});
const STATUS_CLEAR_DELAY_MS = 2500;

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => boolean} [options.canUpload] 是否允许上传（如私密已解锁）
 * @param {() => boolean} [options.isRoot] 当前是否位于空间根目录（决定根层级上传权限）
 * @param {(msg: string) => void} [options.onError] 错误回调
 * @param {() => void} [options.onUnauthorized] 鉴权 / 私密令牌失效回调
 * @param {() => Promise<void> | void} [options.onSuccess] 上传完成后刷新
 * @param {boolean} [options.toast] 移动端用 toast 展示进度
 */
export function useRemoteUpload(space, getSecret, options = {}) {
  const {
    canUpload = () => true,
    isRoot = () => true,
    onError,
    onUnauthorized,
    onSuccess,
    toast = false,
  } = options;

  const uploading = ref(false);
  const uploadStatus = ref("");
  // 设备根层级只读；非根目录沿用空间通用上传能力。
  const canUploadHere = computed(() =>
    canUpload() && (!isRoot() || remoteCapabilities(space).rootUpload));

  function report(message) {
    if (toast) {
      showToast(message);
    } else {
      uploadStatus.value = message;
    }
  }

  function fail(e) {
    const message = errorText(e);
    if (onError) {
      onError(message);
    } else {
      toastError(message);
    }
    if (errorState(e) === API_STATE.SECRET_LOCKED || isUnauthorized(e)) {
      onUnauthorized?.();
    }
  }

  function progressText(evt) {
    if (evt?.event === UPLOAD_EVENT.HASHING) {
      return t("files.private.uploadHashing", {
        file: evt.file, index: evt.index + 1, total: evt.total,
      });
    }
    if (evt?.event === UPLOAD_EVENT.PROGRESS) {
      return t("files.private.uploadProgress", {
        file: evt.file, uploaded: evt.uploaded, total: evt.total,
      });
    }
    if (evt?.event === UPLOAD_EVENT.DONE) {
      return t("files.private.uploadDone", { file: evt.file });
    }
    return "";
  }

  async function onUpload(dirId) {
    if (uploading.value || !canUploadHere.value) {
      return;
    }
    const isSecret = space === REMOTE_SPACES.SECRET;
    const secret = isSecret ? getSecret() : "";
    if (isSecret && !secret) {
      onUnauthorized?.();
      return;
    }

    let paths;
    try {
      const picked = await openFileDialog({ multiple: true, directory: false });
      paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    } catch (e) {
      fail(e);
      return;
    }
    if (!paths.length) {
      return;
    }

    uploading.value = true;
    if (onError) onError("");
    uploadStatus.value = "";
    try {
      await remoteUploadFiles(space, dirId || ROOT_DIR_ID, paths, secret, (evt) => {
        const text = progressText(evt);
        if (text) report(text);
      });
      await onSuccess?.();
    } catch (e) {
      fail(e);
    } finally {
      uploading.value = false;
      if (!toast) {
        setTimeout(() => { uploadStatus.value = ""; }, STATUS_CLEAR_DELAY_MS);
      }
    }
  }

  function clearStatus() {
    uploadStatus.value = "";
  }

  return { uploading, uploadStatus, canUploadHere, clearStatus, onUpload };
}
