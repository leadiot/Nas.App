<!--
 * ScPage —— sc 体系的页面壳（等价于一个 Activity / 一屏）。
 *
 * 设计取舍（相对旧式桌面页头 + 移动 Teleport appbar 的关键差异）：
 *   1. 一套组件，两端通过 data-platform 做外观差异：桌面是「文档式页头 + 内容」，
 *      移动是「品牌色 appbar（返回 + 标题 + actions）+ 分段 + 内容」。
 *   2. 标题来源采用方案 A：每页显式传 title；移动端未传时兜底读取导航动态标题，
 *      兼容查看器等由 mobileNav 管理标题的页面。
 *   3. 移动端 appbar 与分段栏内聚在页面自身，替代旧的 Teleport → #mobile-appbar-actions，
 *      因此页面即 Activity，弹层由 ScDialog 单独负责，职责不再交叉。
 *   4. 本组件不接管 touch 手势；左滑操作由 ScSwipeRow 负责。
 *
 * layout：
 *   normal    常规页（移动端 body 有内边距）
 *   fill      列表/表格为主体，body 占满剩余高度且内部滚动
 *   flush     贴边（去掉 body 内边距，供全宽列表）
 *   immersive 沉浸式（无 appbar/页头/分段，全屏，如查看器）
 -->
<script setup>
import { computed } from "vue";
import { isMobile } from "@/platform";
import { t } from "@/i18n";
import ScIcon from "./ScIcon.vue";
import { consumeBack } from "@/composables/useBackHandler";
import { currentPage, currentSection, goBack, mobileNav, selectPage, selectSection } from "@/mobileNav";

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
const showAppbar = computed(() => mobile.value && !immersive.value);
const showHeader = computed(() => !mobile.value && !immersive.value);

/** 标题：优先显式 prop；移动端再依次回退动态标题、当前页 i18n 标题。 */
const displayTitle = computed(() => {
  if (props.title) return props.title;
  if (mobile.value && mobileNav.titleOverride) return mobileNav.titleOverride;
  if (mobile.value && currentPage.value?.titleKey) return t(currentPage.value.titleKey);
  return props.title;
});

/** 返回按钮：显式 back 优先；未指定时仅移动端二级页（有返回栈）显示。 */
const showBack = computed(() => {
  if (typeof props.back === "boolean") return props.back;
  if (props.back === undefined) return mobile.value && mobileNav.history.length > 0;
  return true;
});

function onBack() {
  if (typeof props.back === "function") {
    props.back();
    return;
  }
  emit("back");
  if (!showBack.value || !mobile.value) return;
  // 与 MobileLayout.onSystemBack 对齐：最上层弹层 / 子视图先消费，再走二级页返回栈。
  // app 页把编辑、详情、多选等注册进 useBackHandler，顶栏返回必须先关掉这些子状态，
  // 不能绕过它们直接离开页面（也避免跳过编辑器的未保存确认）。
  if (consumeBack()) return;
  if (goBack()) return;
  // 返回栈为空（导航状态被重建、页面直接成为当前页，或显式 back=true 时 history 尚未压栈）：
  // 回退到当前分区入口页，与 openMobilePage 的补栈兜底语义对齐，避免返回按钮变成死按钮。
  // 不改 goBack() 本身——MobileLayout 的系统返回键依赖它在根页返回 false 来弹退出确认。
  selectSection(currentSection.value);
}

/** 分段栏：移动端、非沉浸、非二级页；数据可显式传入或自动取当前分区。 */
const resolvedSegments = computed(() => {
  if (props.segments !== null) return props.segments;
  if (!props.useNavSegments) return [];
  return currentSection.value?.items ?? [];
});
const showSegments = computed(
  () =>
    showAppbar.value &&
    resolvedSegments.value.length > 1 &&
    mobileNav.history.length === 0,
);
const activeSeg = computed(() => props.activeSegment || mobileNav.pageKey);

