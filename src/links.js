/**
 * 对外链接与演示账户的单一来源。
 * 协议 / 隐私正文仍以 public/terms.html、public/privacy.html 为准，随安装包分发。
 */

export const SITE_URL = "http://www.c-nas.net";
export const HELP_URL = `${SITE_URL}/help.html`;
export const TERMS_PAGE_URL = `${SITE_URL}/terms.html`;
export const PRIVACY_PAGE_URL = `${SITE_URL}/privacy.html`;

// 演示账户指向公共只读服务：桌面端直接绑定，移动端只回填表单。
export const DEMO_DESKTOP = {
  host: "demo.c-nas.net",
  codes: "T10000000010",
  pass: "l8mm0pjmnctft7u2",
};

export const DEMO_MOBILE = {
  host: "demo.c-nas.net",
  codes: "T50000000050",
  pass: "4qx350rijmxsrxhg",
};
