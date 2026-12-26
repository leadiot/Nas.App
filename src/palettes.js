/**
 * 界面配色：主题色（主色）与强调色（对比高亮色）各自独立可选，与明暗模式（theme.js）相互独立。
 *
 * - 主题色来自 paletteSeeds：驱动 --sc-primary / --sc-on-primary 系列，
 *   覆盖顶栏、主按钮、选中态与焦点等交互主色（四组别名同值）。
 * - 强调色来自 highlightSeeds：驱动 --sc-highlight* 系列，专用于与主题色并列的分类区分
 *   （如同步日志中的目录与上传），必须与主题色拉开色相，保证醒目。
 * - 两者均由 deriveTokens 按浅色与深色派生 soft / border / strong / 前景对比色，
 *   写入动态 <style id="nas-palette">，全局统一生效。
 *
 * 新增色值只需在对应 seeds 追加一行、在 options 追加一项并补齐文案；
 * 未登记的取值回落到默认色，避免配置被改坏后失去配色。
 */
import { ref } from "vue";
import { applyNativeTheme } from "@/platform";

const PALETTE_STORAGE_KEY = "nas.palette";
const HIGHLIGHT_STORAGE_KEY = "nas.highlight";
const STYLE_ID = "nas-palette";
const DARK_PANEL = "#1a1f26";
const LIGHT_BG = "#f3f5f8";
/** 主色/强调色上承载深色文字时使用的近黑色。 */
const INK = "#1f2430";
/** 两色色相环最小夹角小于该值即视为冲突，无法醒目区分。 */
export const CONFLICT_HUE_DEG = 60;

export const DEFAULT_PALETTE = "china";
export const DEFAULT_HIGHLIGHT = "orange";

/** 主题色种子：单一主色决定顶栏与交互控件的配色。 */
export const paletteSeeds = {
  china: { accent: "#2b6de5" },
  red: { accent: "#c62828" },
  purple: { accent: "#6e3aa8" },
  sky: { accent: "#0284c7" },
  emerald: { accent: "#047857" },
};

/** 强调色种子：与主题色拉开色相的高亮色，避开 error 红与 success 绿的语义区。 */
export const highlightSeeds = {
  orange: "#d97706",
  teal: "#0d9488",
  violet: "#7c3aed",
  rose: "#db2777",
};

export const paletteOptions = [
  { value: "china", labelKey: "settings.appearance.accentColorChinaBlue" },
  { value: "red", labelKey: "settings.appearance.accentColorChinaRed" },
  { value: "purple", labelKey: "settings.appearance.accentColorChinaPurple" },
  { value: "sky", labelKey: "settings.appearance.accentColorSkyBlue" },
  { value: "emerald", labelKey: "settings.appearance.accentColorEmerald" },
];

export const highlightOptions = [
  { value: "orange", labelKey: "settings.appearance.highlightOrange" },
  { value: "teal", labelKey: "settings.appearance.highlightTeal" },
  { value: "violet", labelKey: "settings.appearance.highlightViolet" },
  { value: "rose", labelKey: "settings.appearance.highlightRose" },
];

const VALID_PALETTE = new Set(paletteOptions.map((item) => item.value));
const VALID_HIGHLIGHT = new Set(highlightOptions.map((item) => item.value));

function readCache(key, valid, fallback) {
  try {
    const saved = localStorage.getItem(key);
    return valid.has(saved) ? saved : fallback;
  } catch {
    return fallback;
  }
}

/** 当前主题色与强调色，供设置项展示与选择。 */
export const palettePreference = ref(readCache(PALETTE_STORAGE_KEY, VALID_PALETTE, DEFAULT_PALETTE));
export const highlightPreference = ref(readCache(HIGHLIGHT_STORAGE_KEY, VALID_HIGHLIGHT, DEFAULT_HIGHLIGHT));

/* ===== 颜色计算：只在 sRGB 内混色与取色相，不引入额外依赖 ===== */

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

/** 取色相（0~360°），用于判断主题色与强调色是否过于接近。 */
function hueOf(hex) {
  const [r, g, b] = hexToRgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (d === 0) return 0;
  let h;
  if (max === r) {
    h = (g - b) / d + (g < b ? 6 : 0);
  } else if (max === g) {
    h = (b - r) / d + 2;
  } else {
    h = (r - g) / d + 4;
  }
  return h * 60;
}

/** 色相环上的最小夹角（0~180°）。 */
export function hueDistance(hexA, hexB) {
  const d = Math.abs(hueOf(hexA) - hueOf(hexB)) % 360;
  return Math.min(d, 360 - d);
}

/** 主题色与强调色是否过于接近、无法醒目区分。 */
export function isHighlightConflict(palette, highlight) {
  const a = paletteSeeds[palette]?.accent;
  const b = highlightSeeds[highlight];
  return !a || !b || hueDistance(a, b) < CONFLICT_HUE_DEG;
}

