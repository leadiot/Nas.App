<!--
 * ScPage —— sc 体系的内容页壳（等价于一个 Activity 的内容区）。
 *
 * 职责边界（宿主 chrome 方案）：
 *   - 页面只「声明」自己：title / back / actions / segments / layout，
 *     真实移动端页面通过 usePageMeta 注册给宿主 MobileLayout；
 *   - appbar、分段栏、全局通知由宿主统一摆放一次，页面不再自持顶栏，
 *     避免全局通知夹在两层顶栏之间、或每页各渲染一份通知；
 *   - 桌面端仍由本组件渲染「文档式页头」；移动端只管内容与布局。
 *
 * layout：
 *   normal    常规页（移动端 body 有内边距）
 *   fill      列表/表格为主体，body 占满剩余高度且内部滚动
 *   flush     贴边（去掉 body 内边距，供全宽列表）
 *   immersive 沉浸式（无页头，全屏，如查看器）
 *
 * platform 显式传入时视为独立预览实例（ScDemo / PageExample），不向宿主注册，
 * 预览用的顶栏由示例自行组合 ScAppBar。
 -->
<script setup>
import { computed, useSlots } from "vue";
import { isMobile } from "@/platform";
import { t } from "@/i18n";
import { pageTitleOverride, usePageMeta } from "@/composables/pageMeta";
import { currentPage, currentSection, mobileNav, selectPage } from "@/mobileNav";

const props = defineProps({
  /** 页面标题（方案 A：每页传入）。移动端为空时回退到导航标题。 */
  title: { type: String, default: "" },
  /** 桌面页头副标题。 */
  description: { type: String, default: "" },
  /** 是否显示返回按钮：布尔强制；不传则移动端二级页自动显示。点击语义与系统返回键一致。 */
  back: { type: [Boolean, Function], default: undefined },
  /** 页面布局模式。 */
  layout: {
    type: String,
    default: "normal",
    validator: (v) => ["normal", "fill", "flush", "immersive"].includes(v),
  },
  /** 等价于 layout="fill" 的便捷写法（列表页常用）。 */
  fill: { type: Boolean, default: false },
  /** 强制平台外观：desktop / mobile；留空按 isMobile() 自动判定（ScDemo 预览用）。 */
  platform: { type: String, default: "" },
  /** 覆盖移动端分段数据；不传则自动读取当前分区。传 [] 可强制隐藏。 */
  segments: { type: Array, default: null },
  /** 当前分段 key（配合 segments 使用）。 */
  activeSegment: { type: String, default: "" },
  /** 附加到「内容区」（非根 section）的 class，供迁移页保留原有内容布局样式。 */
  bodyClass: { type: [String, Object, Array], default: "" },
  /** 是否从 mobileNav 自动读取分段；显式传 segments 时自动失效。 */
  useNavSegments: { type: Boolean, default: true },
});

const emit = defineEmits(["back", "update:activeSegment"]);

const mobile = computed(
  () =>
    props.platform === "mobile" ||
    (props.platform !== "desktop" && isMobile()),
);
const immersive = computed(() => props.layout === "immersive");
const effectiveFill = computed(() => props.fill || props.layout === "fill");
const showHeader = computed(() => !mobile.value && !immersive.value);
/** platform 显式传入 = ScDemo / PageExample 独立预览，不向宿主注册。 */
const preview = computed(() => props.platform !== "");

/** 标题：优先显式 prop；移动端再依次回退动态标题、当前页 i18n 标题。 */
const displayTitle = computed(() => {
  if (props.title) return props.title;
  if (mobile.value && pageTitleOverride.value) return pageTitleOverride.value;
  if (mobile.value && currentPage.value?.titleKey) return t(currentPage.value.titleKey);
  return props.title;
});

/** 返回按钮：显式 back 优先；未指定时仅移动端二级页（有返回栈）显示。 */
const showBack = computed(() => {
  if (typeof props.back === "boolean") return props.back;
  if (props.back === undefined) return mobile.value && mobileNav.history.length > 0;
  return true;
});

/** 分段数据：显式传入优先，否则自动取当前分区；是否显示由宿主统一判断。 */
const resolvedSegments = computed(() => {
  if (props.segments !== null) return props.segments;
  if (!props.useNavSegments) return [];
  return currentSection.value?.items ?? [];
});
const activeSeg = computed(() => props.activeSegment || mobileNav.pageKey);

const slots = useSlots();

