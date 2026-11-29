import { accessHistoryAdd, remoteDownloadUrl, remoteMediaUrl, remoteText, syncFolderList, textRead } from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { setMobileTitle } from "@/mobileNav";
import { goTo } from "@/navigate";
import { mediaKind } from "@/utils/media";
import { openFilePreview, VIEWER_PAGE_KEYS } from "./filePreview";

const TEXT_KINDS = new Set([30, 31, 32]);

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
  const root = String(folder?.localPath ?? "").replace(/[/\\]+$/, "");
  return root ? `${root}/${text}` : text;
}

function normalizeKind(kind, name) {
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
 * 与文档库保持一致：四类文件跳独立查看器，其它类型提示不支持；无论成功与否都写入访问历史。
 */
export async function openHomeFile(item, folders = []) {
  const kind = normalizeKind(item.kind, item.name);
  const viewer = VIEWER_PAGE_KEYS[kind];
  const isRemote = Number(item.resType ?? 0) === 1 || Boolean(item.resId);
  const realPath = String(item.realPath ?? "");
  const relativePath = String(item.path ?? "");
  let path = realPath || relativePath;
  let content = "";

  if (viewer) {
    try {
      if (isRemote && item.resId) {
        if (kind === "text") {
          content = (await remoteText(String(item.resId))) || "";
        } else if (kind === "image") {
          path = await remoteMediaUrl(String(item.resId));
        } else {
          // 音视频与原生一致使用 Df 下载地址，Vf 只用于图片预览。
          path = await remoteDownloadUrl(String(item.resId));
        }
      } else if (kind === "text" && path) {
        content = (await textRead(path)) || "";
      }
    } catch (error) {
      showToast(String(error), "error");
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
    showToast(t("doc.unsupported"));
    return;
  }

  setMobileTitle(item.name);
  openFilePreview({ kind, path, name: item.name, content, local: !isRemote });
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
