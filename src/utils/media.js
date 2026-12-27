import { serverPreviewKind } from "./fileTypeRules";

/** 内置预览支持的扩展名分类，桌面与移动端共用（服务端规则未命中时兜底）。 */
export const IMAGE_EXT = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];
export const AUDIO_EXT = ["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma"];
export const VIDEO_EXT = ["mp4", "mkv", "webm", "mov", "avi", "flv", "wmv", "m4v"];
export const TEXT_EXT = [
  "txt", "md", "markdown", "json", "js", "mjs", "cjs", "ts", "tsx", "jsx",
  "css", "scss", "less", "html", "htm", "xml", "yml", "yaml", "ini", "conf",
  "log", "csv", "tsv", "py", "rs", "go", "java", "kt", "c", "h", "cpp", "hpp",
  "cs", "sh", "bash", "ps1", "bat", "sql", "toml", "env", "properties", "vue",
];

export function mediaKind(name) {
  const byRule = serverPreviewKind(name);
  if (byRule) {
    return byRule;
  }
  const ext = String(name ?? "").split(".").pop()?.toLowerCase() ?? "";
  if (IMAGE_EXT.includes(ext)) {
    return "image";
  }
  if (AUDIO_EXT.includes(ext)) {
    return "audio";
  }
  if (VIDEO_EXT.includes(ext)) {
    return "video";
  }
  if (TEXT_EXT.includes(ext)) {
    return "text";
  }
  return "";
}
