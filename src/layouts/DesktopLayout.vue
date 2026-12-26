<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { getAppInfo } from "@/api";
import ScToast from "@/components/ScToast.vue";
import { t } from "@/i18n";
import { showToast } from "@/composables/useToast";
import { updateConfigured } from "@/update";
import { menuGroups, defaultMenu } from "@/desktopNav";
import { logout, session } from "@/session";
import { activeTab, activateTab, closeTab, openTab, tabStore } from "@/tabs";
import UpdateDialog from "@/views/common/UpdateDialog.vue";
import { useUpdate } from "@/composables/useUpdate";
import { statusBar } from "@/statusBar";
import { openSearch } from "@/views/common/docSearch";
import AudioTopbarPlayer from "@/views/desktop/viewer/AudioTopbarPlayer.vue";
import AudioMiniPlayer from "@/views/desktop/viewer/AudioMiniPlayer.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";

const audio = useAudioPlayer();

const info = ref(null);
const offline = ref(false);
const searchText = ref("");
const searchInput = ref(null);
const versionChecking = ref(false);

// 状态栏信息区：业务组件通过 setStatusMessage 写入，为空时展示默认文案
const statusMessage = computed(() => statusBar.message || t("layout.state.ready"));

// 状态栏时钟：每秒刷新一次当前时间
const now = ref(new Date());
const clockText = computed(() => {
  const d = now.value;
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
});
let clockTimer = null;

if (tabStore.tabs.length === 0) {
  openTab(defaultMenu);
}

// 顶栏全局搜索：回车携带关键词打开搜索页签；空输入时聚焦等待输入。
function submitSearch() {
  const text = searchText.value.trim();
  if (!text) {
    searchInput.value?.focus();
    return;
  }
  openSearch(text);
  searchText.value = "";
}

// Ctrl/Cmd+K 聚焦顶栏搜索框，符合桌面端全局搜索习惯。
function onShortcut(event) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    searchInput.value?.focus();
    searchInput.value?.select();
  }
}

const {
  check: checkUpdate,
  state: updateState,
  versionBadge,
  openDialog,
  setCurrentVersion,
} = useUpdate();

onMounted(async () => {
  window.addEventListener("keydown", onShortcut);
  audio.init();
  clockTimer = window.setInterval(() => {
    now.value = new Date();
  }, 1000);

  try {
    info.value = await getAppInfo();
    setCurrentVersion(info.value.version);
  } catch {
    offline.value = true;
  }

  void checkUpdateOnStartup();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onShortcut);
  window.clearInterval(clockTimer);
  audio.detachRemote();
});


// 启动后静默检查更新（跳过版本不弹窗，顶栏版本号可随时手动检查）。
async function checkUpdateOnStartup() {
  await checkUpdate({ silent: true });
}

// 顶栏版本号默认点击执行检测更新，结果与后续流程交给全局对话框。
// 已有进行中 / 待处理的更新时改为打开对话框：check() 会清空已下载的包与
// pending 更新实例，重复检测会丢掉下载结果。
async function onVersionClick() {
  if (["available", "downloading", "downloaded", "installing"].includes(updateState.status)) {
    openDialog();
    return;
  }
  if (updateState.status === "checking" || versionChecking.value) return;

  versionChecking.value = true;
  try {
    if (!(await updateConfigured())) {
      showToast(t("settings.update.notConfigured"), "error");
      return;
    }
    const info = await checkUpdate({ silent: false });
    if (!info && updateState.status !== "error") {
      showToast(t("settings.update.latest"), "success");
    }
  } finally {
    versionChecking.value = false;
  }
}

async function handleLogout() {
  try {
    await logout();
  } catch {
    // 本地登出失败不阻塞界面切换
  }
}
</script>

