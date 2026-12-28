import { accessHistoryAdd, remoteDownloadUrl, remoteMediaUrl, syncFolderList } from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { setMobileTitle } from "@/mobileNav";
import { isMobile } from "@/platform";
import { goTo } from "@/navigate";
import { errorText } from "@/utils/format";
import { mediaKind } from "@/utils/media";
import { openFilePreview, VIEWER_PAGE_KEYS } from "./filePreview";

const TEXT_KINDS = new Set([30, 31, 32]);

/**
 * 把同步根与虚拟相对路径拼成本地路径。
 *
 * 台账里的路径是 `nas:/a/b`（固定正斜杠），Windows 的同步根可能是 `D:\Nas`，
 * 直接拼会得到 `D:\Nas/a/b` 这种混合分隔符。这里按根路径的风格统一转换：
 * 盘符根或已含反斜杠的根用反斜杠，其余（含 Android 共享存储）用正斜杠。
 */
export function joinLocalPath(root, relative) {
  const base = String(root ?? "").replace(/[\\/]+$/, "");
  const parts = String(relative ?? "")
    .replace(/^nas:\//i, "")
    .split(/[\\/]+/)
    .filter(Boolean);
  const separator = /^[A-Za-z]:$/.test(base) || base.includes("\\") ? "\\" : "/";
  if (!base) {
    return parts.join(separator);
  }
  return parts.length ? `${base}${separator}${parts.join(separator)}` : base;
}

/** 同步日志里的相对路径拼上同步目录的本地根路径，对齐原生的 getNativePath。 */
export function resolveLocalPath(relative, folderId, folders = []) {
  const text = String(relative ?? "")
    .replace(/^nas:\//i, "")
    .replace(/^[/\\]+/, "");
  if (!text) {
    return "";
  }
  if (!folderId || folderId === "0") {
    return text;
  }
  const folder = folders.find((item) => String(item.id) === String(folderId));
  return joinLocalPath(folder?.localPath, text);
}

export function normalizeKind(kind, name) {
  const value = Number(kind ?? 0);
  if (TEXT_KINDS.has(value)) {
    return "text";
  }
  if (value === 41) return "image";
  if (value === 42) return "audio";
  if (value === 43) return "video";
  return mediaKind(name);
}

/** 记录一次文件访问，供文档库与同步文件列表复用。 */
export async function recordAccess(input) {
  try {
    await accessHistoryAdd({
      resType: input.resType ?? 0,
      resId: String(input.resId ?? ""),
      kind: Number(input.kind ?? 0),
      name: String(input.name ?? ""),
      path: String(input.path ?? ""),
      realPath: String(input.realPath ?? ""),
    });
  } catch {
    // 历史写入失败不影响打开文件
  }
}

/**
 * 打开首页/搜索页中的条目：本地文件直接读路径，远端文件经 Rust 代理取内容或预览地址。
 * 移动端四类文件跳独立查看器页面；桌面端预览一律走 FilePreviewOverlay 弹层，此处只记录访问历史
 * 并对不支持类型给出提示，不再打开「文件预览」标签页。无论成功与否都写入访问历史。
 */
export async function openHomeFile(item, folders = []) {
  const kind = normalizeKind(item.kind, item.name);
  const viewer = VIEWER_PAGE_KEYS[kind];
  const isRemote = Number(item.resType ?? 0) === 1 || Boolean(item.resId);
  const realPath = String(item.realPath ?? "");
  const relativePath = String(item.path ?? "");
  let path = realPath || relativePath;

  if (viewer) {
    // 远端媒体取流式地址；文本内容不在此预取，统一交给查看器激活时按 local/resId 懒加载。
    try {
      if (isRemote && item.resId && kind !== "text") {
        if (kind === "image") {
          path = await remoteMediaUrl(String(item.resId));
        } else {
          // 音视频与原生一致使用 Df 下载地址，Vf 只用于图片预览。
          path = await remoteDownloadUrl(String(item.resId));
        }
      }
    } catch (error) {
      showToast(errorText(error), "error");
    }
  }

  try {
    await accessHistoryAdd({
      resType: isRemote ? 1 : 0,
      resId: isRemote ? String(item.resId ?? "") : "",
      kind: Number(item.kind ?? 0),
      name: String(item.name ?? path ?? ""),
      path: relativePath,
      realPath: isRemote ? String(item.resId ?? "") : path,
    });
  } catch {
    // 历史写入失败不影响打开文件
  }

  if (!viewer) {
    showToast(t("doc.base.unsupported"));
    return;
  }

  // 桌面端由 useFilePreview + FilePreviewOverlay 弹层接管，此处不得再开标签页
  if (!isMobile()) {
    return;
  }

  setMobileTitle(item.name);
  openFilePreview({
    ...item,
    kind,
    path,
    photoPath: relativePath,
    name: item.name,
    resId: isRemote ? String(item.resId ?? "") : "",
    local: !isRemote,
  });
  goTo(viewer);
}

/** 加载同步目录映射，供最近更新列表解析本地路径。 */
export async function loadFolderMap() {
  try {
    const list = await syncFolderList(1, 0);
    return Array.isArray(list?.items) ? list.items : Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}
