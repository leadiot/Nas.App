/**
 * 运行环境判定：移动端使用独立的壳层布局，不与桌面布局共用。
 */
const MOBILE_UA = /Android|iPhone|iPad|iPod/i;

let mobile;

export function isMobile() {
  if (mobile === undefined) {
    mobile = MOBILE_UA.test(navigator.userAgent);
  }

  return mobile;
}
