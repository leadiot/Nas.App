<script setup>
import { computed, onMounted, ref } from "vue";
import { getAppInfo } from "@/api";
import { findMenu } from "@/menu";
import { logout, session } from "@/session";

/** 移动端分区：底部导航为一级分区，分区内页面用顶部分段切换。 */
const sections = [
  { key: "home", titleKey: "menu.home", pages: ["home"] },
  { key: "files", titleKey: "menu.group.remote", pages: ["public", "devices", "secret", "trash"] },
  { key: "sync", titleKey: "menu.group.sync", pages: ["folders", "sync", "logs"] },
  { key: "tools", titleKey: "menu.group.tools", pages: ["notes", "gtd"] },
  { key: "system", titleKey: "menu.group.system", pages: ["settings", "about"] },
];

const info = ref(null);
const activeSection = ref(sections[0]);
const activePageKey = ref(sections[0].pages[0]);

const pages = computed(() => activeSection.value.pages.map(findMenu).filter(Boolean));
const activePage = computed(() => findMenu(activePageKey.value) || pages.value[0]);

function selectSection(section) {
  activeSection.value = section;
  activePageKey.value = section.pages[0];
}

async function handleLogout() {
  try {
    await logout();
  } catch {
    // 本地登出失败不阻塞界面切换
  }
}

onMounted(async () => {
  try {
    info.value = await getAppInfo();
  } catch {
    info.value = null;
  }
});
</script>

<template>
  <div class="shell">
    <header class="appbar">
      <div class="appbar-title">
        <span class="brand-mark">N</span>
        <span class="title">{{ $t(activePage.titleKey) }}</span>
      </div>
      <div class="appbar-actions">
        <span v-if="session.info" class="user">
          {{ session.info.user_names || session.info.terminal_names }}
        </span>
        <button type="button" class="logout" @click="handleLogout">
          {{ $t("layout.logout") }}
        </button>
      </div>
    </header>

    <nav v-if="pages.length > 1" class="segments">
      <button
        v-for="page in pages"
        :key="page.key"
        type="button"
        class="segment"
        :class="{ active: page.key === activePage.key }"
        @click="activePageKey = page.key"
      >
        {{ $t(page.titleKey) }}
      </button>
    </nav>

    <main class="view">
      <KeepAlive>
        <component :is="activePage.component" :key="activePage.key" />
      </KeepAlive>
    </main>

    <footer class="statusbar">
      <span class="status-item">
        {{ info ? `v${info.version}` : $t("layout.initializing") }}
      </span>
      <span v-if="session.info" class="status-item status-host">{{ session.info.host }}</span>
    </footer>

    <nav class="tabbar">
      <button
        v-for="section in sections"
        :key="section.key"
        type="button"
        class="tab"
        :class="{ active: section.key === activeSection.key }"
        @click="selectSection(section)"
      >
        {{ $t(section.titleKey) }}
      </button>
    </nav>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--bg);
  padding-top: env(safe-area-inset-top);
  padding-bottom: env(safe-area-inset-bottom);
}

.appbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex: none;
  height: 52px;
  padding: 0 14px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
}

.appbar-title {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  flex: none;
  border-radius: 7px;
  background: var(--accent);
  color: #ffffff;
  font-weight: 700;
}

.title {
  font-size: 16px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.appbar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.user {
  max-width: 96px;
  font-size: 12px;
  color: var(--text-soft);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logout {
  flex: none;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 12px;
}

.segments {
  display: flex;
  flex: none;
  gap: 6px;
  padding: 8px 12px;
  overflow-x: auto;
  border-bottom: 1px solid var(--border);
  background: var(--panel-alt);
}

.segments::-webkit-scrollbar {
  height: 0;
}

.segment {
  flex: none;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--border);
  border-radius: 16px;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 13px;
}

.segment.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}

.view {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
  padding: 12px 14px 16px;
  background: var(--panel);
}

.statusbar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  height: 22px;
  padding: 0 12px;
  border-top: 1px solid var(--border);
  background: var(--panel-alt);
  font-size: 11px;
  color: var(--muted);
}

.status-item {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-host {
  margin-left: auto;
}

.tabbar {
  display: flex;
  flex: none;
  height: 54px;
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.tab {
  flex: 1;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
}

.tab.active {
  color: var(--accent);
  font-weight: 600;
}
</style>
