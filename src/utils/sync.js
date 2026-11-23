/**
 * 同步相关文案工具。
 */
import { SYNC_MODE } from "@/enums";
import { t } from "@/i18n";

const SYNC_MODE_TEXT = {
  [SYNC_MODE.UPLOAD]: "sync.direction.uploadOnly",
  [SYNC_MODE.DOWNLOAD]: "sync.direction.downloadOnly",
  [SYNC_MODE.BOTH]: "sync.direction.twoWay",
};

/** 同步方向枚举值转为可读文案。 */
export function syncModeText(value) {
  const key = SYNC_MODE_TEXT[value];
  return key ? t(key) : "—";
}
