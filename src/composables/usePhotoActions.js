/**
 * 相册动作口径（无界面代码）：自建相册 CRUD、加入/移出相册、批量软删、
 * 设为壁纸、解析结果格式化。确认文案与提示统一在此集中，避免双端漂移。
 */
import {
  photoAlbumAdd,
  photoAlbumDetails,
  photoAlbumCreate,
  photoAlbumDelete,
  photoAlbumRemove,
  photoAlbumRemoveRes,
  photoAlbumRename,
  photoFaceGroupRename,
  remoteDelete,
  setWallpaper,
} from "@/api";
import { toastError, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

async function run(action, successKey, successParams) {
  try {
    await action();
    if (successKey) {
      toastSuccess(t(successKey, successParams));
    }
    return true;
  } catch (e) {
    toastError(errorText(e));
    return false;
  }
}

/** 解析状态角标：handle 4 = Done，result 2 = Success（见 Nas.Net ImageAnalysisService）。 */
export function photoParseStatus(item) {
  if (!item?.handle) {
    return "";
  }
  if (item.handle !== 4) {
    return "processing";
  }
  if (item.result > 2) {
    return "failed";
  }
  return "";
}

/** 解析 exif_json 字符串为可读的 EXIF 条目；覆盖服务端 ExifData 全部标量字段并兼容常见别名。 */
export function parseExifFields(exifJson) {
  const text = String(exifJson ?? "").trim();
  if (!text) {
    return [];
  }
  let obj;
  try {
    obj = JSON.parse(text);
  } catch {
    return [{ label: "EXIF", value: text.slice(0, 200) }];
  }
  if (!obj || typeof obj !== "object" || Array.isArray(obj)) {
    return [];
  }

  const byLower = new Map(Object.entries(obj).map(([key, value]) => [key.toLowerCase(), value]));
  const fields = [];
  const usedKeys = new Set();
  const usedLabels = new Set();
  const mapping = [
    ["Make", "photo.info.cameraMake"],
    ["Model", "photo.info.cameraModel"],
    ["LensModel", "photo.info.lensModel"],
    ["DateTimeOriginal", "photo.info.shootTime"],
    ["DateTimeDigitized", "photo.info.digitizedTime"],
    ["DateTime", "photo.info.exifTime"],
    ["FNumber", "photo.info.aperture"],
    ["ExposureTime", "photo.info.exposure"],
    ["ISO", "photo.info.iso"],
    ["ISOSpeedRatings", "photo.info.iso"],
    ["FocalLength", "photo.info.focalLength"],
    ["Orientation", "photo.info.orientation"],
    ["ImageWidth", "photo.info.imageWidth"],
    ["ImageHeight", "photo.info.imageHeight"],
    ["Software", "photo.info.software"],
    ["Artist", "photo.info.artist"],
    ["Copyright", "photo.info.copyright"],
  ];
  for (const [raw, labelKey] of mapping) {
    const key = raw.toLowerCase();
    if (usedLabels.has(labelKey)) {
      continue;
    }
    const value = byLower.get(key);
    if (value === undefined || value === null || value === "" || typeof value === "object") {
      continue;
    }
    usedKeys.add(key);
    usedLabels.add(labelKey);
    fields.push({ label: t(labelKey), value: String(value) });
  }

  // 未知标量字段兜底展示，跳过 Gps 等对象与曝光分数分子/分母的内部字段。
  const skip = new Set(["exposuretimenumerator", "exposuretimedenominator"]);
  for (const [key, value] of Object.entries(obj)) {
    const lower = key.toLowerCase();
    if (usedKeys.has(lower) || skip.has(lower) || value === null || value === undefined || value === "") {
      continue;
    }
    if (typeof value === "object") {
      continue;
    }
    fields.push({ label: key, value: String(value) });
  }
  return fields;
}

/** 组装详细地点文本；没有逆地址结果时返回空串。 */
export function photoLocationText(item) {
  if (!item) {
    return "";
  }
  return [item.country, item.province, item.city, item.address, item.location]
    .map((part) => String(part ?? "").trim())
    .filter((part, index, all) => part && all.indexOf(part) === index)
    .join(" ");
}

/** 文件名（保留扩展名，用于查看详情与壁纸命名）。 */
export function photoName(item) {
  return String(item?.name ?? "").split(/[\\/]/).pop() || "";
}

export function usePhotoActions() {
  function createAlbum(namec) {
    return run(() => photoAlbumCreate(namec), "photo.notice.albumCreated");
  }

  function renameAlbum(id, namec) {
    return run(() => photoAlbumRename(id, namec), "photo.notice.albumRenamed");
  }

  function deleteAlbum(id) {
    return run(() => photoAlbumDelete([String(id)]), "photo.notice.albumDeleted");
  }

  function renameFaceGroup(id, namec) {
    return run(() => photoFaceGroupRename(id, namec), "photo.notice.faceRenamed");
  }

  /** 加入相册：服务端 namec 必填，按 resId + headerId 去重；已存在的照片自动跳过。 */
  function addToAlbum(headerId, resIds, namec) {
    const ids = [...new Set(resIds.map(String).filter(Boolean))];
    if (!headerId || !ids.length) {
      return Promise.resolve(false);
    }
    return run(
      async () => {
        let existing = new Set();
        try {
          const details = await photoAlbumDetails(headerId);
          existing = new Set(
            (details ?? []).map((item) => String(item?.resId ?? item?.res_id ?? "")).filter(Boolean),
          );
        } catch {
          // 预查失败不阻断加入，由服务端幂等兜底
        }
        for (const resId of ids) {
          if (existing.has(resId)) {
            continue;
          }
          await photoAlbumAdd(headerId, resId, namec || "");
        }
      },
      "photo.notice.added",
      { name: String(namec || "").trim() || String(headerId) },
    );
  }

  /**
   * 移出相册：优先用反查 detail.id 的安全命令，失败时回退显式 detailIds。
   * 只解除关联，不删除原文件。
   */
  function removeFromAlbum(headerId, resIds, detailIds = null) {
    const ids = [...new Set(resIds.map(String).filter(Boolean))];
    if (!ids.length) {
      return Promise.resolve(false);
    }
    return run(async () => {
      if (headerId) {
        await photoAlbumRemoveRes(headerId, ids);
      } else if (detailIds?.length) {
        await photoAlbumRemove(detailIds);
      }
    }, "photo.notice.removed");
  }

  /** 软删原文件进回收站（统一 remoteDelete，不传 space）。 */
  function deletePhotos(resIds) {
    const ids = [...new Set(resIds.map(String).filter(Boolean))];
    if (!ids.length) {
      return Promise.resolve(false);
    }
    return run(() => remoteDelete(ids), "photo.notice.deleted");
  }

  /** 设为壁纸：按 resId 下载到临时目录后设置（沿用既有例外）。 */
  function applyWallpaper(resId, name) {
    if (!resId) {
      return Promise.resolve(false);
    }
    return run(() => setWallpaper(String(resId), name || ""), "photo.notice.wallpaper");
  }

  return {
    createAlbum,
    renameAlbum,
    deleteAlbum,
    renameFaceGroup,
    addToAlbum,
    removeFromAlbum,
    deletePhotos,
    applyWallpaper,
  };
}
