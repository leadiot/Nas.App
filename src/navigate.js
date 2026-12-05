import { findDesktopPage } from "@/desktopNav";
import { openMobilePage } from "@/mobileNav";
import { isMobile } from "@/platform";
import { openTab } from "@/tabs";

/**
 * 打开页面：桌面进入多页签工作区，移动端切换到移动端页面。
 * 两端各自解析自己的页面表，key 未注册时直接告警，避免一侧漏注册被另一侧兜住。
 */
export function goTo(key) {
  if (isMobile()) {
    if (!openMobilePage(key)) {
      console.warn(`[navigate] unknown mobile page: ${key}`);
    }
    return;
  }

  const item = findDesktopPage(key);
  if (!item) {
    console.warn(`[navigate] unknown desktop page: ${key}`);
    return;
  }

  openTab(item);
}