<template>
  <div class="shell desktop">
    <header class="topbar">
      <div class="brand">
        <img class="brand-mark" src="/logo.png" alt="" />
        <span class="brand-name">松果（Nas.Net）</span>
      </div>

      <div class="topbar-search">
        <input
          ref="searchInput"
          v-model="searchText"
          class="topbar-search-input"
          type="search"
          :placeholder="$t('home.search.hint')"
          :aria-label="$t('home.search.hint')"
          @keyup.enter="submitSearch"
        />
        <kbd class="topbar-search-kbd">Ctrl K</kbd>
      </div>

      <!-- 撑开剩余空间：顶部极简隐藏时信息区仍保持右对齐 -->
      <div class="topbar-spacer"></div>

      <AudioTopbarPlayer v-if="audio.state.form === 'topbar'" />

      <div class="topbar-info">
        <span v-if="offline" class="danger">{{ $t("layout.state.offline") }}</span>
        <span v-else-if="!info">{{ $t("layout.state.initializing") }}</span>
        <ScButton
          v-if="info"
          class="topbar-version"
          variant="text"
          size="small"
          :loading="versionChecking"
          :title="$t('settings.update.versionButtonHint')"
          @click="onVersionClick"
        >{{ versionChecking ? $t("settings.update.checking") : versionBadge }}</ScButton>
        <span v-if="session.info" class="topbar-user">
          {{ session.info.user_names || session.info.terminal_names }}
        </span>
        <ScButton size="small" class="topbar-logout" @click="handleLogout">
          {{ $t("layout.base.logout") }}
        </ScButton>
      </div>
    </header>

    <div class="body">
      <aside class="sidebar">
        <nav class="nav">
          <div v-for="group in menuGroups" :key="group.titleKey || group.items[0].key" class="nav-group">
            <p v-if="group.titleKey" class="nav-group-title">{{ $t(group.titleKey) }}</p>
            <button
              v-for="item in group.items"
              :key="item.key"
              type="button"
              class="nav-item"
              :class="{ active: activeTab?.key === item.key }"
              @click="openTab(item)"
            >
              {{ $t(item.titleKey) }}
            </button>
          </div>
        </nav>
      </aside>

      <main class="content">
        <div class="tabbar">
          <button
            v-for="tab in tabStore.tabs"
            :key="tab.id"
            type="button"
            class="tab"
            :class="{ active: tab.id === tabStore.activeId }"
            @click="activateTab(tab.id)"
          >
            <span class="tab-title">{{ $t(tab.titleKey) }}</span>
            <span
              v-if="tab.closable"
              class="tab-close"
              :title="$t('common.action.close')"
              @click.stop="closeTab(tab.id)"
            >
              ×
            </span>
          </button>
        </div>

        <div class="view">
          <!-- 关闭的页签不会从 KeepAlive 缓存里移除，限制数量避免页面实例、定时器与媒体元素无限驻留 -->
          <KeepAlive :max="12">
            <component :is="activeTab.component" v-if="activeTab" :key="activeTab.id" />
            <div v-else class="empty">{{ $t("layout.base.selectFeature") }}</div>
          </KeepAlive>
        </div>
      </main>
    </div>

    <!-- 音频播放器形态②/③：底部迷你 + 完整浮层；形态①顶部极简在顶栏内，三者互斥 -->
    <AudioMiniPlayer v-if="audio.state.form === 'mini'" />
    <div v-if="audio.state.overlayOpen" class="audio-overlay" @click.self="audio.closeOverlay()">
      <div class="audio-overlay-box">
        <AudioPlayerView @close="audio.closeOverlay()" />
      </div>
    </div>

    <footer class="statusbar">
      <span class="status-item status-message" :title="statusMessage">{{ statusMessage }}</span>
      <!-- 服务地址展示暂隐藏，待确认使用方式后再启用
      <span v-if="session.info" class="status-item">
        {{ $t("layout.state.service", { host: session.info.host }) }}
      </span>
      -->
      <span class="status-spacer" />
      <span v-if="session.offline" class="status-item offline-badge" :title="$t('layout.state.offlineModeHint')">
        <span class="offline-dot" />{{ $t("layout.state.offlineMode") }}
      </span>
      <span class="status-item status-clock">{{ clockText }}</span>
    </footer>

    <UpdateDialog />
    <ScToast />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.topbar {
  display: flex;
  gap: 10px;
  align-items: center;
  height: 48px;
  padding: 0 16px 0 0;
  border-bottom: 1px solid rgba(0, 0, 0, 0.14);
  background: var(--sc-primary);
  flex: none;
}

/* 品牌区宽度与侧边栏一致（200px），使右侧搜索区与内容区左缘对齐 */
.brand {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  width: 200px;
  padding-left: 16px;
}

.brand-mark {
  display: block;
  flex: none;
  width: 26px;
  height: 26px;
  padding: 2px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.2);
  object-fit: contain;
}

.brand-name {
  font-size: 15px;
  font-weight: 600;
  letter-spacing: 0.2px;
  color: #ffffff;
}

/* 顶栏弹性占位：播放器隐藏时仍把右侧信息区推到最右 */
.topbar-spacer {
  flex: 1;
  min-width: 0;
}

/* 顶栏全局搜索：品牌色底上使用半透明浅色输入框，保证对比度 */
.topbar-search {
  display: flex;
  flex: 0 1 280px;
  min-width: 0;
  align-items: center;
  height: 30px;
  padding: 0 6px 0 12px;
  border: 1px solid rgba(255, 255, 255, 0.32);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.14);
  transition: border-color 150ms ease, background-color 150ms ease;
}

.topbar-search:focus-within {
  border-color: rgba(255, 255, 255, 0.85);
  background: rgba(255, 255, 255, 0.22);
}

