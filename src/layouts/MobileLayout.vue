<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScAppBar from "@/components/ScAppBar.vue";
import ScNoticeBar from "@/components/ScNoticeBar.vue";
import ScSwipeHint from "@/components/ScSwipeHint.vue";
import ScToast from "@/components/ScToast.vue";
import { pageMetaState, pageTitleOverride } from "@/composables/pageMeta";
import { globalNotices } from "@/composables/useGlobalNotices";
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
import { consumeBack, consumeOverlayBack } from "@/composables/useBackHandler";
import { useUpdate } from "@/composables/useUpdate";
import UpdateDialog from "@/views/common/UpdateDialog.vue";
import { quitApp } from "@/privacy";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";

// 二级页（如从"详情"进入的同步日志、首页进入的文本库与其查看器）隐藏底栏与分段。
const isChildPage = computed(() => mobileNav.history.length > 0);

// 沉浸式查看器页由页面注册表声明 chrome: none，宿主让出全部 chrome（含全局通知）。
const immersive = computed(() => (currentPage.value.meta?.chrome || "default") === "none");

// 页面运行时元数据：只认「已激活且 key 与当前导航页一致」的 ScPage 注册项，
// KeepAlive 缓存页失活即让出 owner，不会串台。
const liveMeta = computed(() => {
  const state = pageMetaState;
  return state.getMeta && state.key === currentPage.value.key ? state.getMeta() : null;
});

// 未使用 ScPage 的遗留页（首页 / 搜索）：沿用旧的分区标题 + 动态标题兜底。
const fallbackTitle = computed(() => {
  if (pageTitleOverride.value) return pageTitleOverride.value;
  return t(isChildPage.value ? currentPage.value.titleKey : currentSection.value.titleKey);
});

// 宿主 chrome 的唯一数据来源：运行时注册覆盖，注册表 meta 提供静态默认值。
const meta = computed(() => {
  const live = liveMeta.value;
  const defaults = currentPage.value.meta || {};
  return {
    title: live?.title || fallbackTitle.value,
    showBack: live ? live.showBack : (defaults.showBack ?? isChildPage.value),
    back: live?.back ?? null,
    actions: live?.actions ?? null,
    segments: live?.segments ?? defaults.segments ?? currentSection.value.items,
    activeSegment: live?.activeSegment || mobileNav.pageKey,
    onSelectSegment: live?.onSelectSegment ?? ((key) => selectPage(key)),
    layout: live?.layout || defaults.layout || "normal",
    // 未用 ScPage 的页面没有 body padding，由宿主补一份；迁移后该字段即可删除。
    padding: !live && !!defaults.padding,
  };
});

const showSegments = computed(
  () => !immersive.value && !isChildPage.value && meta.value.segments.length > 1,
);

// 根页系统返回时的退出确认：确认框本身由 ScDialog 接管返回键，
// 再次按返回 = 关闭确认框（取消退出），不会递归弹出或直接退出。
const exitConfirm = ref(false);
const exiting = ref(false);

function confirmExit() {
  if (exiting.value) return;
  exiting.value = true;
  quitApp();
}

// 顶栏返回按钮：先关最上层弹层/编辑态，再直接返回上一个页面；
// 目录上移等 navigation 消费方只归系统返回键，避免顶栏返回被困在子目录里。
// 不改 goBack() 本身——根页返回 false 时系统返回键还要弹退出确认。
function onAppBarBack() {
  if (consumeOverlayBack()) return;
  if (goBack()) return;
  selectSection(currentSection.value);
}

// 沉浸式查看器页的 Esc 返回；视频播放器全屏时由其自身优先处理。
function onKeydown(event) {
  if (event.defaultPrevented || document.body.dataset.viewerFullscreen === "1") {
    return;
  }
  if (event.key === "Escape" && immersive.value && isChildPage.value) {
    event.preventDefault();
    goBack();
  }
}

