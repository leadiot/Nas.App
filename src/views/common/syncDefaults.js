// 新建同步目录的默认排除项：系统 / 软件自动生成的垃圾文件，没有同步价值。
// 隐藏文件（"." 前缀）、.nas 与 lost+found 由后端扫描固定跳过，不要写在这里。
// 与 src-tauri/src/sync/filter.rs 单测里的默认名单保持一致。
export const DEFAULT_EXCLUDE_EXTS = "tmp;temp;swp;log;lnk";
export const DEFAULT_EXCLUDE_DOCS = "thumbs.db;desktop.ini;ehthumbs.db;~$*;*.part";
