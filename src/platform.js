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

/**
 * 旧版 Android WebView 不提供 CSS env() 安全区，读取原生注入的系统栏高度兜底。
 */
export function applyNativeInsets() {
  const bridge = window.__nasInsets;
  if (!bridge) {
    return;
  }

  const root = document.documentElement;
  root.style.setProperty("--safe-top", `${bridge.top()}px`);
  root.style.setProperty("--safe-bottom", `${bridge.bottom()}px`);
}
