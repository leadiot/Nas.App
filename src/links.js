/**
 * 对外链接与演示账户的单一来源。
 * 协议 / 隐私正文仍以 public/terms.html、public/privacy.html 为准，随安装包分发。
 */

export const SITE_URL = "http://www.c-nas.net";
export const HELP_URL = `${SITE_URL}/help.html`;
export const TERMS_PAGE_URL = `${SITE_URL}/terms.html`;
export const PRIVACY_PAGE_URL = `${SITE_URL}/privacy.html`;

// 演示账户指向公共只读服务：生产包用域名，开发调试直连测试服。
const host = import.meta.env.PROD ? "demo.c-nas.net" : "106.14.146.154:9999";

// Web 网页端
export const DEMO_WEB = {
  host: host,
  codes: "T10000000010",
  pass: "l8mm0pjmnctft7u2",
};

// Windows 桌面端
export const DEMO_WINDOWS = {
  host: host,
  codes: "T20000000020",
  pass: "l401ntk3ndamvd7l",
};

// Linux 桌面端
export const DEMO_LINUX = {
  host: host,
  codes: "T30000000030",
  pass: "52n2cwzw06oswj1e",
};

// macOS 桌面端
export const DEMO_MACOS = {
  host: host,
  codes: "T40000000040",
  pass: "otbit79sf1mmu6u0",
};

// Android 移动端
export const DEMO_ANDROID = {
  host: host,
  codes: "T50000000050",
  pass: "4qx350rijmxsrxhg",
};

// iOS 移动端
export const DEMO_IOS = {
  host: host,
  codes: "T60000000060",
  pass: "ihupft8juebqktlj",
};

// HarmonyOS 移动端
export const DEMO_HARMONY = {
  host: host,
  codes: "T70000000070",
  pass: "bsshi97qk85xj3zn",
};

// 按后端 app_info 的 os 字段（std::env::consts::OS）选择对应平台的演示账户。
// 取不到平台信息时回退到调用方指定的默认账户。
const DEMO_BY_OS = {
  web: DEMO_WEB,
  windows: DEMO_WINDOWS,
  linux: DEMO_LINUX,
  macos: DEMO_MACOS,
  android: DEMO_ANDROID,
  ios: DEMO_IOS,
  harmonyos: DEMO_HARMONY,
};

export function demoAccount(os, fallback = DEMO_WEB) {
  return DEMO_BY_OS[os] ?? fallback;
}
