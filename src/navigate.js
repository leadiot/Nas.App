import { findMenu } from "@/desktopNav";
import { openMobilePage } from "@/mobileNav";
import { isMobile } from "@/platform";
import { openTab } from "@/tabs";

/**
 * 打开菜单页：桌面进入多页签工作区，移动端切换到移动端页面。
 * 页面统一通过该函数跳转，避免在页面里直接依赖页签模型。
 */
export function goTo(key) {
  const item = findMenu(key);
  if (!item) {
    return;
  }

  if (isMobile() && openMobilePage(key)) {
    return;
  }

  openTab(item);
}
