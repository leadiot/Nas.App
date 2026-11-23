/**
 * 通用格式化与错误展示工具。
 */

/** 将异常转为可展示的文本。 */
export function errorText(error) {
  return error instanceof Error ? error.message : String(error);
}

/** 毫秒时间戳格式化为本地时间；空值返回占位符。 */
export function formatTime(value, empty = "—") {
  const time = Number(value ?? 0);
  if (!time) {
    return empty;
  }

  return new Date(time).toLocaleString();
}

/** 字节数格式化为 B/KB/MB/GB/TB；空值返回占位符。 */
export function formatSize(size, empty = "—") {
  const value = Number(size ?? 0);
  if (!value) {
    return empty;
  }

  const units = ["B", "KB", "MB", "GB", "TB"];
  let result = value;
  let index = 0;
  while (result >= 1024 && index < units.length - 1) {
    result /= 1024;
    index += 1;
  }

  return `${result.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}
