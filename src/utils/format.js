/**
 * 通用格式化与错误展示工具。
 */

/** 将异常转为可展示的文本；兼容 Tauri 返回的结构化错误 { code, message }。 */
export function errorText(error) {
  if (error instanceof Error) {
    return error.message;
  }
  if (error && typeof error === "object" && typeof error.message === "string") {
    return error.message;
  }
  return String(error);
}

/** 结构化错误中的稳定错误码；普通 Error / 字符串返回空串。 */
export function errorCode(error) {
  return error && typeof error === "object" && typeof error.code === "string"
    ? error.code
    : "";
}

/** 错误码是否为鉴权失效（Rust 侧 AppError::Unauthorized）。 */
export function isUnauthorizedCode(code) {
  return code === "unauthorized";
}

/** 鉴权失效（服务端 401/403）：调用方应重新登录或重新锁定私密空间。 */
export function isUnauthorized(error) {
  return isUnauthorizedCode(errorCode(error));
}

/** 毫秒时间戳格式化为本地时间；空值返回占位符。 */
export function formatTime(value, empty = "—") {
  const time = Number(value ?? 0);
  if (!time) {
    return empty;
  }

  return new Date(time).toLocaleString();
}

/** 毫秒时间戳格式化为本地时间 YYYY-MM-DD HH:mm:ss。 */
export function formatDateTime(value, empty = "—") {
  const time = Number(value ?? 0);
  if (!time) {
    return empty;
  }

  const date = new Date(time);
  const pad = (part) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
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
