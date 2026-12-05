<!--
 * 全部应用（桌面）：与移动端共用快捷入口路由表，按容器宽度自适应卡片网格，
 * 替代此前在桌面页签里直接打开移动端列表页的做法。
-->
<script setup>
import AppIcon from "@/components/AppIcon.vue";
import PageShell from "@/components/PageShell.vue";
import { goTo } from "@/navigate";
import { ALL_APP_ENTRIES } from "@/views/common/quickEntries";
</script>

<template>
  <PageShell :title="$t('app.list')">
    <div v-if="ALL_APP_ENTRIES.length" class="app-grid">
      <button
        v-for="entry in ALL_APP_ENTRIES"
        :key="entry.code"
        type="button"
        class="app-entry"
        @click="goTo(entry.page)"
      >
        <span class="app-icon"><AppIcon :name="entry.icon" /></span>
        <span class="app-name">{{ $t(entry.titleKey) }}</span>
        <AppIcon class="app-arrow" name="chevron-right" />
      </button>
    </div>
    <p v-else class="app-empty">{{ $t("common.empty") }}</p>
  </PageShell>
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
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--panel);
  color: var(--text);
  cursor: pointer;
  text-align: left;
  transition: background 150ms ease, border-color 150ms ease;
}

.app-entry:hover {
  border-color: var(--accent-border);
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
  background: linear-gradient(135deg, var(--accent-soft), var(--accent-border));
  color: var(--accent);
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

.app-arrow {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--muted);
}

.app-empty {
  padding: 32px 0;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}
</style>
