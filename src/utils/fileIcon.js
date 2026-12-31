/**
 * 文件类型 → ScIcon 名称的统一映射。
 *
 * 服务端在「同步日志行」「远端条目」上返回 kind（见 FILE_KIND），
 * 优先按 kind 取图标；kind 缺失（0/NONE）时按后缀推断（在线用户规则优先，
 * 未命中回退服务端默认后缀表副本 defaultFileKinds.js），无匹配时返回 draft。
 */
import { FILE_KIND, FILE_TYPE } from "@/enums";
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

function iconByName(name) {
  return KIND_ICON[kindOfExt(name)] ?? "draft";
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
