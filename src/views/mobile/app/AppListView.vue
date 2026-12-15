<!-- 全部应用：单列卡片列表，与桌面版共用快捷入口路由表。 -->
<script setup>
import ScCard from "@/components/ScCard.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScPage from "@/components/ScPage.vue";
import { goTo } from "@/navigate";
import { ALL_APP_ENTRIES } from "@/views/common/quickEntries";
</script>

<template>
  <ScPage :title="$t('app.list')">
      <ScList variant="cards" :empty="!ALL_APP_ENTRIES.length">
        <ScCard v-for="entry in ALL_APP_ENTRIES" :key="entry.code" flush>
          <button type="button" class="app-item" @click="goTo(entry.page)">
            <span class="app-icon"><ScIcon :name="entry.icon" /></span>
            <span class="app-name">{{ $t(entry.titleKey) }}</span>
            <ScIcon class="app-arrow" name="chevron-right" />
          </button>
        </ScCard>
      </ScList>
  </ScPage>
</template>

<style scoped>
.app-item {
  display: flex;
  align-items: center;
  gap: var(--sc-space-3);
  width: 100%;
  min-height: 60px;
  padding: 10px 14px;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
}

.app-item:active {
  background: var(--sc-secondary-soft);
}

.app-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: var(--sc-radius-md);
  background: var(--sc-secondary-soft);
  color: var(--sc-secondary);
}

.app-icon svg {
  width: 22px;
  height: 22px;
}

.app-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: var(--sc-font-lg);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-arrow {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--sc-on-surface-hint);
}
</style>
