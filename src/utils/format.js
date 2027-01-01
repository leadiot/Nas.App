/**
 * 通用格式化与错误展示工具。
 */
import { t } from "@/i18n";
import { debugMode } from "@/debug";

const API_STATE_PREFIX = "api.state.";

/** 原始错误文本，不做本地化（兼容 Error / 结构化错误 / 字符串）。 */
function errorTextRaw(error) {
  if (error instanceof Error) {
    return error.message;
  }
  if (error && typeof error === "object" && typeof error.message === "string") {
    return error.message;
  }
  return String(error);
}

/** 从结构化错误 { code, message, state } 中提取机器可读的业务状态键。 */
export function errorState(error) {
  const direct =
    error && typeof error === "object" && typeof error.state === "string"
      ? error.state.trim()
      : "";
  if (direct.startsWith(API_STATE_PREFIX)) {
    return direct.split(/\s+/)[0];
  }
  const match = errorTextRaw(error).match(/(api\.state\.[A-Za-z0-9_.]+)/);
  return match ? match[1] : "";
}

/** 网络传输层异常（连接失败 / 超时 / HTTP 请求失败）在非调试模式下隐藏原始请求详情。 */
function isTransportError(error) {
  const code = errorCode(error);
  return code === "network" || code === "http";
}

/** 按传输层异常类型返回本地化的网络异常提醒。 */
function transportErrorText(error) {
  if (errorCode(error) === "network") {
    const timeout = /timed?\s*out|timeout|超时/i.test(errorTextRaw(error));
    return t(timeout ? "api.state.common.network_timeout" : "api.state.common.network_error");
  }
  return t("api.state.common.request_error");
}

/**
 * 将异常转为可展示文本：优先按业务状态键本地化，未命中时回退原始文案（兼容旧服务端），
 * 两者都没有时回退多语言通用失败文案（服务端 AppError 只下发状态键的情况）。
 * 非调试模式下传输层异常不展示 URL / 请求参数等原始细节，仅提示网络异常；
 * 调试模式下保留原始信息便于排查。
 */
export function errorText(error) {
  if (!debugMode.value && isTransportError(error)) {
    return transportErrorText(error);
  }
  const state = errorState(error);
  if (state) {
    const localized = t(state);
    if (localized !== state) {
      return localized;
    }
  }
  return errorTextRaw(error).trim() || t("api.state.common.business_error");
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
