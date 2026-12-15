<!--
 * 远端文件入口：列出可进入的空间（设备 / 公共 / 私密 / 回收站），
 * 点击后以二级页打开，后续可继续在此追加更多入口。
 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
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
  <ul class="remote-entries">
    <li v-for="entry in entries" :key="entry.key">
      <button type="button" class="remote-entry" :class="entry.key" @click="open(entry.key)">
        <span class="remote-entry-icon" aria-hidden="true">
          <ScIcon :name="entry.icon" />
        </span>
        <span class="remote-entry-title">{{ $t(entry.titleKey) }}</span>
        <ScIcon class="remote-entry-chevron" name="chevron-right" />
      </button>
    </li>
  </ul>
  </ScPage>
</template>

<style scoped>
.remote-entries {
  display: flex;
  flex-direction: column;
  margin: 0;
  padding: 0;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.remote-entry {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 12px 14px;
  border: 0;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-align: left;
}

.remote-entry:last-child {
  border-bottom: 0;
}

.remote-entry:active {
  background: var(--brand-soft);
}

.remote-entry-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--accent);
}

.remote-entry-icon svg {
  width: 22px;
  height: 22px;
}

.remote-entry.trash .remote-entry-icon {
  color: var(--danger);
}

.remote-entry-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.remote-entry-chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}
</style>
