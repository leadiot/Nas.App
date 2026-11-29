/**
 * 界面主题色板：控制品牌色与强调色，与明暗模式（theme.js）相互独立。
 *
 * 新增色板只需两步：
 *   1. 在 paletteOptions 追加一项，value 与 CSS 的 data-palette 取值一致；
 *   2. 在 styles/main.css 的「界面主题色板」区块追加浅色与深色两个变量块。
 * 未登记的取值会回落到默认色板，避免配置被改坏后界面失去配色。
 */
import { ref } from "vue";

const STORAGE_KEY = "nas.palette";
export const DEFAULT_PALETTE = "china";

export const paletteOptions = [
  { value: "china", labelKey: "settings.accentColorChinaBlue" },
  { value: "red", labelKey: "settings.accentColorChinaRed" },
  { value: "purple", labelKey: "settings.accentColorChinaPurple" },
];

const VALID = new Set(paletteOptions.map((item) => item.value));

function readCache() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    return VALID.has(saved) ? saved : DEFAULT_PALETTE;
  } catch {
    return DEFAULT_PALETTE;
  }
}

/** 当前色板，供设置项展示与选择。 */
export const palettePreference = ref(readCache());

/** 应用色板：写入根节点 data-palette，同时缓存到 localStorage 供下次启动先行点亮。 */
export function applyPalette(value = palettePreference.value) {
  const palette = VALID.has(value) ? value : DEFAULT_PALETTE;
  palettePreference.value = palette;

  if (typeof document !== "undefined") {
    document.documentElement.dataset.palette = palette;
  }

  try {
    localStorage.setItem(STORAGE_KEY, palette);
  } catch {
    // 存储不可用时仅在当前会话生效
  }

  return palette;
}

/** 色板展示名，供设置项复用。 */
export function paletteLabel(value) {
  const option = paletteOptions.find((item) => item.value === value);
  return option?.labelKey ?? "settings.accentColorChinaBlue";
}
