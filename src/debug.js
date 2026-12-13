/**
 * 调试模式：全局统一开关，日志级别与后续基于调试模式的功能都读这里的 debugMode。
 * 隐藏入口为「我的 → 版本号」连续点击 5 次，开启状态持久化在系统配置 config.debug。
 */
import { ref } from "vue";
import { getConfig, setDevtools } from "@/api";
import { updateConfig } from "@/preferences";

/** 触发切换所需的连击次数与连击有效时间窗（毫秒） */
const TAPS = 5;
const TAP_WINDOW = 2000;

export const debugMode = ref(false);

let taps = 0;
let timer = null;

/** 启动时从系统配置恢复调试模式，读取失败时保持关闭。 */
export async function loadDebugMode() {
  try {
    const config = await getConfig();
    debugMode.value = Boolean(config?.debug?.enabled);
  } catch {
    debugMode.value = false;
  }
  await applyDevtools();
}

/** 切换调试模式并落配置：后端保存配置时会把日志级别同步切成 DEBUG / 环境默认值。 */
export async function setDebugMode(enabled) {
  debugMode.value = Boolean(enabled);
  await applyDevtools();
  await updateConfig({ debug: { enabled: debugMode.value } });
}

/**
 * 开发者工具（F12 / Ctrl+Shift+I）跟随调试模式：WebView2 的快捷键在原生层处理，
 * 页面拦不住，必须由后端改 AreDevToolsEnabled。移动端与浏览器预览没有该命令，忽略失败。
 */
async function applyDevtools() {
  try {
    await setDevtools(debugMode.value);
  } catch {
    // 非桌面环境或旧版本后端没有该命令，保持 WebView 默认行为
  }
}

/**
 * 记录一次版本号点击，连击达标时切换调试模式。
 * 未达标返回 null，达标返回切换后的状态，供调用方提示用户。
 */
export async function noteDebugTap() {
  taps += 1;
  clearTimeout(timer);
  timer = setTimeout(() => {
    taps = 0;
  }, TAP_WINDOW);

  if (taps < TAPS) {
    return null;
  }

  taps = 0;
  clearTimeout(timer);
  await setDebugMode(!debugMode.value);
  return debugMode.value;
}
