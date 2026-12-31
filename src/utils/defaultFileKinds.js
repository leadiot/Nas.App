import { FILE_KIND } from "@/enums";

/**
 * 服务端默认「后缀 → kind」规则副本，逐字复制自 Nas.Net/Nas.Server/NasHelper.cs::Rules。
 * 仅在文件行 kind=0（缺失）时用于兜底推断；后台用户自定义规则（/Api/ScmResExt/List）
 * 优先于本表，本表保证规则接口异常或无快照时仍与服务端默认分类一致。
 */
const DEFAULT_RULES = [
  [FILE_KIND.BYTE, [
    "bin", "dat", "apk", "exe"
  ]],
  [FILE_KIND.TEXT, [
    "txt", "log", "ini", "json", "md", "markdown", "conf", "toml", "env", "properties", "tsv"
  ]],
  [FILE_KIND.IMAGE, [
    "png", "jpg", "jpeg", "jpe", "jp2", "webp", "svg", "bmp", "gif", "tiff", "tif",
    "heic", "heif", "ai", "eps", "cdr", "ico", "psd", "avif", "raw"
  ]],
  [FILE_KIND.AUDIO, [
    "wav", "flac", "ape", "m4a", "aiff", "aif", "mp3", "aac", "ogg", "wma",
    "amr", "mid", "midi", "dsf", "dff"
  ]],
  [FILE_KIND.VIDEO, [
    "mp4", "mkv", "avi", "mov", "flv", "webm", "m3u8", "wmv", "ts",
    "3gp", "vob", "rmvb", "rm", "mpeg", "mpg", "m4v"
  ]],
  [FILE_KIND.OFFICE, [
    "doc", "docx", "wps", "wpt", "pdf", "odt", "xls", "xlsx", "csv", "et", "ett",
    "ods", "ppt", "pptx", "dps", "dot", "odp", "vsx", "vsdx", "draw", "xmind", "rtf", "epub"
  ]],
  [FILE_KIND.ARCHIVE, [
    "zip", "rar", "7z", "gz", "tgz", "tar", "bz", "bz2", "dmg", "cab", "iso",
    "lzma", "zipx", "arc", "jar", "war", "gzip", "bzip", "bzip2", "xz"
  ]],
  [FILE_KIND.CODE, [
    "py", "js", "mjs", "cjs", "php", "php5", "phtml", "sh", "bash", "zsh",
    "c", "h", "cpp", "cc", "cxx", "hpp", "cs", "java", "go", "html", "htm",
    "css", "scss", "sass", "less", "vue", "jsx", "tsx", "sql", "yml", "yaml",
    "xml", "rb", "swift", "kt", "kts", "rs", "ps1", "bat"
  ]],
];

export const DEFAULT_EXT_KINDS = new Map(
  DEFAULT_RULES.flatMap(([kind, codecs]) => codecs.map((codec) => [codec, kind])),
);

/** 提取小写后缀（与服务端 Normalize 对齐）；无后缀返回空串。 */
export function extOf(name) {
  const text = String(name ?? "").trim();
  const ext = text.split(".").pop()?.toLowerCase().replace(/^\./, "");
  if (!ext || ext === text.toLowerCase()) {
    return "";
  }
  return ext;
}
