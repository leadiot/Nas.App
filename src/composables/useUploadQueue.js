// 上传队列：确认页数据（名称/大小/校验状态）、每文件与整批百分比、取消。
// Rust 侧事件：Hashing{size} / Progress{uploaded,total,size,uploadedBytes} / Done{id,size}。
import { reactive } from "vue";
import { remoteUploadCancel, remoteUploadFiles, remoteUploadStat } from "@/api";
import { API_STATE } from "@/enums";
import { t } from "@/i18n";
import { errorState, errorText, isUnauthorized } from "@/utils/format";
import { REMOTE_SPACES } from "@/composables/useRemoteCapabilities";

export const UPLOAD_PHASE = Object.freeze({
  CONFIRM: "confirm",
  RUNNING: "running",
  DONE: "done",
});

export const UPLOAD_ITEM_STATUS = Object.freeze({
  PENDING: "pending",
  HASHING: "hashing",
  UPLOADING: "uploading",
  DONE: "done",
  ERROR: "error",
  SKIPPED: "skipped",
  CANCELED: "canceled",
});

const EVENT = Object.freeze({
  HASHING: "Hashing",
  PROGRESS: "Progress",
  DONE: "Done",
  SKIPPED: "Skipped",
});

function makeUploadId() {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `upload-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

/**
 * @param {string} space devices / public / secret
 * @param {() => string} getSecret 私密令牌读取函数
 * @param {Object} options
 * @param {() => Promise<void> | void} [options.onSuccess] 整批上传完成后的刷新
 * @param {(msg: string) => void} [options.onError] 校验 / 上传失败回调
 * @param {() => void} [options.onUnauthorized] 鉴权或私密令牌失效回调
 */
export function useUploadQueue(space, getSecret, options = {}) {
  const { onSuccess, onError, onUnauthorized } = options;

  const state = reactive({
    visible: false,
    phase: UPLOAD_PHASE.CONFIRM,
    items: [],
    total: 0,
    uploaded: 0,
    percent: 0,
    overwrite: false,
    busy: false,
    message: "",
    notice: "",
    open,
    start,
    cancel,
    close,
  });

  let uploadId = "";
  let dirId = "0";
  let pending = [];

  function recompute() {
    const uploaded = state.items.reduce(
      (sum, item) => sum + Math.min(item.uploadedBytes || 0, item.size || 0), 0);
    state.uploaded = uploaded;
    state.percent = state.total > 0
      ? Math.min(100, Math.round((uploaded / state.total) * 100))
      : 0;
  }

  /** 打开确认弹窗：先批量校验本地文件（名称 / 大小 / 2 GB 上限）。 */
  async function open(paths, target = {}) {
    if (state.busy) {
      return false;
    }
    dirId = String(target.dirId || "0");
    if (!Array.isArray(paths) || !paths.length) {
      return false;
    }

    let rows = [];
    try {
      rows = await remoteUploadStat(paths);
    } catch (e) {
      onError?.(errorText(e));
      return false;
    }
    if (!rows.length) {
      return false;
    }

    state.items = rows.map((row) => ({
      path: row.path,
      name: row.name,
      size: Number(row.size) || 0,
      issue: row.state || "",
      status: row.state ? UPLOAD_ITEM_STATUS.SKIPPED : UPLOAD_ITEM_STATUS.PENDING,
      uploadedBytes: 0,
    }));
    state.total = state.items
      .filter((item) => !item.issue)
      .reduce((sum, item) => sum + item.size, 0);
    state.uploaded = 0;
    state.percent = 0;
    state.overwrite = false;
    state.message = "";
    state.notice = "";
    state.phase = UPLOAD_PHASE.CONFIRM;
    state.visible = true;
    return true;
  }

  function report(evt) {
    const item = pending[evt?.index];
    if (!item) {
      return;
    }
    if (evt.event === EVENT.HASHING) {
      item.status = UPLOAD_ITEM_STATUS.HASHING;
      if (evt.size) {
        item.size = Number(evt.size) || item.size;
      }
      recompute();
      return;
    }
    if (evt.event === EVENT.PROGRESS) {
      item.status = UPLOAD_ITEM_STATUS.UPLOADING;
      item.uploadedBytes = Number(evt.uploadedBytes) || 0;
      recompute();
      return;
    }
    if (evt.event === EVENT.DONE) {
      item.status = UPLOAD_ITEM_STATUS.DONE;
      item.uploadedBytes = item.size;
      recompute();
      return;
    }
    if (evt.event === EVENT.SKIPPED) {
      // 同名且未开启覆盖：服务端跳过该文件，同批其它文件继续
      item.status = UPLOAD_ITEM_STATUS.SKIPPED;
      item.issue = evt.state || API_STATE.DUPLICATE;
      item.uploadedBytes = 0;
      recompute();
    }
  }

  /** 开始上传（确认后执行），Rust 侧按文件顺序逐个完成。 */
  async function start() {
    if (state.busy) {
      return;
    }
    pending = state.items.filter((item) => !item.issue);
    if (!pending.length) {
      state.message = t("files.upload.noValid");
      return;
    }

    const secret = space === REMOTE_SPACES.SECRET ? (getSecret?.() || "") : "";
    if (space === REMOTE_SPACES.SECRET && !secret) {
      onUnauthorized?.();
      return;
    }

    state.busy = true;
    state.message = "";
    state.notice = "";
    state.phase = UPLOAD_PHASE.RUNNING;
    uploadId = makeUploadId();

    try {
      await remoteUploadFiles(space, dirId, pending.map((item) => item.path),
        secret, report, state.overwrite, uploadId);
      const skipped = pending.filter((item) => item.status === UPLOAD_ITEM_STATUS.SKIPPED).length;
      if (skipped) {
        state.notice = t("files.upload.skippedNote", { count: skipped });
      }
      state.phase = UPLOAD_PHASE.DONE;
      await onSuccess?.();
    } catch (e) {
      // 失败 / 取消都落到结束态，由用户关闭弹层（避免停留在一个无法退出的进行态）
      state.phase = UPLOAD_PHASE.DONE;
      const key = errorState(e);
      if (key === API_STATE.UPLOAD_CANCELED) {
        for (const item of pending) {
          if (item.status !== UPLOAD_ITEM_STATUS.DONE) {
            item.status = UPLOAD_ITEM_STATUS.CANCELED;
          }
        }
        state.message = t(API_STATE.UPLOAD_CANCELED);
      } else if (key === API_STATE.SECRET_LOCKED || isUnauthorized(e)) {
        state.message = errorText(e);
        onUnauthorized?.();
      } else {
        const current = pending.find((item) =>
          item.status === UPLOAD_ITEM_STATUS.UPLOADING || item.status === UPLOAD_ITEM_STATUS.HASHING);
        if (current) {
          current.status = UPLOAD_ITEM_STATUS.ERROR;
        }
        state.message = errorText(e);
      }
    } finally {
      state.busy = false;
      uploadId = "";
    }
  }

  /** 请求取消：已传分片保留在服务端，重传走断点续传。 */
  async function cancel() {
    if (!uploadId) {
      return;
    }
    try {
      await remoteUploadCancel(uploadId);
    } catch {
      // 任务可能已结束，忽略取消失败
    }
  }

  function close() {
    if (state.busy) {
      return;
    }
    state.visible = false;
    state.phase = UPLOAD_PHASE.CONFIRM;
    state.items = [];
    state.total = 0;
    state.uploaded = 0;
    state.percent = 0;
    state.overwrite = false;
    state.message = "";
    state.notice = "";
    pending = [];
  }

  return state;
}
