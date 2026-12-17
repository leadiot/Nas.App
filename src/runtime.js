/**
 * 应用模式（开发 / 发行）：运行时状态，与用户可切换的 debugMode 完全独立。
 *
 * 模式来源优先级：后端 runtime_info.environment（受 NAS_ENV 覆盖，缺省随构建形态）
 * > 浏览器预览时按 Vite 构建形态兜底。前端统一从这里判断，不再各自猜环境。
 */
import { computed, ref } from "vue";
import { getRuntimeInfo } from "@/api";

export const APP_MODE = {
  DEV: "development",
  RELEASE: "release",
};

const state = ref({ mode: APP_MODE.RELEASE, debugBuild: false });

/** 归一化后的模式与构建形态，供调试 / 诊断读取。 */
export const runtimeInfo = computed(() => state.value);

export const appMode = computed(() => state.value.mode);

export function isDevMode() {
  return appMode.value === APP_MODE.DEV;
}

export function isReleaseMode() {
  return appMode.value === APP_MODE.RELEASE;
}

/**
 * 开发与发行模式的差异配置集中在这里。
 * 菜单入口、界面差异都读这份配置；新增差异只改本表，不散落到各视图。
 */
const MODE_CONFIG = {
  [APP_MODE.DEV]: { showDevMenu: true },
  [APP_MODE.RELEASE]: { showDevMenu: false },
};

export const runtimeConfig = computed(() => MODE_CONFIG[appMode.value]);

/** 启动时调用一次；异步结果到达后所有依赖 computed 自动更新。 */
export async function loadRuntimeInfo() {
  try {
    const info = await getRuntimeInfo();
    state.value = {
      mode: info?.environment === "development" ? APP_MODE.DEV : APP_MODE.RELEASE,
      debugBuild: Boolean(info?.debugBuild),
    };
  } catch {
    // 浏览器预览没有 Tauri 命令，按 Vite 构建形态兜底
    const dev = Boolean(import.meta.env.DEV);
    state.value = { mode: dev ? APP_MODE.DEV : APP_MODE.RELEASE, debugBuild: dev };
  }
}
