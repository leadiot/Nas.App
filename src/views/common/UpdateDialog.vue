<!--
 * UpdateDialog —— 全局更新对话框（桌面端与 Android 共用）。
 * 挂在 DesktopLayout / MobileLayout，与顶栏版本号、「我的 → 检测更新」共用 useUpdate 全局状态。
 * 四种状态：检测更新（跳过 / 下载）/ 下载中（进度 + 取消 / 后台）/ 安装应用（确认安装）/ 错误（重试）。
 * 后台下载不强制弹窗；已下载时无论前后台都提示，由用户决定安装时机。
-->
<script setup>
import { computed } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScButton from "@/components/ScButton.vue";
import ScProgress from "@/components/ScProgress.vue";
import { t } from "@/i18n";
import { useUpdate } from "@/composables/useUpdate";
import { renderMarkdown } from "@/utils/markdown";

const {
  state,
  dialogOpen,
  startDownload,
  backgroundCurrent,
  install,
  retry,
  skip,
  closeDialog,
  openSite,
} = useUpdate();

const open = dialogOpen;

// notes 来自远端 latest.json，renderMarkdown 先整体转义再输出白名单标签。
const notesHtml = computed(() => renderMarkdown(state.notes).trim());

// 下载中/安装中禁止点遮罩误关；其余状态允许。
const closeOnMask = computed(
  () => !["downloading", "installing"].includes(state.status),
);

const title = computed(() => {
  switch (state.status) {
    case "available":
      return t("settings.update.availableTitle");
    case "downloading":
      return t("settings.update.downloadingTitle");
    case "downloaded":
      return t("settings.update.downloadedTitle");
    case "installing":
      return t("settings.update.installingTitle");
    case "error":
      return t("settings.update.errorTitle");
    default:
      return t("settings.update.availableTitle");
  }
});

function onStartForeground() {
  startDownload("foreground");
}
</script>

<template>
  <ScDialog
    v-model:open="open"
    :title="title"
    :width="'460px'"
    :close-on-mask="closeOnMask"
  >
    <!-- 发现新版本 -->
    <template v-if="state.status === 'available'">
      <p class="update-text">
        {{ $t("settings.update.newVersion", { version: state.version }) }}
      </p>
      <div v-if="notesHtml" class="update-notes">
        <div class="update-notes__title">{{ $t("settings.update.releaseNotesTitle") }}</div>
        <div class="update-notes__body" v-html="notesHtml" />
      </div>
      <p v-else class="update-notes-empty">{{ $t("settings.update.releaseNotesEmpty") }}</p>
      <p class="update-portable-hint" v-if="state.portable">
        {{ $t("settings.update.portableHint") }}
      </p>
    </template>

    <!-- 下载中：实时进度 -->
    <template v-else-if="state.status === 'downloading'">
      <p class="update-text">
        {{ $t("settings.update.downloadingPrompt", { version: state.version }) }}
        <span v-if="state.mode === 'background'">（{{ $t("settings.update.backgroundMode") }}）</span>
      </p>
      <ScProgress :value="state.percent" :max="100" />
      <p class="update-progress-text">{{ state.percent }}%</p>
    </template>

    <!-- 已下载：确认安装 -->
    <template v-else-if="state.status === 'downloaded'">
      <p class="update-text">{{ $t("settings.update.downloadedPrompt", { version: state.version }) }}</p>
      <p class="update-portable-hint" v-if="state.portable">
        {{ $t("settings.update.installRestartHint") }}
      </p>
    </template>

    <!-- 安装中 -->
    <template v-else-if="state.status === 'installing'">
      <p class="update-text">{{ $t("settings.update.installingPrompt") }}</p>
    </template>

    <!-- 错误 -->
    <template v-else-if="state.status === 'error'">
      <p class="update-error">{{ state.error }}</p>
    </template>

    <template #actions>
      <!-- 发现新版本 -->
      <template v-if="state.status === 'available'">
        <ScButton @click="skip">{{ $t("settings.update.skipVersion") }}</ScButton>
        <ScButton type="primary" @click="onStartForeground">{{ $t("settings.update.downloadNow") }}</ScButton>
      </template>

      <!-- 下载中 -->
      <template v-else-if="state.status === 'downloading'">
        <ScButton @click="closeDialog">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" @click="backgroundCurrent">{{ $t("settings.update.downloadBackground") }}</ScButton>
      </template>

      <!-- 已下载 -->
      <template v-else-if="state.status === 'downloaded'">
        <ScButton @click="closeDialog">{{ $t("settings.update.installLater") }}</ScButton>
        <ScButton type="primary" @click="install">{{ $t("settings.update.installNow") }}</ScButton>
      </template>

      <!-- 安装中：无按钮，等待进程退出 -->
      <template v-else-if="state.status === 'installing'">
        <span />
      </template>

      <!-- 错误：重试优先复用已下载的包 / 缓存地址；仍失败可用系统浏览器去官网手动下载 -->
      <template v-else-if="state.status === 'error'">
        <ScButton @click="closeDialog">{{ $t("common.action.close") }}</ScButton>
        <ScButton @click="openSite">{{ $t("settings.update.manualDownload") }}</ScButton>
        <ScButton type="primary" @click="retry">{{ $t("common.action.retry") }}</ScButton>
      </template>
    </template>
  </ScDialog>
