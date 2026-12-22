/**
 * Sc 组件预览环境入口（仅开发期通过 /sc-demo.html 访问，不进入生产包）。
 * 与业务入口 main.js 保持一致：初始化 i18n、主题与色板，注入 $t 后挂载 ScDemo。
 */
import { createApp } from "vue";
import ScDemo from "./components/ScDemo.vue";
import { t } from "./i18n";
import { applyPalette } from "@/palettes";
import { applyTheme } from "@/theme";
import "./styles/main.css";
import "./styles/tokens.css";
import "./styles/mobile.css";

applyTheme();
applyPalette();

const app = createApp(ScDemo);
app.config.globalProperties.$t = t;
app.mount("#sc-demo");
