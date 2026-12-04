/**
 * 界面主题：跟随系统 / 浅色 / 深色。
 * 真实偏好存于系统配置 ui.theme，localStorage 只做启动缓存，避免深色下先闪白。
 */
import { ref } from "vue";
import { syncNativeTheme } from "@/palettes";
import { isMobile } from "@/platform";

const STORAGE_KEY = "nas.theme";
const DARK_QUERY = "(prefers-color-scheme: dark)";
const VALID = new Set(["system", "light", "dark"]);

function readCache() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    return VALID.has(saved) ? saved : "system";
  } catch {
    return "system";
  }
}

function systemPrefersDark() {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(DARK_QUERY).matches
  );
}

/** 当前主题偏好（system / light / dark），供界面展示与选择。 */
export const themePreference = ref(readCache());

/** 桌面端同步原生窗口主题让标题栏跟随；移动端与浏览器预览跳过。 */
async function applyNativeWindowTheme(theme) {
  if (isMobile() || typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return;
  }

  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(theme === "system" ? null : theme);
  } catch {
    // 平台不支持或缺少权限时只保留页面主题
  }
}

/** 应用主题偏好：根节点 data-theme 始终解析为 light/dark，同时写入启动缓存。 */
export function applyTheme(value = themePreference.value) {
  const theme = VALID.has(value) ? value : "system";
  themePreference.value = theme;

  if (typeof document !== "undefined") {
    const dark = theme === "dark" || (theme === "system" && systemPrefersDark());
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  }

  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // 存储不可用时仅在当前会话生效
  }

  // 强调色在深色下会提亮，明暗切换后需要重新同步原生主题
  syncNativeTheme();
  void applyNativeWindowTheme(theme);
  return theme;
}

if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
  window.matchMedia(DARK_QUERY).addEventListener("change", () => {
    if (themePreference.value === "system") {
      applyTheme("system");
    }
  });
}