</template>

<style scoped>
/* 兜底：窄屏（长语言文案）放不下时底部按钮换行，不挤压 */
:deep(.sc-dialog__actions) {
  flex-wrap: wrap;
}

.update-text {
  margin: 0 0 10px;
  line-height: 1.6;
}

.update-notes {
  margin: 0 0 10px;
  padding: var(--sc-space-3);
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface-variant);
}

.update-notes__title {
  margin-bottom: var(--sc-space-2);
  font-size: var(--sc-font-sm);
  font-weight: 600;
  color: var(--sc-on-surface-variant);
}

.update-notes__body {
  max-height: 200px;
  overflow: auto;
  font-size: var(--sc-font-sm);
  line-height: 1.6;
  color: var(--sc-on-surface);
}

/* v-html 插入的节点不带 scoped 属性，需用 :deep 设置排版 */
.update-notes__body :deep(> :first-child) {
  margin-top: 0;
}

.update-notes__body :deep(> :last-child) {
  margin-bottom: 0;
}

.update-notes__body :deep(h1),
.update-notes__body :deep(h2),
.update-notes__body :deep(h3) {
  margin: 12px 0 6px;
  font-size: var(--sc-font-md);
  font-weight: 600;
}

.update-notes__body :deep(p) {
  margin: 0 0 8px;
}

.update-notes__body :deep(ul),
.update-notes__body :deep(ol) {
  margin: 4px 0 8px;
  padding-left: 20px;
}

.update-notes__body :deep(li) {
  margin: 2px 0;
}

.update-notes__body :deep(strong) {
  color: var(--sc-primary);
}

.update-notes__body :deep(code) {
  padding: 1px 4px;
  border-radius: var(--sc-radius-xs);
  background: var(--sc-surface);
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
}

.update-notes__body :deep(pre) {
  margin: 8px 0;
  padding: var(--sc-space-2);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  overflow: auto;
}

.update-notes__body :deep(blockquote) {
  margin: 8px 0;
  padding-left: var(--sc-space-3);
  border-left: 2px solid var(--sc-outline);
  color: var(--sc-on-surface-variant);
}

.update-notes__body :deep(a) {
  color: var(--sc-primary);
  text-decoration: underline;
}

.update-notes__body :deep(hr) {
  margin: 8px 0;
  border: none;
  border-top: 1px solid var(--sc-outline);
}

.update-notes-empty {
  margin: 0 0 10px;
  font-size: var(--sc-font-sm);
  line-height: 1.5;
  color: var(--sc-on-surface-variant);
}

.update-portable-hint {
  margin: 8px 0 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--sc-on-surface-variant);
}

.update-progress-text {
  margin: 6px 0 0;
  text-align: right;
  font-size: 12px;
}

.update-error {
  margin: 0;
  line-height: 1.6;
  color: var(--sc-error);
}
</style>
