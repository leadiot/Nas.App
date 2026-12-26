import { openUrl } from "@tauri-apps/plugin-opener";
import {
  remoteDownloadToCache,
  remoteShareCreate,
  remoteShareList,
  remoteShareRevoke,
  systemShareFile,
  systemShareText,
} from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";

const DAY = 24 * 60 * 60 * 1000;

/** 有效期预设：expireTime 为毫秒时间戳，0 表示永久。 */
export const EXPIRE_PRESETS = [
  { key: "day1", labelKey: "share.preset.day1", ms: DAY },
  { key: "day7", labelKey: "share.preset.day7", ms: 7 * DAY },
  { key: "day30", labelKey: "share.preset.day30", ms: 30 * DAY },
  { key: "forever", labelKey: "share.preset.forever", ms: 0 },
  { key: "custom", labelKey: "share.preset.custom", ms: 0 },
];

/** 与服务端 NasAppShareHelper.GetState 保持一致。 */
export const SHARE_STATE_LABEL_KEY = {
  1: "share.state.active",
  2: "share.state.expired",
  3: "share.state.usedUp",
  4: "share.state.revoked",
  5: "share.state.fileMissing",
};

export function stateLabelKey(state) {
  return SHARE_STATE_LABEL_KEY[state] || "share.state.fileMissing";
}

/** 复制分享链接；http 非安全上下文下 navigator.clipboard 不可用时回退 execCommand。 */
export async function copyShareLink(url) {
  if (!url) return;
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(url);
      return;
    }
  } catch {
    // 继续走兜底
  }
  const ta = document.createElement("textarea");
  ta.value = url;
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  ta.select();
  try {
    document.execCommand("copy");
  } finally {
    document.body.removeChild(ta);
  }
}

/** 用系统浏览器打开分享链接（不用 browser_open 内嵌窗口）。 */
export async function openShareLink(url) {
  if (!url) return;
  try {
    await openUrl(url);
  } catch {
    window.open(url, "_blank", "noopener");
  }
}

/** 按预设计算到期时间戳；自定义由弹窗直接传入毫秒时间戳。 */
export function expiryFromPreset(preset, customMs = 0) {
  if (preset === "custom") return customMs;
  const found = EXPIRE_PRESETS.find((item) => item.key === preset);
  return found ? (found.ms > 0 ? Date.now() + found.ms : 0) : 0;
}

export function createShare(resId, maxUses = 0, expireTime = 0, note = "") {
  return remoteShareCreate(String(resId), maxUses, expireTime, note);
}

/** 快速分享链接：按默认规则（不限次数、7 天有效、无备注）建链并拉起系统分享面板。 */
export async function shareLinkViaSystem(file) {
  if (!file?.id) return;
  const title = file.name || "";
  const created = await createShare(file.id, 0, expiryFromPreset("day7"), "");
  const url = created?.url;
  if (!url) return;
  if (await systemShareText(title, url)) return;
  if (navigator.share) {
    await navigator.share({ title, text: url, url });
    return;
  }
  await copyShareLink(url);
  showToast(t("share.hint.systemShareUnsupported"));
}

/** 快速分享文件本体：流式下载到应用缓存，再由 FileProvider 交给系统分享面板。 */
export async function shareFileViaSystem(file) {
  if (!file?.id) return;
  const title = file.name || "";
  const path = await remoteDownloadToCache(file.id, title);
  if (await systemShareFile(title, path)) return;
  throw new Error(t("share.hint.systemShareUnsupported"));
}

export function fetchShares(page = 1, limit = 50) {
  return remoteShareList(page, limit);
}

export function revokeShares(ids) {
  return remoteShareRevoke(ids);
}

export function formatVisits(item) {
  if (!item) return "—";
  if (!item.maxUses) return t("share.value.usesUnlimited", { used: item.visitCount || 0 });
  return t("share.value.uses", { used: item.visitCount || 0, max: item.maxUses });
}

export function formatShareTime(ms) {
  if (!ms) return "—";
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleString();
}

export function formatExpiry(ms) {
  if (!ms) return t("share.value.forever");
  return formatShareTime(ms);
}
