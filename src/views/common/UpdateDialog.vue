<!--
 * UpdateDialog —— 桌面端全局更新对话框。
 * 挂在 DesktopLayout，与顶栏版本号共用 useUpdate 全局状态。
 * 四种状态：发现新版本（四个选择）/ 下载中（进度+取消）/ 已下载（确认安装）/ 错误（重试）。
 * 后台下载不强制弹窗；已下载时无论前后台都提示，由用户决定安装时机。
-->
<script setup>
import { computed } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScButton from "@/components/ScButton.vue";
import ScProgress from "@/components/ScProgress.vue";
import { t } from "@/i18n";
import { useUpdate } from "@/composables/useUpdate";

const { state, dialogOpen, startDownload, install, skip, closeDialog, openDownloadPage, check } =
  useUpdate();

const open = dialogOpen;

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

function onStartBackground() {
  startDownload("background");
  closeDialog();
}
</script>

<template>
  <ScDialog
    v-model:open="open"
    :title="title"
    :width="'460px'"
    :close-on-mask="closeOnMask"
  >
    <!-- 发现新版本：四个选择 -->
    <template v-if="state.status === 'available'">
      <p class="update-text">
        {{ $t("settings.update.availablePrompt", { version: state.version, current: state.currentVersion }) }}
      </p>
      <p v-if="state.notes" class="update-notes">{{ state.notes }}</p>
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
        <ScButton @click="openDownloadPage">{{ $t("settings.update.openDownloadPage") }}</ScButton>
        <ScButton @click="skip">{{ $t("settings.update.skipVersion") }}</ScButton>
        <ScButton @click="onStartBackground">{{ $t("settings.update.downloadBackground") }}</ScButton>
        <ScButton type="primary" @click="onStartForeground">{{ $t("settings.update.downloadNow") }}</ScButton>
      </template>

      <!-- 下载中 -->
      <template v-else-if="state.status === 'downloading'">
        <ScButton @click="closeDialog">{{ $t("common.action.cancel") }}</ScButton>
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

      <!-- 错误 -->
      <template v-else-if="state.status === 'error'">
        <ScButton @click="closeDialog">{{ $t("common.action.close") }}</ScButton>
        <ScButton type="primary" @click="check()">{{ $t("common.action.retry") }}</ScButton>
      </template>
    </template>
  </ScDialog>
</template>

<style scoped>
.update-text {
  margin: 0 0 10px;
  line-height: 1.6;
}

.update-notes {
  margin: 0 0 10px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--sc-text-muted, var(--muted-foreground));
  white-space: pre-wrap;
  max-height: 120px;
  overflow: auto;
}

.update-portable-hint {
  margin: 8px 0 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--sc-text-muted, var(--muted-foreground));
}

.update-progress-text {
  margin: 6px 0 0;
  text-align: right;
  font-size: 12px;
}

.update-error {
  margin: 0;
  line-height: 1.6;
  color: var(--sc-danger, var(--status-danger));
}
</style>
