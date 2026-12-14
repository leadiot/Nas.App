<!--
 * ScList —— sc 体系列表容器。负责滚动、行间分隔，以及内建的加载态 / 空态。
 * 加载 / 空态文案默认取 common.loading / common.empty，可用 #loading / #empty 插槽覆盖。
 * 只做展示骨架，行内容由 ScListItem 提供；业务（图标、打开逻辑、文案）留在页面。
 -->
<script setup>
import ScIcon from "./ScIcon.vue";

defineProps({
  /** 加载中：显示内建加载态，替代默认槽 */
  loading: { type: Boolean, default: false },
  /** 空数据：显示内建空态，替代默认槽 */
  empty: { type: Boolean, default: false },
  /** 行间显示分隔线 */
  divided: { type: Boolean, default: true },
  /** 最大高度，超出后纵向滚动（如首页最近文件 460px）；留空则不限制 */
  maxHeight: { type: String, default: "" },
  /** 空态图标名；传空字符串可隐藏图标 */
  emptyIcon: { type: String, default: "file" },
});
</script>

<template>
  <div
    class="sc-list"
    :class="{ 'sc-list--divided': divided }"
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
