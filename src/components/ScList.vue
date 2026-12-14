<!--
 * ScList —— sc 体系列表容器。负责滚动、行间分隔，以及内建的加载态 / 空态。
 * 加载 / 空态文案默认取 common.loading / common.empty，可用 #loading / #empty 插槽覆盖。
 * 只做展示骨架，行内容由 ScListItem（variant=rows）或 ScCard（variant=cards）提供；
 * 业务（图标、打开逻辑、文案）留在页面。cards 形态只负责容器透明与卡片间隙，
 * 圆角 / 描边 / 阴影仍归 ScCard，避免把 ScListItem 改造成卡片。
 -->
<script setup>
import ScIcon from "./ScIcon.vue";

defineProps({
  /** 加载中：显示内建加载态，替代默认槽 */
  loading: { type: Boolean, default: false },
  /** 空数据：显示内建空态，替代默认槽 */
  empty: { type: Boolean, default: false },
  /** 行间显示分隔线（cards 形态下忽略） */
  divided: { type: Boolean, default: true },
  /** 列表形态：rows 连续行 + 分隔线；cards 独立卡片 + 间隙（行用 ScCard） */
  variant: {
    type: String,
    default: "rows",
    validator: (v) => ["rows", "cards"].includes(v),
  },
  /** 最大高度，超出后纵向滚动（如首页最近文件 460px）；留空则不限制 */
  maxHeight: { type: String, default: "" },
  /** 空态图标名；传空字符串可隐藏图标 */
  emptyIcon: { type: String, default: "file" },
});
</script>

<template>
  <div
    class="sc-list"
    :class="{ 'sc-list--divided': divided && variant !== 'cards', 'sc-list--cards': variant === 'cards' }"
    :style="maxHeight ? { maxHeight, overflowY: 'auto' } : undefined"
  >
    <div v-if="loading" class="sc-list__state">
      <slot name="loading">{{ $t("common.loading") }}</slot>
    </div>
    <div v-else-if="empty" class="sc-list__state sc-list__state--empty">
      <slot name="empty">
        <ScIcon v-if="emptyIcon" :name="emptyIcon" class="sc-list__state-icon" />
        <p>{{ $t("common.empty") }}</p>
      </slot>
    </div>
    <slot v-else />
  </div>
</template>

<style scoped>
.sc-list {
  min-width: 0;
  background: var(--sc-surface);
}

/* 相邻行之间加通栏分隔线；ScListItem 根节点会继承父级 scoped 标记，故可直接匹配 */
.sc-list--divided > * + * {
  border-top: 1px solid var(--sc-divider);
}

/* 卡片形态：容器透明、纵向留间隙，圆角/描边/阴影由行内的 ScCard 提供。
   与 rows 的「连续白底 + 分隔线」互斥，cards 时模板不再加 sc-list--divided。
   4px 上下内边距与迁移前的卡片容器一致，避免首尾卡片贴住滚动层边缘。 */
.sc-list--cards {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
  padding: var(--sc-space-1) 0;
  background: transparent;
}

.sc-list__state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--sc-space-2);
  min-height: 180px;
  padding: var(--sc-space-6);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-md);
  text-align: center;
}

/* 页面通过 #loading / #empty 插槽传入的 <p> 不带本组件 scoped 标记，需穿透去默认 margin */
.sc-list__state :deep(p) {
  margin: 0;
}

.sc-list__state-icon {
  width: 32px;
  height: 32px;
  color: var(--sc-on-surface-hint);
}
</style>