/** 选出与主题色不冲突的强调色：优先保留原值，否则按选项顺序取第一个可用色。 */
export function resolveHighlight(palette, highlight) {
  if (VALID_HIGHLIGHT.has(highlight) && !isHighlightConflict(palette, highlight)) {
    return highlight;
  }
  return highlightOptions.find((item) => !isHighlightConflict(palette, item.value))?.value
    ?? DEFAULT_HIGHLIGHT;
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

/** 实色底上的前景色：白字或深色字里对比度更高者。 */
function foregroundOn(background) {
  return contrastOn(background, "#ffffff") >= contrastOn(background, INK) ? "#ffffff" : INK;
}

/** 把主色派生为唯一的 sc-primary 令牌族，顶栏与交互控件同色。 */
function primaryTokens(accent, soft, border, strong) {
  return {
    "sc-primary": accent,
    "sc-primary-soft": soft,
    "sc-primary-border": border,
    "sc-primary-strong": strong,
    "sc-on-primary": foregroundOn(accent),
  };
}

/** 强调色令牌：与主题色并列的分类高亮，独立于状态语义色。 */
function highlightTokens(highlight, soft, border, strong) {
  return {
    "sc-highlight": highlight,
    "sc-highlight-soft": soft,
    "sc-highlight-border": border,
    "sc-highlight-strong": strong,
    "sc-on-highlight": foregroundOn(highlight),
  };
}

/** 由主题色与强调色派生整套令牌；浅色与深色只调整 soft / border / strong 的混色目标。 */
function deriveTokens({ accent }, highlight) {
  const [r, g, b] = hexToRgb(accent);
  return {
    light: {
      ...primaryTokens(
        accent,
        mix(accent, "#ffffff", 0.9),
        mix(accent, "#ffffff", 0.74),
        mix(accent, "#000000", 0.12),
      ),
      ...highlightTokens(
        highlight,
        mix(highlight, "#ffffff", 0.9),
        mix(highlight, "#ffffff", 0.74),
        mix(highlight, "#000000", 0.12),
      ),
      "bg-glow-1": mix(accent, "#ffffff", 0.9),
      "bg-glow-2": mix(accent, LIGHT_BG, 0.95),
    },
    dark: {
      ...primaryTokens(
        accent,
        mix(accent, DARK_PANEL, 0.85),
        mix(accent, DARK_PANEL, 0.68),
        mix(accent, "#ffffff", 0.22),
      ),
      ...highlightTokens(
        highlight,
        mix(highlight, DARK_PANEL, 0.85),
        mix(highlight, DARK_PANEL, 0.68),
        mix(highlight, "#ffffff", 0.22),
      ),
      "bg-glow-1": `rgba(${r}, ${g}, ${b}, 0.13)`,
      "bg-glow-2": `rgba(${r}, ${g}, ${b}, 0.06)`,
    },
  };
}

/** 生成配色样式：选择器带 [data-palette]，优先级高于 main.css 里的默认值。 */
function paletteCss(palette, highlight) {
  const { light, dark } = deriveTokens(
    paletteSeeds[palette],
    highlightSeeds[highlight],
  );
  const block = (tokens) =>
    Object.entries(tokens)
      .map(([name, value]) => `  --${name}: ${value};`)
      .join("\n");

  return [
    `:root[data-palette] {\n${block(light)}\n}`,
    `:root[data-palette][data-theme="dark"] {\n${block(dark)}\n}`,
  ].join("\n");
}

/** 把当前明暗与两色同步给 Android 壳层的原生主题，桌面端与浏览器预览没有该桥接。 */
export function syncNativeTheme() {
  if (typeof document === "undefined") {
    return;
  }

  const seed = paletteSeeds[palettePreference.value] ?? paletteSeeds[DEFAULT_PALETTE];
  applyNativeTheme({
    dark: document.documentElement.dataset.theme === "dark",
    accent: seed.accent,
    brand: seed.accent,
    highlight: highlightSeeds[highlightPreference.value] ?? highlightSeeds[DEFAULT_HIGHLIGHT],
  });
}

/** 发行版 CSP 带 nonce 时会忽略 'unsafe-inline'，动态 <style> 必须带上同一 nonce。 */
function cspNonce() {
  return document.querySelector("style[nonce], script[nonce]")?.getAttribute("nonce") ?? "";
}

/**
 * 应用配色：主题色与强调色冲突时自动避让，写入根节点属性与派生样式，并缓存到 localStorage。
 * 返回实际生效的 { palette, highlight }，供设置页同步持久化自动避让后的值。
 */
export function applyPalette(
  value = palettePreference.value,
  highlight = highlightPreference.value,
) {
  const palette = VALID_PALETTE.has(value) ? value : DEFAULT_PALETTE;
  const resolvedHighlight = resolveHighlight(palette, highlight);
  palettePreference.value = palette;
  highlightPreference.value = resolvedHighlight;

  if (typeof document !== "undefined") {
    document.documentElement.dataset.palette = palette;
    document.documentElement.dataset.highlight = resolvedHighlight;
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
    style.textContent = paletteCss(palette, resolvedHighlight);
  }

  try {
    localStorage.setItem(PALETTE_STORAGE_KEY, palette);
    localStorage.setItem(HIGHLIGHT_STORAGE_KEY, resolvedHighlight);
  } catch {
    // 存储不可用时仅在当前会话生效
  }

  syncNativeTheme();
  return { palette, highlight: resolvedHighlight };
}

/** 单独切换强调色（冲突时自动避让），返回实际生效的强调色。 */
export function applyHighlight(value) {
  return applyPalette(palettePreference.value, value).highlight;
}

/** 色板展示名，供设置项复用。 */
export function paletteLabel(value) {
  const option = paletteOptions.find((item) => item.value === value);
  return option?.labelKey ?? "settings.appearance.accentColorChinaBlue";
}

/** 强调色展示名，供设置项复用。 */
export function highlightLabel(value) {
  const option = highlightOptions.find((item) => item.value === value);
  return option?.labelKey ?? "settings.appearance.highlightOrange";
}
