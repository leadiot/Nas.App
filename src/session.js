import { reactive } from "vue";
import {
  folderConfigSync,
  terminalBind,
  terminalLogout,
  terminalRefresh,
  terminalStatus,
} from "@/api";
import { errorText } from "@/utils/format";

/**
 * 启动阶段：
 * loading - 读取会话
 * bind    - 未绑定或令牌失效
 * ready   - 已登录，可进入主框架
 */
export const session = reactive({
  phase: "loading",
  info: null,
  error: "",
});

function isAlive(info) {
  // 后端只返回 bound 标志，令牌不再跨 Rust↔JS 边界传递。
  return Boolean(info?.bound) && info.expired_time * 1000 > Date.now();
}

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function bootstrap() {
  session.phase = "loading";
  session.error = "";

  try {
    const info = await terminalStatus();
    if (!isAlive(info)) {
      session.info = info ?? null;
      session.phase = "bind";
      return;
    }

    session.info = info;
    try {
      session.info = await terminalRefresh();
    } catch {
      session.phase = "bind";
      return;
    }

    session.phase = "ready";
  } catch (error) {
    // 纯浏览器预览时没有 Tauri 运行时，不展示底层调用错误
    session.error = isTauri() ? errorText(error) : "";
    session.phase = "bind";
  }
}

export async function bind(payload) {
  session.error = "";

  const info = await terminalBind(payload.host, payload.codes, payload.pass);
  session.info = info;

  await folderConfigSync();
  session.phase = "ready";
}

export async function logout() {
  try {
    await terminalLogout();
  } finally {
    session.info = null;
    session.phase = "bind";
  }
}
