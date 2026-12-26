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
  { key: PAGE_KEYS.devices, titleKey: "menu.space.devices", icon: "devices" },
  { key: PAGE_KEYS.public, titleKey: "common.space.public", icon: "globe" },
  { key: PAGE_KEYS.secret, titleKey: "common.space.secret", icon: "lock" },
  { key: PAGE_KEYS.trash, titleKey: "menu.space.trash", icon: "delete" },
];

function open(key) {
  openMobilePage(key);
}
</script>

<template>
  <ScPage :title="$t('menu.space.remoteFiles')" layout="flush">
    <ScList>
      <ScListItem v-for="entry in entries" :key="entry.key"
        class="rv-row" :class="entry.key" :title="$t(entry.titleKey)"
        :aria-label="$t(entry.titleKey)" @click="open(entry.key)">
        <template #icon><ScIcon :name="entry.icon" /></template>
      </ScListItem>
    </ScList>
  </ScPage>
</template>

<style scoped>
:deep(.rv-row.trash .sc-list-item__icon) {
  color: var(--sc-error);
}
</style>
