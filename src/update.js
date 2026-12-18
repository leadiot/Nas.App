// 自动更新封装：更新源与签名公钥来自发布配置，浏览器预览时直接跳过。
import { toRaw } from "vue";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getUpdateConfig } from "@/api";

export function isDesktop() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// 读取当前构建是否配置了更新源，未配置时不发起检查。
export async function updateConfigured() {
  if (!isDesktop()) {
    return false;
  }

  try {
    const info = await getUpdateConfig();
    return info.endpoints > 0;
  } catch {
    return false;
  }
}

// 返回可安装的更新；已是最新版本或未配置更新源时返回 null。
export async function checkForUpdate() {
  if (!(await updateConfigured())) {
    return null;
  }

  return check({ timeout: 30000 });
}

// 下载并安装更新。Windows 下安装器启动后会结束当前进程，其他平台安装后重启应用。
export async function installUpdate(update, onProgress) {
  if (!update) {
    return;
  }

  // Update 继承 Tauri Resource，私有字段放在 WeakMap 中；若被 Vue 代理过，
  // 代理对象作为 this 读取私有字段会抛错，这里取回原始实例再调用。
  const target = toRaw(update);
  await target.downloadAndInstall((event) => {
    if (typeof onProgress === "function") {
      onProgress(event);
    }
  });
  await relaunch();
}

// 把下载事件折算成 0-100 的百分比，无法确定总大小时返回 null。
export function progressPercent(state, event) {
  if (event.event === "Started") {
    state.total = event.data.contentLength ?? 0;
    state.downloaded = 0;
    return state.total > 0 ? 0 : null;
  }

  if (event.event === "Progress") {
    state.downloaded += event.data.chunkLength ?? 0;
    if (state.total > 0) {
      return Math.min(100, Math.round((state.downloaded / state.total) * 100));
    }
  }

  return null;
}
