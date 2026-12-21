// 极简 i18n 实现：响应式语言、跟随系统、localStorage 持久化、{name} 插值。
// 默认语言随入口静态加载，其余语言在切换或系统语言命中时动态 import，控制首屏体积。
import { computed, ref, shallowReactive, watch } from "vue";
import zhCN from "./locales/zh-CN.js";

const STORAGE_KEY = "nas.locale";
const DEFAULT_LOCALE = "zh-CN";
const SYSTEM_LOCALE = "system";
const SUPPORTED_LOCALES = new Set(["zh-CN", "zh-TW", "en"]);

export const localeOptions = [
  { value: SYSTEM_LOCALE, labelKey: "settings.language.followSystem" },
  { value: "zh-CN", label: "简体中文" },
  { value: "zh-TW", label: "繁體中文" },
  { value: "en", label: "English" },
];

// 只保留根级响应性：语言包加载完成后给 messages 赋值即可触发重新渲染
const messages = shallowReactive({ [DEFAULT_LOCALE]: zhCN });

const loaders = {
  "zh-TW": () => import("./locales/zh-TW.js").then((module) => module.default),
  en: () => import("./locales/en.js").then((module) => module.default),
};

const pending = new Map();

function ensureLocale(code) {
  if (!SUPPORTED_LOCALES.has(code) || messages[code]) {
    return Promise.resolve();
  }

  if (!pending.has(code)) {
    const task = loaders[code]()
      .then((data) => {
        messages[code] = data;
      })
      .catch(() => {
        // 加载失败时继续回退默认语言，不阻塞启动
      })
      .finally(() => {
        pending.delete(code);
      });
    pending.set(code, task);
  }

  return pending.get(code);
}

function readStorage() {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

function initialPreference() {
  const saved = readStorage();
  if (saved === SYSTEM_LOCALE || (saved && SUPPORTED_LOCALES.has(saved))) {
    return saved;
  }
  return SYSTEM_LOCALE;
}

// 将系统语言归一到支持的语言：中文按简繁区分，英文回退英文，其余默认简中
function detectSystemLocale() {
  const languages =
    typeof navigator === "undefined"
      ? []
      : navigator.languages?.length
        ? navigator.languages
        : [navigator.language];

  for (const raw of languages) {
    const lang = String(raw ?? "").toLowerCase();
    if (!lang) {
      continue;
    }
    if (lang.startsWith("zh")) {
      return /hant|(^|-)tw|(^|-)hk|(^|-)mo/.test(lang) ? "zh-TW" : "zh-CN";
    }
    if (lang.startsWith("en")) {
      return "en";
    }
  }

  return DEFAULT_LOCALE;
}

// 用户偏好："system" 表示跟随系统，其余为具体语言
export const localePreference = ref(initialPreference());

const systemLocale = ref(detectSystemLocale());

export const locale = computed(() =>
  localePreference.value === SYSTEM_LOCALE
    ? systemLocale.value
    : localePreference.value,
);

function applyHtmlLang(value) {
  if (typeof document !== "undefined") {
    document.documentElement.lang = value;
  }
}

watch(
  locale,
  (value) => {
    applyHtmlLang(value);
    ensureLocale(value);
  },
  { immediate: true },
);

if (typeof window !== "undefined") {
  window.addEventListener("languagechange", () => {
    systemLocale.value = detectSystemLocale();
  });
}

/** 等待当前语言文案就绪：main.js 在挂载前调用，避免首屏闪回默认语言。 */
export function whenLocaleReady() {
  return ensureLocale(locale.value);
}

export function setLocale(next) {
  if (next !== SYSTEM_LOCALE && !SUPPORTED_LOCALES.has(next)) {
    return;
  }

  localePreference.value = next;

  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // 存储不可用时仅在当前会话生效
  }

  ensureLocale(locale.value);
}

export function t(key, params) {
  if (!key) {
    return "";
  }

  const text =
    messages[locale.value]?.[key] ?? messages[DEFAULT_LOCALE]?.[key] ?? key;

  if (!params) {
    return text;
  }

  return text.replace(/\{(\w+)\}/g, (match, name) =>
    params[name] === undefined || params[name] === null
      ? match
      : String(params[name]),
  );
}
