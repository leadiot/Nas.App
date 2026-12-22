/**
 * 界面主题色板：控制品牌色与强调色，与明暗模式（theme.js）相互独立。
 *
 * 色板只声明两个易读的种子值：accent（主色）与 brand（品牌色，与原生 Android 主题的
 * primary 对齐）。其余变体（soft / border / strong / 光晕 / 前景对比色）由 deriveTokens
 * 按浅色与深色两套自动派生，并写入动态 <style id="nas-palette">。
 *
 * 新增色板只需在 paletteSeeds 追加一行，再在 paletteOptions 追加一项并补齐文案，
 * 不再需要手写 CSS 变量块。未登记的取值会回落到默认色板，避免配置被改坏后失去配色。
 */
import { ref } from "vue";
import { applyNativeTheme } from "@/platform";

const STORAGE_KEY = "nas.palette";
const STYLE_ID = "nas-palette";
const DARK_PANEL = "#1a1f26";
const LIGHT_BG = "#f3f5f8";
/** 强调色上承载深色文字时使用的近黑色。 */
const INK = "#1f2430";

export const DEFAULT_PALETTE = "china";

/** 色板种子：accent 决定整套强调色，brand 用于顶栏等品牌区域。 */
export const paletteSeeds = {
  china: { accent: "#2b6de5", brand: "#1a68b8" },
  red: { accent: "#c62828", brand: "#c62828" },
  purple: { accent: "#6e3aa8", brand: "#6a3c8e" },
  sky: { accent: "#0284c7", brand: "#0369a1" },
  emerald: { accent: "#047857", brand: "#065f46" },
};

export const paletteOptions = [
  { value: "china", labelKey: "settings.appearance.accentColorChinaBlue" },
  { value: "red", labelKey: "settings.appearance.accentColorChinaRed" },
  { value: "purple", labelKey: "settings.appearance.accentColorChinaPurple" },
  { value: "sky", labelKey: "settings.appearance.accentColorSkyBlue" },
  { value: "emerald", labelKey: "settings.appearance.accentColorEmerald" },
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

/* ===== 颜色计算：只在 sRGB 内混色与调整 HSL 明度，不引入额外依赖 ===== */

function hexToRgb(hex) {
  const value = hex.replace("#", "");
  return [0, 2, 4].map((i) => parseInt(value.slice(i, i + 2), 16));
}

function rgbToHex(rgb) {
  return `#${rgb
    .map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0"))
    .join("")}`;
}

/** 按 ratio 把 target 混入 hex（ratio 为 target 的占比，0 保留原色，1 变成 target）。 */
function mix(hex, target, ratio) {
  const from = hexToRgb(hex);
  const to = hexToRgb(target);
  return rgbToHex(from.map((v, i) => v * (1 - ratio) + to[i] * ratio));
}

function hexToHsl(hex) {
  const [r, g, b] = hexToRgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) {
    return [0, 0, l * 100];
  }

  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h;
  if (max === r) {
    h = (g - b) / d + (g < b ? 6 : 0);
  } else if (max === g) {
    h = (b - r) / d + 2;
  } else {
    h = (r - g) / d + 4;
  }
  return [h * 60, s * 100, l * 100];
}

