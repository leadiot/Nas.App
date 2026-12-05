<script setup>
import { computed, onBeforeUnmount, onMounted } from "vue";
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
import { t } from "@/i18n";
import { FLUSH_PAGE_KEYS, VIEWER_KEYS } from "@/pageKeys";

// 二级页（如从“详情”进入的同步日志、首页进入的文本库与其查看器）
// 显示页面自己的标题并隐藏分段栏；返回栈非空即视为二级页，避免查看器返回后
// 文本页因父级被消费而错误回落到分区标题（如「首页」）。
const isChildPage = computed(() => mobileNav.history.length > 0);
const titleKey = computed(() =>
  isChildPage.value ? currentPage.value.titleKey : currentSection.value.titleKey,
);
// 预览页等二级页可设动态标题（文件名），优先级高于静态 i18n 标题
const titleText = computed(() => mobileNav.titleOverride || t(titleKey.value));

// 需要满宽贴边的列表页：同步目录、同步任务/日志与远端各页去掉四周边衬，
// 白色数据区直接贴边（对齐 Nas.Android 的全屏 RecyclerView 列表）
const flushView = computed(() => FLUSH_PAGE_KEYS.has(currentPage.value.key));

// 四类查看器页独占全屏（无分段栏与底部标签），对齐原生全屏预览 Activity
const immersive = computed(() => VIEWER_KEYS.has(currentPage.value.key));

// 分发壳移除后，由布局统一处理沉浸式查看器页的 Esc 返回；
// 视频播放器全屏时由其自身优先处理（body 上标记），避免同时退出页面。
function onKeydown(event) {
  if (event.defaultPrevented || document.body.dataset.viewerFullscreen === "1") {
    return;
  }
  if (event.key === "Escape" && immersive.value && isChildPage.value) {
    event.preventDefault();
    goBack();
  }
}

// Android 系统返回复用页面的 Esc 语义（退出全屏、取消编辑等），未消费时走二级页返回栈。
// 返回 false 表示已在分区根页面，由原生层恢复默认返回行为。
function onSystemBack() {
  const target = document.activeElement || document;
  const event = new KeyboardEvent("keydown", {
    key: "Escape",
    bubbles: true,
    cancelable: true,
  });
  target.dispatchEvent(event);
  return event.defaultPrevented || goBack();
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  window.__nasHandleBack = onSystemBack;
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  if (window.__nasHandleBack === onSystemBack) {
    delete window.__nasHandleBack;
  }
});
</script>

<template>
  <div class="shell mobile">
    <header v-if="!immersive" class="appbar">
      <button
        v-if="isChildPage"
        type="button"
        class="appbar-back"
        :aria-label="$t('common.back')"
        @click="goBack"
      >
        <AppIcon name="arrow-back" />
      </button>
      <h1 class="title">{{ titleText }}</h1>
      <div id="mobile-appbar-actions" class="appbar-actions"></div>
    </header>

    <nav v-if="!isChildPage && !immersive && currentSection.items.length > 1" class="segments">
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

    <main class="view" :class="{ flush: flushView, immersive }">
      <!-- 分区页与二级页都会进缓存，限制数量避免查看器、大列表实例长期驻留 -->
      <KeepAlive :max="10">
        <component :is="currentPage.component" :key="currentPage.key" />
      </KeepAlive>
    </main>

    <!-- 底部标签只在四个分区首页显示；快捷入口/二级页作为独立页面，返回即可，不占导航 -->
    <nav v-if="!isChildPage && !immersive" class="tabbar">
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

/* 预览页：深色铺满可用区，隐藏滚动条，内容由查看器自行管理 */
.view.immersive {
  overflow: hidden;
  background: #171a20;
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
