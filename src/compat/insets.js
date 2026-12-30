// @compat[android-insets] Android 安全区桥接（B 类：平台适配，不随 WebView 升级移除）
// edge-to-edge 下 Android WebView 的视口覆盖系统栏，且旧版 WebView 不提供
// CSS env(safe-area-inset-*)，由 MainActivity 注入 --safe-top / --safe-bottom（首屏经
// InsetsBridge 读取，后续由 applyInsets() 实时写入），再由 main.css 的 --inset-* 取值。
// --ime-height 为原生实测键盘高度，供 useKeyboardInset 判定键盘态与未收缩时的抬底兜底。
// 移除条件：宿主不再使用 edge-to-edge，且最低 WebView >= 139。

/** 首屏读取一次原生注入的系统栏高度；后续变化由 MainActivity 监听 insets 实时写入。 */
export function applyNativeInsets() {
  const bridge = window.__nasInsets;
  if (!bridge) {
    return;
  }

  const root = document.documentElement;
  root.style.setProperty("--safe-top", `${bridge.top()}px`);
  root.style.setProperty("--safe-bottom", `${bridge.bottom()}px`);
  root.style.setProperty("--ime-height", `${bridge.ime?.() ?? 0}px`);
}