function hslToHex(h, s, l) {
  const sat = s / 100;
  const light = l / 100;
  const c = (1 - Math.abs(2 * light - 1)) * sat;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = light - c / 2;
  let rgb;
  if (h < 60) {
    rgb = [c, x, 0];
  } else if (h < 120) {
    rgb = [x, c, 0];
  } else if (h < 180) {
    rgb = [0, c, x];
  } else if (h < 240) {
    rgb = [0, x, c];
  } else if (h < 300) {
    rgb = [x, 0, c];
  } else {
    rgb = [c, 0, x];
  }
  return rgbToHex(rgb.map((v) => (v + m) * 255));
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/** 深色界面上的主色需要提亮才够醒目，同时保持色相不变。 */
function accentForDark(accent) {
  const [h, s, l] = hexToHsl(accent);
  return hslToHex(h, clamp(s + 10, 55, 85), clamp(l + 15, 60, 70));
}

function relativeLuminance(hex) {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastOn(background, foreground) {
  const a = relativeLuminance(background);
  const b = relativeLuminance(foreground);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** 强调色上的前景色：白字或深色字里对比度更高者，等价于 Android 的 colorOnPrimary。 */
function foregroundOn(background) {
  return contrastOn(background, "#ffffff") >= contrastOn(background, INK) ? "#ffffff" : INK;
}

/**
 * 把一个强调色派生为「旧变量名 + sc-* 语义名」两组令牌。
 * 旧名（accent-*）供迁移期未改的页面使用；sc-primary-* 供 Sc 组件使用。
 * 两组取自同一批计算值，保证新旧组件在任意色板下配色完全一致。
 */
function accentTokens(accent, soft, border, strong) {
  return {
    accent,
    "accent-soft": soft,
    "accent-border": border,
    "accent-strong": strong,
    "accent-contrast": foregroundOn(accent),
    // Android primary 通道：primary / onPrimary / primaryContainer
    "sc-primary": accent,
    "sc-primary-soft": soft,
    "sc-primary-border": border,
    "sc-primary-strong": strong,
    "sc-on-primary": foregroundOn(accent),
  };
}

/** 由一个主色派生整套强调色变量，浅色与深色各一套。 */
function deriveTokens({ accent, brand }) {
  const darkAccent = accentForDark(accent);

  const lightAccent = accentTokens(
    accent,
    mix(accent, "#ffffff", 0.9),
    mix(accent, "#ffffff", 0.74),
    mix(accent, "#000000", 0.12),
  );
  const darkAccentTokens = accentTokens(
    darkAccent,
    mix(darkAccent, DARK_PANEL, 0.85),
    mix(darkAccent, DARK_PANEL, 0.68),
    mix(darkAccent, "#ffffff", 0.22),
  );

  return {
    light: {
      ...lightAccent,
      brand,
      // 品牌底（顶栏）的前景独立于主色前景：brand 在明暗主题下都是深色种子，
      // 而 accent 在深色主题会提亮，直接用 accent-contrast 会得到深色字、几乎看不见。
      "brand-contrast": foregroundOn(brand),
      "brand-soft": mix(brand, "#ffffff", 0.88),
      "sc-secondary": brand,
      "sc-secondary-soft": mix(brand, "#ffffff", 0.88),
      "bg-glow-1": mix(accent, "#ffffff", 0.9),
      "bg-glow-2": mix(accent, LIGHT_BG, 0.95),
    },
    dark: {
      ...darkAccentTokens,
      brand,
      "brand-contrast": foregroundOn(brand),
      "brand-soft": mix(brand, DARK_PANEL, 0.8),
      "sc-secondary": brand,
      "sc-secondary-soft": mix(brand, DARK_PANEL, 0.8),
      "bg-glow-1": `rgba(${hexToRgb(accent).join(", ")}, 0.13)`,
      "bg-glow-2": `rgba(${hexToRgb(accent).join(", ")}, 0.06)`,
    },
  };
}

/** 生成色板样式：选择器带 [data-palette]，优先级高于 main.css 里的默认值。 */
function paletteCss(palette) {
  const { light, dark } = deriveTokens(paletteSeeds[palette]);
  const block = (tokens) =>
    Object.entries(tokens)
      .map(([name, value]) => `  --${name}: ${value};`)
      .join("\n");

  return [
    `:root[data-palette] {\n${block(light)}\n}`,
    `:root[data-palette][data-theme="dark"] {\n${block(dark)}\n}`,
  ].join("\n");
}

/** 把当前明暗与主色同步给 Android 壳层的原生主题，桌面端与浏览器预览没有该桥接。 */
export function syncNativeTheme() {
  if (typeof document === "undefined") {
    return;
  }

  const seed = paletteSeeds[palettePreference.value] ?? paletteSeeds[DEFAULT_PALETTE];
  applyNativeTheme({
    dark: document.documentElement.dataset.theme === "dark",
    accent: seed.accent,
    brand: seed.brand,
  });
}

/** 发行版 CSP 带 nonce 时会忽略 'unsafe-inline'，动态 <style> 必须带上同一 nonce。 */
function cspNonce() {
  return document.querySelector("style[nonce], script[nonce]")?.getAttribute("nonce") ?? "";
}

/** 应用色板：写入根节点 data-palette 与派生样式，同时缓存到 localStorage 供下次启动先行点亮。 */
export function applyPalette(value = palettePreference.value) {
  const palette = VALID.has(value) ? value : DEFAULT_PALETTE;
  palettePreference.value = palette;

  if (typeof document !== "undefined") {
    document.documentElement.dataset.palette = palette;
    let style = document.getElementById(STYLE_ID);
    const nonce = cspNonce();
    if (!style) {
      style = document.createElement("style");
      style.id = STYLE_ID;
      if (nonce) style.setAttribute("nonce", nonce);
      document.head.appendChild(style);
    } else if (nonce && !style.getAttribute("nonce")) {
      style.setAttribute("nonce", nonce);
    }
    style.textContent = paletteCss(palette);
  }

  try {
    localStorage.setItem(STORAGE_KEY, palette);
  } catch {
    // 存储不可用时仅在当前会话生效
  }

  syncNativeTheme();
  return palette;
}

/** 色板展示名，供设置项复用。 */
export function paletteLabel(value) {
  const option = paletteOptions.find((item) => item.value === value);
  return option?.labelKey ?? "settings.appearance.accentColorChinaBlue";
}
