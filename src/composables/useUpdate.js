// 桌面端全局更新状态：安装版走 tauri-plugin-updater，portable 走自研命令。
// 模块级单例，多个组件共享同一份状态；对话框与顶栏版本号都从这里取。
import { computed, reactive, readonly, ref, shallowRef } from "vue";
import {
  checkForUpdate,
  downloadUpdate,
  installDownloadedUpdate,
  isDesktop,
} from "@/update";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  createChannel,
  desktopIsPortable,
  desktopUpdateCheck,
  desktopUpdateDownload,
  desktopUpdateInstall,
} from "@/api";

// localStorage 键：记住用户「跳过」的版本，避免每次启动都打扰。
const SKIP_KEY = "nas.update.skippedVersion";

// 全局共享状态。status: idle/available/downloading/downloaded/installing/error
const state = reactive({
  status: "idle",
  mode: "foreground", // foreground | background
  portable: false,
  version: "",
  currentVersion: "",
  notes: "",
  percent: 0,
  error: "",
  downloadPage: "http://www.c-nas.net/",
});

const dialogOpen = ref(false);
// 下载/更新实例不能被 Vue 代理（Tauri Resource 私有字段在 WeakMap）。
const pending = shallowRef(null);
// portable 下载结果（zip 本地路径）与下载信息（check 时获取，避免下载时重复请求）。
let downloadedZip = "";
let portableDownloadInfo = null;

function readSkipped() {
  try {
    return localStorage.getItem(SKIP_KEY) || "";
  } catch {
    return "";
  }
}

function writeSkipped(version) {
  try {
    if (version) localStorage.setItem(SKIP_KEY, version);
    else localStorage.removeItem(SKIP_KEY);
  } catch {
    // 隐私模式下 localStorage 不可用时忽略，仅影响记忆效果。
  }
}

function setError(error) {
  state.error = error?.message || String(error || "更新失败");
  state.status = "error";
}

/** 顶栏版本号显示文本：普通版本 / 下载中百分比 / 待安装标记。 */
const versionBadge = computed(() => {
  const base = state.currentVersion ? `v${state.currentVersion}` : "";
  if (state.status === "downloading") {
    return `${base} ↓${state.percent}%`;
  }
  if (state.status === "downloaded") {
    return `${base} •`;
  }
  return base;
});

const hasUpdate = computed(() =>
  ["available", "downloading", "downloaded", "installing"].includes(state.status),
);

/**
 * 检查更新。portable 与安装版分流；发现新版本时若与跳过版本相同则只更新状态、
 * 不弹窗（顶栏仍可手动打开查看）。
 */
async function check({ silent = false } = {}) {
  if (!isDesktop()) return null;
  if (["downloading", "installing"].includes(state.status)) return null;

  state.status = "checking";
  state.error = "";
  state.percent = 0;
  downloadedZip = "";
  portableDownloadInfo = null;
  pending.value = null;

  try {
    state.portable = !!(await desktopIsPortable());
    const info = state.portable ? await checkPortable() : await checkInstalled();
    if (!info) {
      state.status = "idle";
      return null;
    }
    // 缓存 portable 下载信息，startDownload 直接复用，不再重复请求更新源。
    portableDownloadInfo = state.portable ? info : null;

    state.version = info.version;
    // portable 的 desktop_update_check 不返回 currentVersion，不能用空串覆盖
    // 顶栏从 getAppInfo() 设置的版本号，否则顶栏徽章与对话框「当前版本」会变空。
    if (info.currentVersion) state.currentVersion = String(info.currentVersion);
    state.notes = info.notes || "";
    state.status = "available";

    const skipped = readSkipped();
    if (!silent && skipped !== info.version) {
      dialogOpen.value = true;
    }
    return info;
  } catch (error) {
    // 静默检查失败不打扰用户，设置页手动检查时仍会走到错误态。
    if (silent) {
      state.status = "idle";
      return null;
    }
    setError(error);
    dialogOpen.value = true;
    return null;
  }
}

async function checkPortable() {
  const info = await desktopUpdateCheck();
  if (!info) return null;
  return {
    version: info.version,
    currentVersion: info.currentVersion || "",
    notes: info.notes || "",
    url: info.url,
    sha256: info.sha256,
    fileName: info.fileName,
  };
}

async function checkInstalled() {
  const update = await checkForUpdate();
  if (!update) return null;
  // 保留原始 Update 实例，下载/安装要用；只能存 shallowRef，不能进 reactive。
  pending.value = update;
  return {
    version: update.version,
    currentVersion: update.currentVersion || "",
    notes: update.body || "",
  };
}

