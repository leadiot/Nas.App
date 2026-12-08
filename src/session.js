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
  // 离线放行进入主界面时为 true：本次未通过联网验证，仅持有宽限期内的本地凭证。
  offline: false,
});

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function bootstrap() {
  session.phase = "loading";
  session.error = "";
  session.offline = false;

  try {
    const info = await terminalStatus();
    // 判据是「有没有可用的 refresh_token」，而不是 access_token 是否过期：
    // access_token 过期后仍能靠 refresh_token 续期，不应直接踢去重新绑定。
    if (!info?.can_refresh) {
      session.info = info ?? null;
      session.phase = "bind";
      return;
    }

    session.info = info;
    try {
      session.info = await terminalRefresh();
      session.phase = "ready";
    } catch (error) {
      // 黑名单：只有服务端明确判定凭证失效(401/403)才回绑定页。
      if (error?.code === "unauthorized") {
        session.phase = "bind";
        return;
      }
      // 其余失败(断网/超时/5xx/DNS/TLS)按离线处理：宽限期内放行进入主界面。
      if (info.offline_ok) {
        session.offline = true;
        session.phase = "ready";
        return;
      }
      // 超过宽限期仍未验证：要求联网重新验证，避免失效凭证被无限期放行。
      session.error = errorText(error);
      session.phase = "bind";
    }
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
