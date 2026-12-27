/**
 * 文件类型 → ScIcon 名称的统一映射。
 *
 * 服务端在「同步日志行」「远端条目」上返回 kind（见 FILE_KIND），
 * 优先按 kind 取图标；kind 缺失（0/NONE）时按文件名扩展名兜底，
 * 兜底分类与 src-tauri/src/sync/filter.rs 的 kind_of 保持一致。
 */
import { FILE_KIND, FILE_TYPE } from "@/enums";
import { mediaKind } from "./media";
import { kindOfExt } from "./fileTypeRules";

// 与文档库 DocLibraryView 的既有约定逐字一致：TEXT/LOGS/CODE 共用 description。
export const KIND_ICON = {
  [FILE_KIND.TEXT]: "description",
  [FILE_KIND.LOGS]: "description",
  [FILE_KIND.CODE]: "description",
  [FILE_KIND.IMAGE]: "image",
  [FILE_KIND.AUDIO]: "audio_file",
  [FILE_KIND.VIDEO]: "video_file",
  [FILE_KIND.OFFICE]: "article",
  [FILE_KIND.ARCHIVE]: "folder_zip",
};

// 兜底扩展名表，对齐 sync/filter.rs 的 kind_of（office 优先于 text，
// 因此 txt/md/csv 归 office，与服务端 kind=50 一致）。
const OFFICE_EXT = [
  "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "txt", "md", "rtf",
  "csv", "odt", "ods", "odp", "epub",
];
const ARCHIVE_EXT = ["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "cab"];

function iconByName(name) {
  const byRule = KIND_ICON[kindOfExt(name)];
  if (byRule) {
    return byRule;
  }
  const ext = String(name ?? "").split(".").pop()?.toLowerCase() ?? "";
  if (!ext) {
    return "draft";
  }
  if (OFFICE_EXT.includes(ext)) {
    return "article";
  }
  if (ARCHIVE_EXT.includes(ext)) {
    return "folder_zip";
  }
  const kind = mediaKind(name);
  if (kind === "image") {
    return "image";
  }
  if (kind === "audio") {
    return "audio_file";
  }
  if (kind === "video") {
    return "video_file";
  }
  if (kind === "text") {
    return "description";
  }
  return "draft";
}

/**
 * 取列表行的文件图标名：目录 → folder；优先服务端 kind，缺失按扩展名推断，未知 → draft。
 * 目录识别兼容两种标记：远端/搜索用 type（=FILE_TYPE.DIR），本地浏览用 isDir（布尔）。
 * @param {{type?:number, isDir?:boolean, kind?:number, name?:string}} row
 * @returns {string}
 */
export function fileIconName(row) {
  if (row?.type === FILE_TYPE.DIR || row?.isDir) {
    return "folder";
  }
  const byKind = KIND_ICON[Number(row?.kind)];
  if (byKind) {
    return byKind;
  }
  return iconByName(row?.name);
}
