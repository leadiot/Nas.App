<!--
 * 远端文件入口：列出可进入的空间（设备 / 公共 / 私密 / 回收站），
 * 点击后以二级页打开，后续可继续在此追加更多入口。
 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScPage from "@/components/ScPage.vue";
import { openMobilePage } from "@/mobileNav";
import { PAGE_KEYS } from "@/pageKeys";

const entries = [
  { key: PAGE_KEYS.devices, titleKey: "menu.devices", icon: "device" },
  { key: PAGE_KEYS.public, titleKey: "menu.public", icon: "globe" },
  { key: PAGE_KEYS.secret, titleKey: "menu.secret", icon: "lock" },
  { key: PAGE_KEYS.trash, titleKey: "menu.trash", icon: "trash" },
];

function open(key) {
  openMobilePage(key);
}
</script>

<template>
  <ScPage :title="$t('menu.remote')" layout="flush">
    <ScList :divided="false">
      <ScListItem v-for="entry in entries" :key="entry.key"
        class="rv-row" :class="entry.key" :title="$t(entry.titleKey)"
        :aria-label="$t(entry.titleKey)" @click="open(entry.key)">
        <template #icon><ScIcon :name="entry.icon" /></template>
      </ScListItem>
    </ScList>
  </ScPage>
</template>

<style scoped>
/* 入口行对齐原生：40px 圆形图标 + 回收站红色；沿用 ScListItem 的箭头与点击态 */
:deep(.rv-row.sc-list-item) {
  min-height: 64px;
  padding: 10px 14px;
}

:deep(.rv-row .sc-list-item__icon) {
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

:deep(.rv-row .sc-list-item__icon svg) {
  width: 22px;
  height: 22px;
}

:deep(.rv-row.trash .sc-list-item__icon) {
  color: var(--sc-error);
}
</style>
