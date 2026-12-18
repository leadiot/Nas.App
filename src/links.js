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
