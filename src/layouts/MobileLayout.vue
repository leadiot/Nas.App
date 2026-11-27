<script setup>
import { computed } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import ToastHost from "@/components/ToastHost.vue";
import {
  currentPage,
  currentSection,
  goBack,
  mobileNav,
  mobileSections,
  selectPage,
  selectSection,
} from "@/mobileNav";

// 二级页（如从“详情”进入的同步日志）显示页面自己的标题并隐藏分段栏
const isChildPage = computed(() => Boolean(mobileNav.backKey));
const titleKey = computed(() =>
  isChildPage.value ? currentPage.value.titleKey : currentSection.value.titleKey,
);

// 需要满宽贴边的列表页：同步目录、同步任务/日志与远端各页去掉四周边衬，
// 白色数据区直接贴边（对齐 Nas.Android 的全屏 RecyclerView 列表）
const FLUSH_PAGES = new Set([
  "folders",
  "sync",
  "logs",
  "remote",
  "devices",
  "public",
  "secret",
  "trash",
]);
const flushView = computed(() => FLUSH_PAGES.has(currentPage.value.key));
</script>

<template>
  <div class="shell mobile">
    <header class="appbar">
      <button
        v-if="isChildPage"
        type="button"
        class="appbar-back"
        :aria-label="$t('common.back')"
        @click="goBack"
      >
        <AppIcon name="arrow-back" />
      </button>
      <h1 class="title">{{ $t(titleKey) }}</h1>
      <div id="mobile-appbar-actions" class="appbar-actions"></div>
    </header>

    <nav v-if="!isChildPage && currentSection.items.length > 1" class="segments">
      <button
        v-for="item in currentSection.items"
        :key="item.key"
        type="button"
        class="segment"
        :class="{ active: item.key === mobileNav.pageKey }"
        @click="selectPage(item.key)"
      >
        {{ $t(item.titleKey) }}
      </button>
    </nav>

    <main class="view" :class="{ flush: flushView }">
      <KeepAlive>
        <component :is="currentPage.component" :key="currentPage.key" />
      </KeepAlive>
    </main>

    <nav class="tabbar">
      <button
        v-for="section in mobileSections"
        :key="section.key"
        type="button"
        class="tab"
        :class="{ active: section.key === currentSection.key }"
        @click="selectSection(section)"
      >
        <AppIcon class="tab-icon" :name="section.icon" />
        <span class="tab-label">{{ $t(section.titleKey) }}</span>
      </button>
    </nav>

    <ToastHost />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--bg);
}

.appbar {
  display: flex;
  align-items: center;
  flex: none;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) 16px 0;
  background: var(--brand);
}

.appbar-back {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  margin-left: -10px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.appbar-back svg {
  width: 22px;
  height: 22px;
}

.appbar-back:active {
  background: rgba(255, 255, 255, 0.16);
}

.title {
  flex: 1;
  min-width: 0;
  font-size: 20px;
  font-weight: 500;
  letter-spacing: 0.2px;
  color: #ffffff;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.appbar-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  margin-left: auto;
  padding-left: 8px;
}

.segments {
  display: flex;
  flex: none;
  gap: 6px;
  padding: 8px 12px;
  overflow-x: auto;
  border-bottom: 1px solid var(--border);
  background: var(--panel-alt);
}

.segments::-webkit-scrollbar {
  height: 0;
}

.segment {
  flex: none;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--border);
  border-radius: 16px;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 13px;
}

.segment.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}

.view {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
  padding: 12px 14px 16px;
  background: var(--panel);
}

/* 满宽列表页：去掉四周边衬，让白色数据区直接贴边；浅灰页面底色用于衬托白色行 */
.view.flush {
  padding: 0;
  background: var(--bg);
}

.tabbar {
  display: flex;
  flex: none;
  height: calc(56px + var(--inset-bottom));
  padding-bottom: var(--inset-bottom);
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.tab {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
}

.tab-icon {
  width: 22px;
  height: 22px;
}

.tab-label {
  line-height: 1;
}

.tab.active {
  color: var(--accent);
  font-weight: 600;
}
</style>
