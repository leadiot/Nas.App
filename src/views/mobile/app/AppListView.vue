<!-- 全部应用：单列卡片列表，与桌面版共用快捷入口路由表。 -->
<script setup>
import AppIcon from "@/components/AppIcon.vue";
import { goTo } from "@/navigate";
import { ALL_APP_ENTRIES } from "@/views/common/quickEntries";
</script>

<template>
  <div class="app-list-page">
    <ul v-if="ALL_APP_ENTRIES.length" class="app-list">
      <li v-for="entry in ALL_APP_ENTRIES" :key="entry.code">
        <button type="button" class="app-item" @click="goTo(entry.page)">
          <span class="app-icon"><AppIcon :name="entry.icon" /></span>
          <span class="app-name">{{ $t(entry.titleKey) }}</span>
          <AppIcon class="app-arrow" name="chevron-right" />
        </button>
      </li>
    </ul>
    <p v-else class="ap-empty">{{ $t("common.empty") }}</p>
  </div>
</template>

<style scoped>
/* 该页在 FLUSH_PAGE_KEYS 中（布局不加四周边衬），页面留白由列表自己提供 */
.app-list-page {
  min-height: 100%;
  padding: 12px 12px calc(16px + var(--inset-bottom));
  background: var(--bg);
}

.app-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.app-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-height: 60px;
  padding: 10px 14px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  color: var(--text);
  text-align: left;
}

.app-item:active {
  background: var(--brand-soft);
}

.app-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 10px;
  background: var(--brand-soft);
  color: var(--brand);
}

.app-icon svg {
  width: 22px;
  height: 22px;
}

.app-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-arrow {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}
</style>