/**
 * 真实移动端页面只注册元数据，appbar / 分段 / 全局通知由宿主渲染一次。
 * getMeta 在宿主的 computed 里调用，页面内 title、actions slot、loading 等
 * 响应式变化会自动触发宿主重渲染；KeepAlive 失活即让出 owner。
 */
usePageMeta(
  () => currentPage.value.key,
  () => ({
    title: displayTitle.value,
    showBack: showBack.value,
    back: typeof props.back === "function" ? props.back : null,
    actions: () => slots.actions?.() ?? null,
    segments: resolvedSegments.value,
    activeSegment: activeSeg.value,
    layout: props.layout,
    onSelectSegment: (key) => {
      emit("update:activeSegment", key);
      // 仅自动模式才真正切换导航；显式 segments 交给调用方处理事件。
      if (props.segments === null && props.useNavSegments) selectPage(key);
    },
  }),
  () => mobile.value && !preview.value,
);
</script>

<template>
  <section
    class="sc-page"
    :class="[
      `sc-page--${layout}`,
      {
        'sc-page--fill': effectiveFill,
        'sc-page--mobile': mobile,
        'sc-page--desktop': !mobile,
        'sc-page--immersive': immersive,
      },
    ]"
    :data-platform="mobile ? 'mobile' : 'desktop'"
  >
    <!-- 移动端 appbar / 分段 / 全局通知由宿主 MobileLayout 统一渲染 -->
    <!-- 桌面页头：标题 / 副标题 / 操作区 / 面包屑 -->
    <header v-if="showHeader" class="sc-page__header">
      <div class="sc-page__head-top">
        <div class="sc-page__heading">
          <h1><slot name="title">{{ displayTitle }}</slot></h1>
          <p v-if="description">{{ description }}</p>
        </div>
        <div class="sc-page__actions">
          <slot name="actions" />
        </div>
      </div>
      <div v-if="$slots.breadcrumb" class="sc-page__breadcrumb">
        <slot name="breadcrumb" />
      </div>
    </header>

    <!-- 主体：具名 body 优先，未用则落到默认槽 -->
    <div
      class="sc-page__body"
      :class="[bodyClass, { 'sc-page__body--fill': effectiveFill }]"
    >
      <slot name="body">
        <slot />
      </slot>
    </div>

    <!-- 底栏 -->
    <footer v-if="$slots.footer" class="sc-page__footer">
      <slot name="footer" />
    </footer>
  </section>
</template>

<style scoped>
.sc-page {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-4);
}

/* ===== 桌面外观：文档式页头 ===== */
.sc-page__header {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: var(--sc-space-3);
}

.sc-page__head-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--sc-space-4);
}

.sc-page__heading h1 {
  font-size: var(--sc-font-xl);
  font-weight: 600;
}

.sc-page__heading p {
  margin-top: 2px;
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface-variant);
}

.sc-page__breadcrumb {
  display: flex;
  min-width: 0;
}

/* 两端操作区通用 */
.sc-page__actions {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  flex-wrap: wrap;
}

/* ===== 主体 ===== */
.sc-page__body {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-4);
}

/* 移动端常规页沿用旧 .view 的内边距，使迁移前后视觉一致 */
.sc-page--mobile.sc-page--normal > .sc-page__body {
  padding: var(--sc-space-3) var(--sc-space-4) var(--sc-space-4);
}

/* 双端 fill 布局的内容滚动层：页头/页脚固定，仅 body 内部滚动，
   宿主 .view / .host-body 保留 overflow-y:auto 仅作非 fill 页的兜底。 */
.sc-page__body--fill {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
}

/* 贴边与沉浸：去掉内边距 */
.sc-page--flush > .sc-page__body,
.sc-page--immersive > .sc-page__body {
  padding: 0;
}

/* 移动端：宿主 appbar 与内容之间不留额外间距，页面内间距统一由
   .sc-page__body 的 padding 提供；桌面页头与内容仍保留根级 16px 间距。 */
.sc-page--mobile {
  gap: 0;
}

.sc-page--immersive {
  height: 100%;
  gap: 0;
  overflow: hidden;
  background: var(--sc-immersive-bg);
}

.sc-page--immersive > .sc-page__body {
  flex: 1;
  min-height: 0;
}

/* 占满模式：整页撑满可用高度 */
.sc-page--fill,
.sc-page--flush,
.sc-page--immersive {
  height: 100%;
  min-height: 0;
}

.sc-page__footer {
  display: flex;
  flex: none;
  align-items: center;
}
</style>
