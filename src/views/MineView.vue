<!--
 * 我的（移动端）：账户信息、同步状态、常用工具与软件信息。
 * 笔记 / 待办 / 配置 / 关于作为二级页打开，顶栏显示返回按钮；
 * 帮助 / 协议 / 隐私在本页全屏内置窗口中打开，不跳出应用。
 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import { getAppInfo, syncStatus } from "@/api";
import { WATCH } from "@/enums";
import { t } from "@/i18n";
import { openMobilePage } from "@/mobileNav";
import { logout, session } from "@/session";

// 协议与隐私随应用打包（public/），帮助页只有线上地址。
const DOCS = {
  help: { titleKey: "mine.help", src: "http://www.c-nas.net/help.html" },
  terms: { titleKey: "mine.terms", src: "/terms.html" },
  privacy: { titleKey: "mine.privacy", src: "/privacy.html" },
};

const version = ref("");
const folders = ref([]);
const syncLoading = ref(false);
const doc = ref(null);
const active = ref(false);

const displayName = computed(
  () => session.info?.user_names || session.info?.terminal_names || "",
);
const initial = computed(() => (displayName.value || "N").charAt(0).toUpperCase());
const runningCount = computed(
  () => folders.value.filter((item) => item.watch === WATCH.RUNNING).length,
);

const syncSummary = computed(() => {
  if (syncLoading.value && folders.value.length === 0) {
    return t("common.loading");
  }
  if (folders.value.length === 0) {
    return t("mine.sync.none");
  }
  if (runningCount.value > 0) {
    return t("mine.sync.running", {
      running: runningCount.value,
      total: folders.value.length,
    });
  }
  return t("mine.sync.stopped");
});

onMounted(() => {
  active.value = true;
  loadInfo();
  loadSync();
});

onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  loadSync();
});

onDeactivated(() => {
  active.value = false;
});

async function loadInfo() {
  try {
    const info = await getAppInfo();
    version.value = info?.version ? `v${info.version}` : "";
  } catch {
    version.value = "";
  }
}

async function loadSync() {
  syncLoading.value = true;
  try {
    const status = await syncStatus(1, 0);
    folders.value = status?.items ?? [];
  } catch {
    // 状态读取失败时保留上次结果，不打断页面
  } finally {
    syncLoading.value = false;
  }
}

function openPage(key) {
  openMobilePage(key);
}

function openDoc(key) {
  doc.value = DOCS[key];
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
  <div class="mine">
    <section class="card profile">
      <span class="avatar">{{ initial }}</span>
      <div class="profile-text">
        <p class="name">{{ displayName || "—" }}</p>
        <p class="code">{{ session.info?.terminal_codes || "—" }}</p>
      </div>
    </section>

    <section class="card">
      <button type="button" class="row action" @click="openPage('folders')">
        <span class="row-texts">
          <span class="label">{{ $t("mobile.nav.folders") }}</span>
          <span class="desc">{{ syncSummary }}</span>
        </span>
        <AppIcon class="chevron" name="chevron-right" />
      </button>
      <div class="row">
        <span class="label">{{ $t("bind.host") }}</span>
        <span class="value">{{ session.info?.host || "—" }}</span>
      </div>
    </section>

    <section class="group">
      <h2 class="group-title">{{ $t("menu.group.tools") }}</h2>
      <div class="card">
        <button type="button" class="row action" @click="openPage('notes')">
          <span class="label">{{ $t("menu.notes") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openPage('gtd')">
          <span class="label">{{ $t("menu.gtd") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openPage('settings')">
          <span class="label">{{ $t("menu.settings") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
      </div>
    </section>

    <section class="group">
      <h2 class="group-title">{{ $t("mine.group.software") }}</h2>
      <div class="card">
        <button type="button" class="row action" @click="openPage('about')">
          <span class="label">{{ $t("menu.about") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('help')">
          <span class="label">{{ $t("mine.help") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('terms')">
          <span class="label">{{ $t("mine.terms") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <button type="button" class="row action" @click="openDoc('privacy')">
          <span class="label">{{ $t("mine.privacy") }}</span>
          <AppIcon class="chevron" name="chevron-right" />
        </button>
        <div class="row">
          <span class="label">{{ $t("mine.version") }}</span>
          <span class="value">{{ version || "—" }}</span>
        </div>
      </div>
    </section>

    <button type="button" class="logout" @click="handleLogout">
      {{ $t("layout.logout") }}
    </button>

    <MobileDocViewer v-if="doc" :title="$t(doc.titleKey)" :src="doc.src" @close="doc = null" />
  </div>
</template>

<style scoped>
.mine {
  display: flex;
  flex-direction: column;
  gap: 14px;
  width: 100%;
  max-width: 560px;
  margin: 0 auto;
}

.card {
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel-alt);
}

.profile {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 14px;
}

.avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 46px;
  flex: none;
  border-radius: 50%;
  background: var(--brand);
  color: #ffffff;
  font-size: 19px;
  font-weight: 600;
}

.profile-text {
  min-width: 0;
}

.name {
  font-size: 16px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.code {
  margin-top: 2px;
  font-size: 12px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.group-title {
  padding: 0 4px;
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  width: 100%;
  padding: 13px 14px;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
}

.row + .row {
  border-top: 1px solid var(--border);
}

.row.action {
  font: inherit;
}

.row.action:active {
  background: var(--brand-soft);
}

.row-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.label {
  flex: none;
  font-size: 15px;
  font-weight: 500;
  color: var(--text);
}

.desc {
  overflow: hidden;
  font-size: 12px;
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.value {
  min-width: 0;
  font-size: 13px;
  color: var(--muted);
  word-break: break-all;
  text-align: right;
}

.chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: #525252;
}

.logout {
  height: 44px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  color: var(--danger);
  font-size: 14px;
}

.logout:active {
  background: #fdf0f0;
  border-color: var(--danger);
}
</style>
