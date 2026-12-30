// @compat[android-insets] Android 安全区桥接（B 类：平台适配，不随 WebView 升级移除）
// edge-to-edge 下 Android WebView 的视口覆盖系统栏，且旧版 WebView 不提供
// CSS env(safe-area-inset-*)，由 MainActivity.InsetsBridge 注入 --safe-top / --safe-bottom，
// 再由 main.css 的 --inset-* 取 env() 与 --safe-* 较大值。移除条件：宿主不再使用 edge-to-edge。

/** 首屏读取一次原生注入的系统栏高度；后续变化由 MainActivity 监听 insets 实时写入。 */
export function applyNativeInsets() {
  const bridge = window.__nasInsets;
  if (!bridge) {
    return;
  }

  const root = document.documentElement;
  root.style.setProperty("--safe-top", `${bridge.top()}px`);
  root.style.setProperty("--safe-bottom", `${bridge.bottom()}px`);
}
