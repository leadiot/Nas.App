/**
 * 同步相关文案工具。
 */
import { BOOLEAN, FREQUENCY, FREQUENCY_UNIT, SYNC_MODE } from "@/enums";
import { t } from "@/i18n";

const SYNC_MODE_TEXT = {
  [SYNC_MODE.UPLOAD]: "sync.direction.uploadOnly",
  [SYNC_MODE.DOWNLOAD]: "sync.direction.downloadOnly",
  [SYNC_MODE.BOTH]: "sync.direction.twoWay",
};

const FREQ_UNIT_KEYS = {
  [FREQUENCY_UNIT.SECOND]: "sync.unit.second",
  [FREQUENCY_UNIT.MINUTE]: "sync.unit.minute",
  [FREQUENCY_UNIT.HOUR]: "sync.unit.hour",
  [FREQUENCY_UNIT.DAY]: "sync.unit.day",
};

/** 同步方向枚举值转为可读文案。 */
export function syncModeText(value) {
  const key = SYNC_MODE_TEXT[value];
  return key ? t(key) : "—";
}

/** 同步策略（全量 / 增量）转为可读文案。 */
export function syncPolicyText(row) {
  return row?.inc === BOOLEAN.YES ? t("sync.policy.incremental") : t("sync.policy.full");
}

/**
 * 同步频次转为可读文案：实时 / 每隔5分 / 每到10时 / 手动。
 * 配置不完整时退化为频次类型本身，避免展示出无意义的数字。
 */
export function syncFrequencyText(row) {
  const feq = row?.feq;
  if (feq === FREQUENCY.REALTIME) return t("sync.feq.realtime");
  if (feq === FREQUENCY.MANUAL) return t("sync.feq.manual");

  const qty = Number(row?.feqQty);
  const unitKey = FREQ_UNIT_KEYS[row?.feqUom];
  if (!(qty >= 1) || !unitKey) {
    return feq === FREQUENCY.INTERVAL ? t("sync.feq.interval") : t("sync.feq.at");
  }

  const prefix = feq === FREQUENCY.INTERVAL ? t("sync.feq.interval") : t("sync.feq.at");
  return `${prefix}${qty}${t(unitKey)}`;
}
