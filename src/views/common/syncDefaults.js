import { FILE_KIND } from "@/enums";

// 新建同步目录的默认排除项：系统 / 软件自动生成的垃圾文件，没有同步价值。
// 隐藏文件（"." 前缀）、.nas 与 lost+found 由后端扫描固定跳过，不要写在这里。
// 与 src-tauri/src/sync/filter.rs 单测里的默认名单保持一致。
export const DEFAULT_EXCLUDE_EXTS = "tmp;temp;swp;log;lnk";
export const DEFAULT_EXCLUDE_DOCS = "thumbs.db;desktop.ini;ehthumbs.db;~$*;*.part";
export const DEFAULT_EXCLUDE_DIRS = ".thumbnails";

// 规则助手按文件分类生成规则时使用；这里只负责生成过滤规则，不参与服务端 kind 分类。
// 列表比旧 include/exclude 迁移映射更完整，便于助手覆盖常见文件类型。
export const FILE_KIND_EXTS = {
  [FILE_KIND.TEXT]: [
    "txt", "text", "md", "markdown", "csv", "tsv", "rst", "adoc",
  ],
  [FILE_KIND.CODE]: [
    "c", "h", "cpp", "hpp", "cc", "cxx", "cs", "java", "kt", "kts", "scala", "go", "rs",
    "py", "pyw", "js", "mjs", "cjs", "jsx", "ts", "tsx", "vue", "svelte", "html", "htm",
    "css", "scss", "sass", "less", "php", "rb", "swift", "m", "mm", "lua", "pl", "sh",
    "bash", "zsh", "ps1", "bat", "cmd", "sql", "json", "jsonl", "xml", "yaml", "yml",
    "toml", "ini", "conf", "config", "properties", "env", "gradle", "cmake", "mk",
  ],
  [FILE_KIND.IMAGE]: [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif",
    "svg", "ico", "raw", "cr2", "cr3", "nef", "arw", "dng", "psd",
  ],
  [FILE_KIND.AUDIO]: [
    "mp3", "wav", "flac", "aac", "ogg", "oga", "opus", "m4a", "m4b", "wma", "ape",
    "amr", "aif", "aiff", "mid", "midi",
  ],
  [FILE_KIND.VIDEO]: [
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "ts", "m4v", "mpg", "mpeg",
    "3gp", "rmvb", "rm", "vob", "m2ts",
  ],
  [FILE_KIND.OFFICE]: [
    "doc", "docx", "docm", "xls", "xlsx", "xlsm", "xlsb", "ppt", "pptx", "pptm",
    "pdf", "rtf", "odt", "ods", "odp", "epub",
  ],
  [FILE_KIND.ARCHIVE]: [
    "zip", "rar", "7z", "tar", "tgz", "gz", "bz2", "xz", "zst", "lz", "lzma", "iso", "cab",
  ],
  // 临时文件：编辑器交换文件、下载中间文件与分片残留。
  [FILE_KIND.TEMP]: [
    "tmp", "temp", "swp", "swo", "swn", "part", "crdownload", "download",
    "dcc", "!ut", "!qb", "tmp~", "~tmp",
  ],
  // 日志文件：运行日志与轮转 / 崩溃记录。
  [FILE_KIND.LOGS]: [
    "log", "logs", "log.*", "out", "err", "trace", "pid", "journal", "evtx", "etl",
  ],
  // 备份文件：手工备份、旧版本与数据库转储。
  [FILE_KIND.BACKUP]: [
    "bak", "backup", "bkp", "bck", "old", "orig", "sav", "save", "dump", "snapshot",
    "sql.gz", "db.bak",
  ],
};
