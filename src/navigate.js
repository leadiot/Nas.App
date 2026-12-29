import { findDesktopPage } from "@/desktopNav";
import { useQuickEntries } from "@/composables/useQuickEntries";
import { openMobilePage } from "@/mobileNav";
import { isMobile } from "@/platform";
import { openTab } from "@/tabs";
import { QUICK_CODE_BY_PAGE } from "@/views/common/appCatalog";

/**
 * 统一启动埋点：以应用 code 为唯一键（内置 builtin:<slug>，市场为全局唯一码）。
 * 任何启动入口（首页 / 全部应用 / 未来三方应用启动器）都应调用本函数。
 */
export function trackAppUse(code) {
  if (code) useQuickEntries().trackUse(code);
}

function recordByPage(key) {
  const code = QUICK_CODE_BY_PAGE[key];
  if (code) trackAppUse(code);
}

/**
 * 打开页面：桌面进入多页签工作区，移动端切换到移动端页面。
 * 两端各自解析自己的页面表，key 未注册时直接告警，避免一侧漏注册被另一侧兜住。
 */
export function goTo(key) {
  if (isMobile()) {
    if (!openMobilePage(key)) {
      console.warn(`[navigate] unknown mobile page: ${key}`);
      return;
    }
    recordByPage(key);
    return;
  }

  const item = findDesktopPage(key);
  if (!item) {
    console.warn(`[navigate] unknown desktop page: ${key}`);
    return;
  }

  openTab(item);
  recordByPage(key);
}