function selectSegment(item) {
  emit("update:activeSegment", item.key);
  // 仅自动模式才真正切换导航；显式 segments 交给调用方处理事件。
  if (props.segments === null && props.useNavSegments) selectPage(item.key);
}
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
    <!-- 移动端 appbar：品牌色底 + 返回 + 标题 + 操作区 -->
    <header v-if="showAppbar" class="sc-page__appbar">
      <button
        v-if="showBack"
        type="button"
        class="sc-page__back"
        :aria-label="$t('common.back')"
        @click="onBack"
      >
        <ScIcon name="arrow-back" />
      </button>
      <h1 class="sc-page__title">{{ displayTitle }}</h1>
      <div class="sc-page__actions">
        <slot name="actions" />
      </div>
    </header>

    <!-- 桌面页头：标题 / 副标题 / 操作区 / 面包屑 -->
    <header v-else-if="showHeader" class="sc-page__header">
      <div class="sc-page__head-top">
        <div class="sc-page__heading">
          <h1>{{ displayTitle }}</h1>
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

    <!-- 移动端分段导航 -->
    <nav v-if="showSegments" class="sc-page__segments">
      <button
        v-for="item in resolvedSegments"
        :key="item.key"
        type="button"
        class="sc-page__segment"
        :class="{ active: item.key === activeSeg }"
        @click="selectSegment(item)"
      >
        {{ $t(item.titleKey) }}
      </button>
    </nav>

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
}

/* ===== 移动外观：品牌色 appbar ===== */
.sc-page__appbar {
  position: sticky;
  top: 0;
  z-index: 10;
  display: flex;
  align-items: center;
  flex: none;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) var(--sc-space-4) 0;
  background: var(--sc-secondary);
  /* 品牌底的前景必须与 brand 配对；用 --sc-on-primary 会在深色主题下取到深色字 */
  color: var(--sc-on-secondary);
}

.sc-page__back {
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
  color: inherit;
}

.sc-page__back svg {
  width: 22px;
  height: 22px;
}

.sc-page__back:active {
  background: rgba(255, 255, 255, 0.16);
}

.sc-page__title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: var(--sc-font-xl);
  font-weight: 500;
  letter-spacing: 0.2px;
  color: inherit;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 移动端 actions 里的 appbar 工具按钮在品牌底上强制浅色前景，与旧 .appbar-btn 对齐。
   只取直接子级：ScPopupMenu 根是 div、触发按钮与弹出菜单项都是孙级，不会被染成浅色；
   组件自持 --sc-on-secondary 浅色图标 + --sc-surface 浅底 / --sc-on-surface 深色菜单项，
   避免白底白字导致菜单看起来全是空白。 */
.sc-page--mobile .sc-page__actions > :deep(button) {
  color: var(--sc-on-secondary);
}

/* ===== 移动端分段 ===== */
.sc-page__segments {
  position: sticky;
  top: calc(56px + var(--inset-top));
  z-index: 9;
  display: flex;
  flex: none;
  gap: var(--sc-space-2);
  padding: var(--sc-space-2) var(--sc-space-3);
  overflow-x: auto;
  border-bottom: 1px solid var(--sc-outline);
  background: var(--sc-surface-variant);
}

.sc-page__segments::-webkit-scrollbar {
  height: 0;
}

.sc-page__segment {
  flex: none;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-pill);
  background: var(--sc-surface);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

.sc-page__segment.active {
  border-color: var(--sc-primary);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 600;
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

.sc-page__body--fill {
  flex: 1;
  min-height: 0;
}

/* 贴边与沉浸：去掉内边距 */
.sc-page--flush > .sc-page__body,
.sc-page--immersive > .sc-page__body {
  padding: 0;
}

/* 移动端：appbar 与内容紧贴，间距统一由 .sc-page__body 的 padding 提供。
   根级 gap 会露出 .view 的 --bg 页面底色，在品牌色顶栏与内容（白色 ScPanel / 卡片列表）
   之间形成一条浅灰空白带；normal 页还会与 body 的 padding-top 叠加成双倍间距。
   桌面页头与内容仍需要该 16px 间距，故只清零移动端，且不限定 layout——
   贴边/占满/常规各类移动端页面的间距都应由 body padding 单一来源控制。 */
.sc-page--mobile {
  gap: 0;
}

.sc-page--immersive {
  height: 100%;
  gap: 0;
  overflow: hidden;
  background: #171a20;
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
