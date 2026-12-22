import { FILE_KIND } from "@/enums";

// 新建同步目录的默认排除项：系统 / 软件自动生成的垃圾文件，没有同步价值。
// 隐藏文件（"." 前缀）、.nas 与 lost+found 由后端扫描固定跳过，不要写在这里。
// 与 src-tauri/src/sync/filter.rs 单测里的默认名单保持一致。
export const DEFAULT_EXCLUDE_EXTS = "tmp;temp;swp;log;lnk";
export const DEFAULT_EXCLUDE_DOCS = "thumbs.db;desktop.ini;ehthumbs.db;~$*;*.part";

// 规则助手按文件分类生成规则时使用；与 filter.rs 的 extensions_for_kind 保持一致。
export const FILE_KIND_EXTS = {
  [FILE_KIND.IMAGE]: [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "svg", "ico", "raw",
  ],
  [FILE_KIND.AUDIO]: ["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma", "ape", "amr"],
  [FILE_KIND.VIDEO]: [
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "ts", "m4v", "mpg", "mpeg",
  ],
  [FILE_KIND.OFFICE]: [
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "txt", "md", "rtf", "csv",
    "odt", "ods", "odp", "epub",
  ],
  [FILE_KIND.ARCHIVE]: ["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "cab"],
};