/** 把两条下载路径的事件折算成统一百分比，写回全局状态。 */
function applyProgress(event) {
  if (event.event === "Started") {
    state.percent = event.total > 0 ? 0 : state.percent;
    return;
  }
  if (event.event === "Progress") {
    if (event.total > 0 && typeof event.downloaded === "number") {
      state.percent = Math.min(100, Math.round((event.downloaded / event.total) * 100));
    } else if (typeof event.chunkLength === "number") {
      // updater 的 Progress 事件带 chunkLength，这里按增量累加。
      progressState.downloaded += event.chunkLength;
      if (progressState.total > 0) {
        state.percent = Math.min(100, Math.round((progressState.downloaded / progressState.total) * 100));
      }
    }
  }
}

const progressState = { downloaded: 0, total: 0 };

/** 开始下载。mode=background 时不强制打开对话框，顶栏会显示进度。 */
async function startDownload(mode = "foreground") {
  if (state.status !== "available") return;
  state.mode = mode;
  state.status = "downloading";
  state.percent = 0;
  state.error = "";
  progressState.downloaded = 0;
  progressState.total = 0;

  try {
    if (state.portable) {
      const channel = createChannel();
      channel.onmessage = (event) => applyProgress(event.payload);
      const info = portableDownloadInfo;
      if (!info?.url) throw new Error("更新源缺少 portable 包地址，请重新检查更新");
      downloadedZip = await desktopUpdateDownload({
        url: info.url,
        sha256: info.sha256,
        fileName: info.fileName,
        channel,
      });
    } else {
      const update = pending.value;
      if (!update) throw new Error("更新实例已失效，请重新检查更新");
      await downloadUpdate(update, (event) => {
        if (event.event === "Started") progressState.total = event.data?.contentLength || 0;
        applyProgress({
          event: event.event,
          downloaded: progressState.downloaded,
          total: progressState.total,
          chunkLength: event.data?.chunkLength,
        });
      });
    }

    state.percent = 100;
    state.status = "downloaded";
    // 下载完成后统一弹出确认（用户选择安装时机）；顶栏也会保留待安装标记。
    dialogOpen.value = true;
  } catch (error) {
    setError(error);
    dialogOpen.value = true;
  }
}

/** 开始安装。Windows 安装版 install() 会退出进程，portable 拉起 helper 后退出。 */
async function install() {
  if (state.status !== "downloaded") return;
  state.status = "installing";
  state.error = "";

  try {
    if (state.portable) {
      if (!downloadedZip) throw new Error("更新包不存在，请重新下载");
      await desktopUpdateInstall(downloadedZip);
    } else {
      const update = pending.value;
      if (!update) throw new Error("更新实例已失效，请重新检查更新");
      await installDownloadedUpdate(update);
    }
  } catch (error) {
    setError(error);
    dialogOpen.value = true;
  }
}

/** 下载中切换后台：只改显示模式并关闭对话框，不重启下载。 */
function backgroundCurrent() {
  if (state.status !== "downloading") return;
  state.mode = "background";
  dialogOpen.value = false;
}

/** 跳过当前版本：记住版本号，关闭对话框，顶栏保留手动入口。 */
function skip() {
  writeSkipped(state.version);
  dialogOpen.value = false;
}

/** 由顶栏在拿到应用信息后设置当前版本号，保证版本号始终可见。 */
function setCurrentVersion(version) {
  if (version) state.currentVersion = String(version);
}

function openDialog() {
  dialogOpen.value = true;
}

function closeDialog() {
  dialogOpen.value = false;
}

// 下载页用系统默认浏览器打开：browser_open 在桌面端是内嵌浏览窗口（帮助中心等用它），
// 这里需要跳出应用，走 opener 插件的 open_url（capabilities 已含 opener:default）。
function openDownloadPage() {
  openUrl(state.downloadPage).catch(() => {});
}

function reset() {
  state.status = "idle";
  state.error = "";
  state.percent = 0;
  state.version = "";
  state.currentVersion = "";
  state.notes = "";
  downloadedZip = "";
  portableDownloadInfo = null;
  pending.value = null;
  dialogOpen.value = false;
}

export function useUpdate() {
  return {
    state: readonly(state),
    dialogOpen,
    versionBadge,
    hasUpdate,
    check,
    startDownload,
    backgroundCurrent,
    install,
    skip,
    setCurrentVersion,
    openDialog,
    closeDialog,
    openDownloadPage,
    reset,
  };
}
