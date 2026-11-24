/**
 * 界面偏好：右键菜单与快捷键开关，来源于系统配置 ui 节点。
 */
import { reactive } from "vue";
import { getConfig } from "@/api";

export const preferences = reactive({
  contextMenu: false,
  browserShortcuts: false,
  appShortcuts: true,
});

/** 从系统配置加载偏好，失败时保持默认值。 */
export async function loadPreferences() {
  try {
    const config = await getConfig();
    const ui = config?.ui ?? {};
    preferences.contextMenu = Boolean(ui.context_menu);
    preferences.browserShortcuts = Boolean(ui.browser_shortcuts);
    preferences.appShortcuts = ui.app_shortcuts !== false;
  } catch {
    // 预览环境或配置不可读时不阻断启动
  }
}
