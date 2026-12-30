// 远端空间手动上传能力：选文件、流式分片进度、锁屏中止与错误提示。
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { ref } from "vue";
import { remoteUploadFiles } from "@/api";
import { t } from "@/i18n";
import { showToast, toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => boolean} [options.canUpload] 是否允许上传（如私密已解锁）
 * @param {(msg: string) => void} [options.onError] 错误回调
 * @param {() => Promise<void> | void} [options.onSuccess] 上传完成后刷新
 * @param {boolean} [options.toast] 移动端用 toast 展示进度
 */
export function useRemoteUpload(space, getSecret, options = {}) {
  const {
    canUpload = () => true,
    onError,
    onSuccess,
    toast = false,
  } = options;

  const uploading = ref(false);
  const uploadStatus = ref("");

  function report(message) {
    if (toast) {
      showToast(message);
    } else {
      uploadStatus.value = message;
    }
  }

  function progressText(evt) {
    if (evt?.event === "Hashing") {
      return t("files.private.uploadHashing", {
        file: evt.file, index: evt.index + 1, total: evt.total,
      });
    }
    if (evt?.event === "Progress") {
      return t("files.private.uploadProgress", {
        file: evt.file, uploaded: evt.uploaded, total: evt.total,
      });
    }
    if (evt?.event === "Done") {
      return t("files.private.uploadDone", { file: evt.file });
    }
    return "";
  }

  async function onUpload(dirId) {
    if (uploading.value || !canUpload()) {
      return;
    }
    const secret = space === "secret" ? getSecret() : "";
    if (space === "secret" && !secret) {
      return;
    }

    const picked = await openFileDialog({ multiple: true, directory: false });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (!paths.length) {
      return;
    }

    uploading.value = true;
    if (onError) onError("");
    uploadStatus.value = "";
    try {
      await remoteUploadFiles(space, dirId || "0", paths, secret, (evt) => {
        const text = progressText(evt);
        if (text) report(text);
      });
      await onSuccess?.();
    } catch (e) {
      const message = errorText(e);
      if (onError) {
        onError(message);
      } else {
        toastError(message);
      }
    } finally {
      uploading.value = false;
      if (!toast) {
        setTimeout(() => { uploadStatus.value = ""; }, 2500);
      }
    }
  }

  function clearStatus() {
    uploadStatus.value = "";
  }

  return { uploading, uploadStatus, clearStatus, onUpload };
}
