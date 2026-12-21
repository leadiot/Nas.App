/**
 * 同步日志的筛选选项与展示文案表：桌面 / 移动端日志页共用，
 * 值来自 enums.js，label 为 i18n key，渲染时再翻译。
 */
import { DIRECTION, HANDLE, OPT, RESULT } from "@/enums";

export const dirOptions = [
  { value: DIRECTION.UPLOAD, label: "common.action.upload" },
  { value: DIRECTION.DOWNLOAD, label: "common.action.download" },
];

export const optOptions = [
  { value: OPT.DELETE, label: "common.action.delete" },
  { value: OPT.RESTORE, label: "sync.logs.optRestore" },
  { value: OPT.CREATE, label: "common.action.create" },
  { value: OPT.CHANGE, label: "sync.logs.optModify" },
  { value: OPT.RENAME, label: "common.action.rename" },
  { value: OPT.MOVE, label: "sync.logs.optMove" },
  { value: OPT.COPY, label: "common.action.copy" },
  { value: OPT.COMPRESS, label: "sync.logs.optCompress" },
  { value: OPT.EXTRACT, label: "sync.logs.optExtract" },
  { value: OPT.SHARE, label: "common.action.share" },
  { value: OPT.UNSHARE, label: "sync.logs.optUnshare" },
  { value: OPT.PRIVATE, label: "sync.logs.optPrivate" },
  { value: OPT.UNPRIVATE, label: "sync.logs.optUnprivate" },
];

export const handleOptions = [
  { value: HANDLE.PENDING, label: "sync.logs.handlePending" },
  { value: HANDLE.PAUSED, label: "sync.logs.handlePaused" },
  { value: HANDLE.RUNNING, label: "sync.logs.handleRunning" },
  { value: HANDLE.DONE, label: "common.state.done" },
];

export const resultOptions = [
  { value: RESULT.FAILURE, label: "sync.logs.resultFailed" },
  { value: RESULT.SUCCESS, label: "sync.logs.resultSuccess" },
];

export const DIR_TEXT = {
  [DIRECTION.UPLOAD]: "common.action.upload",
  [DIRECTION.DOWNLOAD]: "common.action.download",
};

export const OPT_TEXT = Object.fromEntries(
  optOptions.map((item) => [item.value, item.label]),
);

export const HANDLE_TEXT = Object.fromEntries(
  handleOptions.map((item) => [item.value, item.label]),
);

export const RESULT_TEXT = {
  [RESULT.NONE]: "sync.logs.resultDefault",
  [RESULT.FAILURE]: "sync.logs.resultFailed",
  [RESULT.SUCCESS]: "sync.logs.resultSuccess",
};
