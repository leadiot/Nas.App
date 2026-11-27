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

/** 移动端列表用的紧凑时间：今天只显示时刻，同年显示月日，跨年显示年月日。 */
export function formatShortTime(value, empty = "—") {
  const time = Number(value ?? 0);
  if (!time) {
    return empty;
  }

  const date = new Date(time);
  const now = new Date();
  const clock = date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });

  if (date.toDateString() === now.toDateString()) {
    return clock;
  }
  if (date.getFullYear() === now.getFullYear()) {
    return `${date.getMonth() + 1}/${date.getDate()} ${clock}`;
  }
  return `${date.getFullYear()}/${date.getMonth() + 1}/${date.getDate()}`;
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