.topbar-search-input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: none;
  background: transparent;
  color: #ffffff;
  font-size: 13px;
  outline: none;
}

.topbar-search-input::placeholder {
  color: rgba(255, 255, 255, 0.75);
}

.topbar-search-input::-webkit-search-cancel-button {
  display: none;
}

.topbar-search-kbd {
  flex: none;
  padding: 1px 7px;
  border: 1px solid rgba(255, 255, 255, 0.3);
  border-radius: 5px;
  color: rgba(255, 255, 255, 0.85);
  font-family: inherit;
  font-size: 11px;
  line-height: 16px;
}

.topbar-info {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  color: rgba(255, 255, 255, 0.9);
}

/* 版本号是可点击徽章：顶栏品牌色底，覆盖成白色半透明胶囊。 */
.topbar-version {
  height: auto;
  padding: 1px 8px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.16);
  border: 1px solid rgba(255, 255, 255, 0.24);
  color: rgba(255, 255, 255, 0.95);
  font-size: 12px;
  line-height: 1.5;
}
.topbar-version:not(:disabled):hover,
.topbar-version:not(:disabled):active {
  background: rgba(255, 255, 255, 0.28);
  border-color: rgba(255, 255, 255, 0.4);
  color: #ffffff;
}

.topbar-user {
  color: rgba(255, 255, 255, 0.92);
}

.topbar-logout {
  border-color: rgba(255, 255, 255, 0.4);
  background: transparent;
  color: #ffffff;
}

.topbar-logout:not(:disabled):hover,
.topbar-logout:not(:disabled):active {
  border-color: #ffffff;
  background: rgba(255, 255, 255, 0.16);
  color: #ffffff;
}

/* 顶栏为品牌色底，danger 需要浅色版本才够对比 */
.danger {
  color: #ffd9d9;
}

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.sidebar {
  width: 200px;
  flex: none;
  overflow-y: auto;
  border-right: 1px solid var(--border);
  background: var(--panel-alt);
  padding: 10px 8px;
}

.nav {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.nav-group {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.nav-group-title {
  padding: 0 10px 4px;
  font-size: 11px;
  letter-spacing: 0.6px;
  color: var(--muted);
}

.nav-item {
  display: flex;
  align-items: center;
  height: 32px;
  padding: 0 10px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--text-soft);
  text-align: left;
  cursor: pointer;
  transition:
    background-color 0.15s ease,
    color 0.15s ease;
}

.nav-item:hover {
  background: var(--hover);
  color: var(--text);
}

.nav-item.active {
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 600;
}

.content {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}

.tabbar {
  display: flex;
  height: 38px;
  flex: none;
  overflow-x: auto;
  overflow-y: hidden;
  border-bottom: 1px solid var(--border);
  background: var(--panel-alt);
}

.tabbar::-webkit-scrollbar {
  height: 0;
}

.tab {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 100%;
  padding: 0 12px;
  border: none;
  border-right: 1px solid var(--border);
  background: transparent;
  color: var(--text-soft);
  font-size: 13px;
  cursor: pointer;
  flex: none;
}

.tab:hover {
  background: var(--hover);
}

.tab.active {
  background: var(--panel);
  color: var(--sc-primary);
  box-shadow: inset 0 -2px 0 var(--sc-primary);
}

.tab-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: 4px;
  color: var(--muted);
  font-size: 14px;
  line-height: 1;
}

.tab-close:hover {
  background: var(--border);
  color: var(--text);
}

.view {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 20px 24px 28px;
  background: var(--panel);
}

.empty {
  padding-top: 60px;
  text-align: center;
  color: var(--muted);
}

.statusbar {
  display: flex;
  align-items: center;
  height: 26px;
  flex: none;
  gap: 10px;
  padding: 0 12px;
  border-top: 1px solid var(--border);
  background: var(--panel-alt);
  font-size: 12px;
  color: var(--muted);
}

.status-item {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-spacer {
  flex: 1;
}

/* 信息区可收缩，长消息用省略号截断，完整内容见 title */
.status-message {
  min-width: 0;
}

/* 会话离线徽章：状态栏内联，琥珀色圆点 + 短文案，完整说明见 title */
.offline-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-left: 10px;
  flex: none;
  color: var(--notice-text);
}

.offline-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

/* 等宽数字避免每秒刷新时宽度抖动 */
.status-clock {
  font-variant-numeric: tabular-nums;
}

/* 音频完整浮层：覆盖内容区，点遮罩收起 */
.audio-overlay {
  position: fixed;
  inset: 0;
  z-index: 55;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--sc-overlay-strong);
}
.audio-overlay-box {
  display: flex;
  flex-direction: column;
  width: min(520px, 94vw);
  height: min(680px, 88vh);
  min-height: 320px;
}
</style>
