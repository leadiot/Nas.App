<!--
 * ScBreadcrumb —— sc 体系路径导航（面包屑），用于文件 / 目录层级展示。
 *
 * 职责：负责「层级标签 + 中间层级折叠 + 分隔符 + 横向滚动 + 状态色」的展示与点击派发；
 *   不计算层级栈、不请求数据。调用方把要显示的完整层级映射为 items 即可，
 *   折叠规则内聚在组件，不再由页面 composable 各写一份。
 *
 * items: [{ label, index, current?, disabled? }]
 *   label    已翻译好的显示文本（含首层的「根目录」文案由调用方决定）
 *   index    点击时原样回传给 @select，通常对应层级栈下标
 *   current  当前层：渲染为不可点文本并加粗
 *   disabled 调用方自行禁用的项（组件内聚折叠产生的省略项不依赖此标记）
 *
 * 折叠：items 数量超过 maxItems 时只保留首尾两级，中间用 gapLabel（默认 …）占位；
 *   阈值内全部显示。省略项不可点，点击首尾仍照常派发 @select。
 *   maxItems="0" 表示永不折叠（桌面宽屏 / 需点击任意中间层级返回时）。
 *
 * $attrs 自动透传 class / style / aria-*，外层容器（ScPanel #header）自管
 * 背景、内边距与描边，组件不把页面布局写死。
 -->
<script setup>
import { computed } from "vue";

const props = defineProps({
  /** [{ label, index, current?, disabled? }]，完整层级，无需预先折叠 */
  items: { type: Array, default: () => [] },
  /** 层级之间的分隔符 */
  separator: { type: String, default: "/" },
  /** nav 的无障碍名称 */
  ariaLabel: { type: String, default: "" },
  /** 层级数超过该值时折叠中间层级，只保留首尾；默认 2，传 0 表示永不折叠 */
  maxItems: { type: Number, default: 2 },
  /** 折叠占位文本 */
  gapLabel: { type: String, default: "…" },
});

const emit = defineEmits(["select"]);

/**
 * 折叠规则内聚：阈值内全显；超出则「首级 + 省略 + 末级（当前层）」。
 * 末级始终保留，确保当前位置可见；首级保留作为可一键回根的锚点。
 */
const visibleItems = computed(() => {
  const list = props.items;
  if (props.maxItems === 0 || list.length <= props.maxItems) {
    return list;
  }
  return [
    list[0],
    { gap: true, label: props.gapLabel },
    list[list.length - 1],
  ];
});

function select(item) {
  if (item.disabled || item.current || item.gap) {
    return;
  }
  emit("select", item.index);
}
</script>

<template>
  <nav v-if="items.length" class="sc-breadcrumb" :aria-label="ariaLabel || undefined">
    <template v-for="(item, i) in visibleItems" :key="item.gap ? 'gap' : (item.index ?? i)">
      <span v-if="i > 0" class="sc-breadcrumb__sep" aria-hidden="true">{{ separator }}</span>
      <span v-if="item.gap" class="sc-breadcrumb__gap">{{ item.label }}</span>
      <span v-else-if="item.disabled" class="sc-breadcrumb__gap">{{ item.label }}</span>
      <span v-else-if="item.current" class="sc-breadcrumb__current" aria-current="page">{{ item.label }}</span>
      <button v-else type="button" class="sc-breadcrumb__link" @click="select(item)">{{ item.label }}</button>
    </template>
  </nav>
</template>

<style scoped>
.sc-breadcrumb {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  overflow-x: auto;
  white-space: nowrap;
}

.sc-breadcrumb::-webkit-scrollbar {
  height: 0;
}

.sc-breadcrumb__link,
.sc-breadcrumb__current,
.sc-breadcrumb__gap {
  flex: none;
  padding: 2px 0;
  font-size: 13px;
}

.sc-breadcrumb__link {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  cursor: pointer;
}

.sc-breadcrumb__current {
  color: var(--sc-on-surface);
  font-weight: 600;
}

.sc-breadcrumb__gap {
  color: var(--sc-on-surface-hint);
}

.sc-breadcrumb__sep {
  flex: none;
  padding: 0 2px;
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}
</style>
