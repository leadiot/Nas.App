/**
 * 运行环境判定：移动端使用独立的壳层布局，不与桌面布局共用。
 */
const MOBILE_UA = /Android|iPhone|iPad|iPod/i;

/** 浏览器预览态：无 Tauri 运行时，逻辑与 useColumnSettings 的本地回退一致。 */
export const PREVIEW_MODE =
  typeof window === "undefined" || !("__TAURI_INTERNALS__" in window);

let mobile;

export function isMobile() {
  if (mobile === undefined) {
    mobile = MOBILE_UA.test(navigator.userAgent);
  }

  return mobile;
}

let platformPromise = null;

/**
 * 当前端/系统标识（desktop:windows / mobile:android 等），由 Rust app_platform 命令提供。
 * 浏览器预览态返回 "preview"，匹配全平台目录，便于本地查看全部入口。
 */
export function resolveAppPlatform() {
  if (platformPromise) return platformPromise;
  platformPromise = (async () => {
    if (PREVIEW_MODE) return "preview";
    try {
      const { appPlatform } = await import("@/api");
      return await appPlatform();
    } catch {
      return isMobile() ? "mobile:android" : "desktop";
    }
  })();
  return platformPromise;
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

/**
 * Android 壳层主题桥接：把当前明暗与主色写入原生主题（状态栏、启动页），
 * 让原生界面与 WebView 配色一致。桌面端与浏览器预览没有该接口，忽略即可。
 * 参数用 JSON 字符串，兼容 Android @JavascriptInterface 只支持基础类型的限制。
 */
export function applyNativeTheme(payload) {
  try {
    window.__nasTheme?.apply?.(JSON.stringify(payload));
  } catch {
    // 壳层未实现或注入失败时只保留页面主题
  }
}
