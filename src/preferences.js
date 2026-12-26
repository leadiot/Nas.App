/**
 * 界面偏好：右键菜单、快捷键与明暗主题，来源于系统配置 ui 节点。
 */
import { reactive } from "vue";
import { getConfig, saveConfig } from "@/api";
import { applyPalette } from "@/palettes";
import { applyTheme } from "@/theme";

export const preferences = reactive({
  contextMenu: false,
  // 移动端图片查看器的滑动切图方向：vertical（默认，上下）/ horizontal（水平）。
  // 与后端 ui.image_swipe 对应，查看器直接读这一响应式状态。
  imageSwipe: "vertical",
});

/**
 * 局部更新配置：config_set 是整份覆盖，先读回完整配置再深合并补丁。
 * 主题、色板、同步参数等单字段修改都走这里，避免漏掉其它节点。
 */
export async function updateConfig(patch) {
  const config = (await getConfig()) ?? {};
  await saveConfig(mergeConfig(config, patch));
}

function mergeConfig(base, patch) {
  const next = { ...base };
  for (const [key, value] of Object.entries(patch ?? {})) {
    const mergeable = value && typeof value === "object" && !Array.isArray(value)
      && base?.[key] && typeof base[key] === "object" && !Array.isArray(base[key]);
    next[key] = mergeable ? mergeConfig(base[key], value) : value;
  }
  return next;
}

/** 从系统配置加载偏好，失败时保持默认值。 */
export async function loadPreferences() {
  try {
    const config = await getConfig();
    const ui = config?.ui ?? {};
    preferences.contextMenu = Boolean(ui.context_menu);
    // 只认两个合法值，未知值回退到默认「上下滑动」。
    preferences.imageSwipe = ui.image_swipe === "horizontal" ? "horizontal" : "vertical";
    applyTheme(ui.theme);
    applyPalette(ui.palette, ui.highlight);
  } catch {
    // 预览环境或配置不可读时不阻断启动
  }
}
