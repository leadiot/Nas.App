<script setup>
import { defineAsyncComponent, onMounted, onUnmounted, ref } from "vue";
import DesktopLayout from "@/layouts/DesktopLayout.vue";
import MobileLayout from "@/layouts/MobileLayout.vue";
import PrivacyConsentDialog from "@/components/PrivacyConsentDialog.vue";
import CloseConfirmDialog from "@/components/CloseConfirmDialog.vue";
import ScToast from "@/components/ScToast.vue";
import { closeDecide, openAppDir } from "@/api";
import { isMobile } from "@/platform";
import { loadPreferences } from "@/preferences";
import { debugMode, loadDebugMode } from "@/debug";
import { loadRuntimeInfo } from "@/runtime";
import { bootstrap, session } from "@/session";
import { isAgreed, markAgreed, quitApp } from "@/privacy";

// 绑定页只在未登录阶段出现，按需加载可把扫码库（jsqr）移出首屏包
const DesktopBindView = defineAsyncComponent(() => import("@/views/desktop/login/BindView.vue"));
const MobileBindView = defineAsyncComponent(() => import("@/views/mobile/login/BindView.vue"));

const mobile = isMobile();
const showPrivacy = ref(false);
const showCloseConfirm = ref(false);
let unlistenClose = null;

/** 浏览器/WebView 自带快捷键（刷新、打印、查看源码、缩放、开发者工具等）。 */
const BROWSER_KEYS = new Set(["f5", "f7", "f11", "f12"]);
const BROWSER_CTRL_KEYS = new Set([
  "r",
  "p",
  "u",
  "j",
  "h",
  "o",
  "s",
  "f",
  "g",
  "t",
  "n",
  "w",
  "+",
  "-",
  "=",
  "0",
]);
const BROWSER_CTRL_SHIFT_KEYS = new Set(["i", "j", "c", "n", "w"]);

function isBrowserShortcut(event) {
  const key = event.key.toLowerCase();
  if (BROWSER_KEYS.has(key)) {
    return true;
  }
  if (!event.ctrlKey) {
    return false;
  }
  if (BROWSER_CTRL_KEYS.has(key)) {
    return true;
  }

  return event.shiftKey && BROWSER_CTRL_SHIFT_KEYS.has(key);
}

function onKeydown(event) {
  // 系统快捷键（Ctrl+1 / Ctrl+2 打开目录、WebView 自带刷新与开发者工具）属于调试工具，
  // 仅在调试模式（关于页 / 我的页版本号连点 5 次）下放行，避免普通用户误触。
  if (!debugMode.value) {
    if (isBrowserShortcut(event)) {
      event.preventDefault();
    }
    return;
  }

  if (!event.altKey && !event.shiftKey && !event.metaKey && event.ctrlKey) {
    const kind = event.key === "1" ? "exe" : event.key === "2" ? "data" : "";
    if (kind) {
      event.preventDefault();
      openAppDir(kind).catch((error) => console.error(error));
    }
  }
}

/** 关闭确认对话框决策：把结果交给 Rust 执行隐藏/退出，取消则保持窗口打开。 */
async function onCloseDecide({ action, remember }) {
  try {
    await closeDecide(action, remember);
  } catch (error) {
    console.error(error);
  }
}

async function onCloseCancel() {
  try {
    await closeDecide("cancel", false);
  } catch (error) {
    console.error(error);
  }
}

/** 桌面端监听 Rust 的关闭请求，弹出确认对话框。 */
async function setupCloseListener() {
  if (mobile || !window.__TAURI_INTERNALS__) return;
  try {
    const { listen } = await import("@tauri-apps/api/event");
    unlistenClose = await listen("close-requested", () => {
      showCloseConfirm.value = true;
    });
  } catch (error) {
    console.error(error);
  }
}

async function onPrivacyAgree() {
  try {
    await markAgreed();
  } catch {
    // 写入失败仍然允许继续（下次启动还会再弹）
  }
  showPrivacy.value = false;
  bootstrap();
}

async function onPrivacyDisagree() {
  showPrivacy.value = false;
  await quitApp();
}

onMounted(async () => {
  // 关闭确认监听与隐私流程无关，先注册，避免桌面端分支提前 return 时漏掉。
  setupCloseListener();

  // 隐私同意仅在移动端拦截（应用商店合规要求），桌面端直接启动主流程
  if (mobile) {
    try {
      const agreed = await isAgreed();
      if (!agreed) {
        showPrivacy.value = true;
        loadRuntimeInfo();
        loadPreferences();
        loadDebugMode();
        window.addEventListener("keydown", onKeydown);
        return;
      }
    } catch {
      // 读取失败退化为直接启动
    }
  }

  bootstrap();
  loadRuntimeInfo();
  loadPreferences();
  loadDebugMode();
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  if (unlistenClose) {
    unlistenClose();
    unlistenClose = null;
  }
});
</script>

<template>
  <CloseConfirmDialog
    v-model:open="showCloseConfirm"
    @decide="onCloseDecide"
    @cancel="onCloseCancel"
  />

  <PrivacyConsentDialog v-if="showPrivacy" @agree="onPrivacyAgree" @disagree="onPrivacyDisagree" />

  <template v-else>
    <ScToast v-if="mobile && session.phase === 'bind'" />

    <div v-if="session.phase === 'loading'" class="boot">
      <span class="boot-mark">N</span>
      <p class="boot-text">{{ $t("boot.loading") }}</p>
      <p v-if="session.error" class="boot-error">{{ session.error }}</p>
    </div>

    <MobileBindView v-else-if="session.phase === 'bind' && mobile" />
    <DesktopBindView v-else-if="session.phase === 'bind'" />

    <MobileLayout v-else-if="mobile" />

    <DesktopLayout v-else />
  </template>
</template>

<style scoped>
.boot {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  height: 100%;
  background: var(--bg);
}

.boot-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 46px;
  border-radius: 12px;
  background: var(--accent);
  color: var(--accent-contrast);
  font-size: 20px;
  font-weight: 700;
  animation: pulse 1.4s ease-in-out infinite;
}

.boot-text {
  font-size: 13px;
  color: var(--muted);
}

.boot-error {
  max-width: 480px;
  padding: 0 24px;
  font-size: 12px;
  color: var(--danger);
  text-align: center;
  word-break: break-all;
}

@keyframes pulse {

  0%,
  100% {
    transform: scale(1);
    opacity: 1;
  }

  50% {
    transform: scale(0.94);
    opacity: 0.75;
  }
}
</style>
