import { createApp } from "vue";
import App from "./App.vue";
import { t } from "./i18n";
import { preferences } from "./preferences";
import "./styles/main.css";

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

app.mount("#app");