// Android 系统返回：先让最上层弹层消费（管理器栈），再走二级页返回栈，
// 分区根页未消费则弹退出确认；始终返回 true，避免原生 fallback 把应用藏到后台。
function onSystemBack() {
  if (consumeBack()) return true;
  if (goBack()) return true;
  exitConfirm.value = true;
  return true;
}

// 通知栏点击后由原生调此钩子打开全屏播放页；返回值供原生判断页面是否已就绪。
function openAudioFromNotification() {
  goTo(PAGE_KEYS.audioPlayer);
  return true;
}

// 与桌面一致：启动后静默检测更新，发现新版本（未被跳过）时由全局对话框提示。
const { check: checkUpdate } = useUpdate();

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  window.__nasHandleBack = onSystemBack;
  window.__nasOpenAudioPlayer = openAudioFromNotification;
  void checkUpdate({ silent: true });
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  if (window.__nasHandleBack === onSystemBack) {
    delete window.__nasHandleBack;
  }
  if (window.__nasOpenAudioPlayer === openAudioFromNotification) {
    delete window.__nasOpenAudioPlayer;
  }
});
</script>

<template>
  <div class="mobile shell" data-platform="mobile">
    <!-- 宿主 chrome：appbar → 全局通知 → 分段，全部只渲染一次，页面零感知 -->
    <template v-if="!immersive">
      <ScAppBar
        :title="meta.title"
        :show-back="meta.showBack"
        :back="meta.back"
        :actions="meta.actions"
        @back="onAppBarBack"
      />
      <ScNoticeBar :items="globalNotices" />
      <nav v-if="showSegments" class="segments">
        <button
          v-for="item in meta.segments"
          :key="item.key"
          type="button"
          class="segment"
          :class="{ active: item.key === meta.activeSegment }"
          @click="meta.onSelectSegment(item.key)"
        >
          {{ $t(item.titleKey) }}
        </button>
      </nav>
    </template>

    <main class="host-body" :class="{ 'host-body--padded': meta.padding, immersive }">
      <!-- 分区页与二级页都会进缓存，限制数量避免查看器、大列表实例长期驻留 -->
      <KeepAlive :max="10">
        <component :is="currentPage.component" :key="currentPage.key" />
      </KeepAlive>
    </main>

    <!-- 底部标签只在四个分区首页显示；快捷入口/二级页作为独立页面，返回即可，不占导航 -->
    <nav v-if="!isChildPage && !immersive" class="tabbar">
      <button v-for="section in mobileSections" :key="section.key" type="button" class="tab"
        :class="{ active: section.key === currentSection.key }" @click="selectSection(section)">
        <ScIcon :name="section.icon" :size="22" />
        <span class="tab-label">{{ $t(section.titleKey) }}</span>
      </button>
    </nav>

    <!-- 底部安全区域 -->
    <div style="height: var(--inset-bottom);"></div>

    <ScToast />

    <ScSwipeHint />

    <UpdateDialog />

    <ScDialog v-model:open="exitConfirm" :title="$t('common.action.exit')">
      <p class="ap-hint">{{ $t("common.message.exit") }}</p>
      <template #actions>
        <ScButton @click="exitConfirm = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" :loading="exiting" :aria-busy="exiting" @click="confirmExit">
          {{ $t("common.action.confirm") }}
        </ScButton>
      </template>
    </ScDialog>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--bg);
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
  border-color: var(--sc-primary);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 600;
}

/* 页面容器：滚动由宿主统一承担，内边距交给 ScPage 的 layout 决定。 */
.host-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
}

/* 未使用 ScPage 的遗留页（首页 / 搜索）由宿主补一份常规内边距。 */
.host-body--padded {
  padding: 12px 14px 16px;
}

/* 预览页：深色铺满可用区，隐藏滚动条，内容由查看器自行管理 */
.host-body.immersive {
  overflow: hidden;
  background: var(--sc-immersive-bg);
}

.tabbar {
  display: flex;
  flex: none;
  height: var(--tabbar-height);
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

.tab-label {
  line-height: 1;
}

.tab.active {
  color: var(--sc-primary);
  font-weight: 600;
}
</style>
