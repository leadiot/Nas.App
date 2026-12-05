/**
 * 同步日志的筛选选项与展示文案表：桌面 / 移动端日志页共用，
 * 值来自 enums.js，label 为 i18n key，渲染时再翻译。
 */
import { DIRECTION, HANDLE, OPT, RESULT } from "@/enums";

export const dirOptions = [
  { value: DIRECTION.UPLOAD, label: "common.upload" },
  { value: DIRECTION.DOWNLOAD, label: "common.download" },
];

export const optOptions = [
  { value: OPT.DELETE, label: "common.delete" },
  { value: OPT.RESTORE, label: "sync.logs.opt.restore" },
  { value: OPT.CREATE, label: "sync.logs.opt.create" },
  { value: OPT.CHANGE, label: "sync.logs.opt.modify" },
  { value: OPT.RENAME, label: "sync.logs.opt.rename" },
  { value: OPT.MOVE, label: "sync.logs.opt.move" },
  { value: OPT.COPY, label: "sync.logs.opt.copy" },
  { value: OPT.COMPRESS, label: "sync.logs.opt.compress" },
  { value: OPT.EXTRACT, label: "sync.logs.opt.extract" },
  { value: OPT.SHARE, label: "sync.logs.opt.share" },
  { value: OPT.UNSHARE, label: "sync.logs.opt.unshare" },
  { value: OPT.PRIVATE, label: "sync.logs.opt.private" },
  { value: OPT.UNPRIVATE, label: "sync.logs.opt.unprivate" },
];

export const handleOptions = [
  { value: HANDLE.PENDING, label: "sync.logs.handle.pending" },
  { value: HANDLE.PAUSED, label: "sync.logs.handle.paused" },
  { value: HANDLE.RUNNING, label: "sync.logs.handle.running" },
  { value: HANDLE.DONE, label: "sync.logs.handle.done" },
];

export const resultOptions = [
  { value: RESULT.FAILURE, label: "sync.logs.result.failed" },
  { value: RESULT.SUCCESS, label: "sync.logs.result.success" },
];

export const DIR_TEXT = {
  [DIRECTION.UPLOAD]: "common.upload",
  [DIRECTION.DOWNLOAD]: "common.download",
};

export const OPT_TEXT = Object.fromEntries(
  optOptions.map((item) => [item.value, item.label]),
);

export const HANDLE_TEXT = Object.fromEntries(
  handleOptions.map((item) => [item.value, item.label]),
);

export const RESULT_TEXT = {
  [RESULT.NONE]: "sync.logs.result.default",
  [RESULT.FAILURE]: "sync.logs.result.failed",
  [RESULT.SUCCESS]: "sync.logs.result.success",
};
