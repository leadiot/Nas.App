/**
 * 对外链接与演示账户的单一来源。
 * 协议 / 隐私正文仍以 public/terms.html、public/privacy.html 为准，随安装包分发。
 */

export const SITE_URL = "http://www.c-nas.net";
export const HELP_URL = `${SITE_URL}/help.html`;
export const TERMS_PAGE_URL = `${SITE_URL}/terms.html`;
export const PRIVACY_PAGE_URL = `${SITE_URL}/privacy.html`;

// 演示账户指向公共只读服务：桌面端直接绑定，移动端只回填表单。
// Windows 桌面端
export const DEMO_WINDOWS = {
  host: "demo.c-nas.net",
  codes: "T20000000020",
  pass: "l401ntk3ndamvd7l",
};

// Linux 桌面端
export const DEMO_LINUX = {
  host: "demo.c-nas.net",
  codes: "T30000000030",
  pass: "52n2cwzw06oswj1e",
};

// macOS 桌面端
export const DEMO_MACOS = {
  host: "demo.c-nas.net",
  codes: "T40000000040",
  pass: "otbit79sf1mmu6u0",
};

// Android 移动端
export const DEMO_ANDROID = {
  host: "demo.c-nas.net",
  codes: "T50000000050",
  pass: "4qx350rijmxsrxhg",
};

// iOS 移动端
export const DEMO_IOS = {
  host: "demo.c-nas.net",
  codes: "T60000000060",
  pass: "ihupft8juebqktlj",
};

// HarmonyOS 移动端
export const DEMO_HARMONY = {
  host: "demo.c-nas.net",
  codes: "T70000000070",
  pass: "bsshi97qk85xj3zn",
};
