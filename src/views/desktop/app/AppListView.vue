<!--
 * 全部应用（桌面）：与移动端共用快捷入口路由表，按容器宽度自适应卡片网格，
 * 替代此前在桌面页签里直接打开移动端列表页的做法。
-->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import { goTo } from "@/navigate";
import { ALL_APP_ENTRIES } from "@/views/common/quickEntries";

// 桌面端未注册 2048 页面（见 desktopNav.js），从「全部应用」中排除；移动端保留
const entries = ALL_APP_ENTRIES.filter((entry) => entry.code !== "game2048");
</script>

<template>
  <ScPage :title="$t('menu.app.list')">
    <div v-if="entries.length" class="app-grid">
      <button
        v-for="entry in entries"
        :key="entry.code"
        type="button"
        class="app-entry"
        @click="goTo(entry.page)"
      >
        <span class="app-icon"><ScIcon :name="entry.icon" /></span>
        <span class="app-name">{{ $t(entry.titleKey) }}</span>
        <ScIcon name="chevron_right" :size="16" color="var(--sc-on-surface-hint)" />
      </button>
    </div>
    <p v-else class="app-empty">{{ $t("common.state.empty") }}</p>
  </ScPage>
</template>

<style scoped>
.app-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
  gap: 10px;
}

.app-entry {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 12px 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  cursor: pointer;
  text-align: left;
  transition: background 150ms ease, border-color 150ms ease;
}

.app-entry:hover {
  border-color: var(--sc-primary-border);
  background: var(--hover);
}

.app-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 10px;
  background: linear-gradient(135deg, var(--sc-primary-soft), var(--sc-primary-border));
  color: var(--sc-primary);
}

.app-icon svg {
  width: 22px;
  height: 22px;
}

.app-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-empty {
  padding: 32px 0;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
  text-align: center;
}
</style>
