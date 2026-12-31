import { FILE_KIND } from "@/enums";
import { kindOfExt } from "./fileTypeRules";

/** 把服务端 kind 映射为预览分流类型（image / audio / video / text）。 */
function previewKindOfKind(kind) {
  switch (Number(kind)) {
    case FILE_KIND.IMAGE:
      return "image";
    case FILE_KIND.AUDIO:
      return "audio";
    case FILE_KIND.VIDEO:
      return "video";
    case FILE_KIND.TEXT:
    case FILE_KIND.LOGS:
    case FILE_KIND.CODE:
    case FILE_KIND.OFFICE:
      return "text";
    default:
      return "";
  }
}

/**
 * 按服务端下发的 kind 判定预览分流类型，统一以 kind 为第一依据。
 * 仅当 kind=0（缺失）时，再按文件名后缀推断：优先在线用户规则，
 * 未命中回退服务端默认后缀表副本（defaultFileKinds.js），不依赖规则接口成功。
 */
export function mediaKind(kind, name) {
  const value = Number(kind ?? 0);
  const byKind = previewKindOfKind(value);
  if (byKind) {
    return byKind;
  }
  // 服务端已给出明确分类（如 Byte / Archive / Unknown）时不按后缀覆盖
  if (value !== 0) {
    return "";
  }
  return name ? previewKindOfKind(kindOfExt(name)) : "";
}
