import { createApp, watch } from "vue";
import App from "@/App.vue";
import { setTrayLanguage } from "@/api";
import { locale, t, whenLocaleReady } from "@/i18n";
import { installKeyboardInset } from "@/composables/useKeyboardInset";
import { applyNativeInsets } from "@/platform";
import { preferences } from "@/preferences";
import { applyPalette } from "@/palettes";
import { applyTheme } from "@/theme";
import "./styles/main.css";
import "./styles/tokens.css";
import "./styles/mobile.css";

// 托盘菜单跟随界面语言；移动端没有该命令，忽略调用失败
watch(locale, (value) => setTrayLanguage(value).catch(() => {}), {
  immediate: true,
});

// 先按缓存主题点亮页面，配置读取成功后 preferences 会再次校准
applyTheme();
applyPalette();

const app = createApp(App);
// 模板中统一使用 $t("key")，切换语言时依赖 locale 的响应式读取自动刷新
app.config.globalProperties.$t = t;

// 按系统配置决定是否禁用 WebView 默认右键菜单，输入框与文本域始终保留原生菜单
window.addEventListener("contextmenu", (event) => {
  if (preferences.contextMenu) {
    return;
  }

  const target = event.target;
  if (
    target instanceof HTMLElement &&
    (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)
  ) {
    return;
  }

  event.preventDefault();
});

// 非默认语言按需加载，文案就绪后再挂载，避免首屏闪回默认语言
whenLocaleReady().finally(() => app.mount("#app"));
// 移动端首屏读取一次系统栏高度，后续变化由原生监听实时写入
applyNativeInsets();
// 监听系统软键盘引起的视觉视口变化，供全屏编辑层与光标定位使用
installKeyboardInset();
