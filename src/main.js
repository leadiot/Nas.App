import { createApp } from "vue";
import App from "./App.vue";
import { t } from "./i18n";
import "./styles/main.css";

const app = createApp(App);
// 模板中统一使用 $t("key")，切换语言时依赖 locale 的响应式读取自动刷新
app.config.globalProperties.$t = t;

app.mount("#app");
