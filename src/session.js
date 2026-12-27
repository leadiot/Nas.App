import { reactive } from "vue";
import {
  folderConfigSync,
  serverSwitchHost,
  terminalBind,
  terminalLogout,
  terminalRefresh,
  terminalStatus,
} from "@/api";
import { errorCode, errorText } from "@/utils/format";
import { clearFileTypeRules, loadFileTypeRules } from "@/utils/fileTypeRules";
import { clearFileMetaCaps, loadFileMetaCaps } from "@/composables/useFileMeta";
import { t } from "@/i18n";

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

// 启动校验最多等这么久：服务端不响应时不能让界面停在「正在初始化」。
const STARTUP_VERIFY_MS = 10000;

/// 给启动阶段的网络请求加超时，避免 reqwest 的长超时（300s）把首屏拖住。
function withTimeout(promise, ms) {
  let timer = 0;
  const expired = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(t("api.client.startupTimeout"))), ms);
  });
  return Promise.race([promise, expired]).finally(() => clearTimeout(timer));
}

/// 宽限期内先进入主界面，令牌刷新放后台；只有服务端判定凭证失效才回绑定页。
async function verifyInBackground() {
  try {
    session.info = await terminalRefresh();
    session.offline = false;
    // 离线放行期间规则可能来自本地快照，联网恢复后立即强制全量覆盖。
    loadFileTypeRules(true);
  } catch (error) {
    if (errorCode(error) === "unauthorized") {
      session.error = errorText(error);
      session.phase = "bind";
    }
    // 其余失败（断网 / 超时 / 5xx）保持离线态，等待同步引擎下一次刷新。
  }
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
    // 宽限期内不等刷新结果：服务端挂起时也能进入主界面（顶栏显示离线徽标）。
    if (info.offline_ok) {
      session.offline = true;
      session.phase = "ready";
      loadFileTypeRules();
      loadFileMetaCaps();
      verifyInBackground();
      return;
    }

    // 宽限期已过：必须联网验证后才能进入，但仍只等一个短超时。
    try {
      session.info = await withTimeout(terminalRefresh(), STARTUP_VERIFY_MS);
      session.phase = "ready";
      loadFileTypeRules();
      loadFileMetaCaps();
    } catch (error) {
      // 黑名单：只有服务端明确判定凭证失效(401/403)才回绑定页。
      if (errorCode(error) === "unauthorized") {
        session.phase = "bind";
        return;
      }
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
  loadFileTypeRules(true);
  loadFileMetaCaps(true);
  session.phase = "ready";
}

export async function logout() {
  try {
    await terminalLogout();
  } finally {
    clearFileTypeRules();
    clearFileMetaCaps();
    session.info = null;
    session.phase = "bind";
  }
}

/// 切换服务器地址：成功后更新会话信息，返回 { verifyWarning } 供调用方提示。
/// 失败时原样抛出，由调用方按 errorCode 分支（serverMismatch / unauthorized）。
export async function switchServer(host) {
  const result = await serverSwitchHost(host);
  session.info = result.info;
  loadFileTypeRules(true);
  loadFileMetaCaps(true);
  return { verifyWarning: Boolean(result.verifyWarning) };
}
