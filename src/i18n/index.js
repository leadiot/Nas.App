// 极简 i18n 实现：响应式语言、跟随系统、localStorage 持久化、{name} 插值
import { computed, ref, watch } from "vue";
import commonZhCN from "./messages/common/zh-CN.js";
import commonZhTW from "./messages/common/zh-TW.js";
import commonEn from "./messages/common/en.js";
import filesZhCN from "./messages/files/zh-CN.js";
import filesZhTW from "./messages/files/zh-TW.js";
import filesEn from "./messages/files/en.js";
import syncZhCN from "./messages/sync/zh-CN.js";
import syncZhTW from "./messages/sync/zh-TW.js";
import syncEn from "./messages/sync/en.js";
import toolsZhCN from "./messages/tools/zh-CN.js";
import toolsZhTW from "./messages/tools/zh-TW.js";
import toolsEn from "./messages/tools/en.js";
import appZhCN from "./messages/app/zh-CN.js";
import appZhTW from "./messages/app/zh-TW.js";
import appEn from "./messages/app/en.js";
import viewerZhCN from "./messages/viewer/zh-CN.js";
import viewerZhTW from "./messages/viewer/zh-TW.js";
import viewerEn from "./messages/viewer/en.js";

const STORAGE_KEY = "nas.locale";
const DEFAULT_LOCALE = "zh-CN";
const SYSTEM_LOCALE = "system";

export const localeOptions = [
  { value: SYSTEM_LOCALE, labelKey: "settings.followSystem" },
  { value: "zh-CN", label: "简体中文" },
  { value: "zh-TW", label: "繁體中文" },
  { value: "en", label: "English" },
];

const messages = {
  "zh-CN": { ...commonZhCN, ...filesZhCN, ...syncZhCN, ...toolsZhCN, ...appZhCN, ...viewerZhCN },
  "zh-TW": { ...commonZhTW, ...filesZhTW, ...syncZhTW, ...toolsZhTW, ...appZhTW, ...viewerZhTW },
  en: { ...commonEn, ...filesEn, ...syncEn, ...toolsEn, ...appEn, ...viewerEn },
};

function readStorage() {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

function initialPreference() {
  const saved = readStorage();
  if (saved === SYSTEM_LOCALE || (saved && messages[saved])) {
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

watch(locale, applyHtmlLang, { immediate: true });

if (typeof window !== "undefined") {
  window.addEventListener("languagechange", () => {
    systemLocale.value = detectSystemLocale();
  });
}

export function setLocale(next) {
  if (next !== SYSTEM_LOCALE && !messages[next]) {
    return;
  }

  localePreference.value = next;

  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // 存储不可用时仅在当前会话生效
  }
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
