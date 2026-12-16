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
 * 折叠：items 数量超过 maxItems 时保留「首级 + 末 (maxItems-1) 级」，中间用
 *   gapLabel（默认 …）占位；阈值内全部显示。默认 maxItems=3，即「首级 + 父级 +
 *   当前级」——既能一键回根，也能快速返回上级。省略项不可点，可见层级照常派发 @select。
 *   maxItems="0" 表示永不折叠（桌面宽屏 / 需点击任意中间层级返回时）。
 *
 * 具名插槽 leading / trailing：分别摆在最前与最后，供调用方放「返回上级 / 回根目录」
 *   等导航按钮。组件只提供位置与 .sc-breadcrumb__nav 统一样式，按钮的图标/文案/
 *   点击目标由调用方决定（首页=回根、返回=回上级均属目录级语义，不在此内聚）。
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
  /** 层级数超过该值时折叠中间，保留首级 + 末 (maxItems-1) 级；默认 3（首 + 父 + 当前），传 0 表示永不折叠 */
  maxItems: { type: Number, default: 3 },
  /** 折叠占位文本 */
  gapLabel: { type: String, default: "…" },
});

const emit = defineEmits(["select"]);

/**
 * 折叠规则内聚：阈值内全显；超出则「首级 + 省略 + 末 (maxItems-1) 级」。
 * 默认 maxItems=3 → 首级（一键回根）+ 省略 + 父级（快速返回上级）+ 当前级。
 * 末级始终保留，确保当前位置可见；首级保留作为可一键回根的锚点。
 */
const visibleItems = computed(() => {
  const list = props.items;
  if (props.maxItems === 0 || list.length <= props.maxItems) {
    return list;
  }
  // 除首级外保留的末尾层级数（至少 1 级，保证当前层可见）
  const tail = Math.max(1, props.maxItems - 1);
  return [
    list[0],
    { gap: true, label: props.gapLabel },
    ...list.slice(-tail),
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
  <nav v-if="items.length || $slots.leading || $slots.trailing" class="sc-breadcrumb" :aria-label="ariaLabel || undefined">
    <slot name="leading" />
    <template v-for="(item, i) in visibleItems" :key="item.gap ? 'gap' : (item.index ?? i)">
      <span v-if="i > 0" class="sc-breadcrumb__sep" aria-hidden="true">{{ separator }}</span>
      <span v-if="item.gap" class="sc-breadcrumb__gap">{{ item.label }}</span>
      <span v-else-if="item.disabled" class="sc-breadcrumb__gap">{{ item.label }}</span>
      <span v-else-if="item.current" class="sc-breadcrumb__current" aria-current="page">{{ item.label }}</span>
      <button v-else type="button" class="sc-breadcrumb__link" @click="select(item)">{{ item.label }}</button>
    </template>
    <slot name="trailing" />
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

<!-- leading / trailing 插槽内容由调用方渲染，scoped 样式无法命中，故用全局块。
     类名带 sc-breadcrumb__ 前缀；仅提供尺寸与命中区，图标/颜色继承由页面决定。 -->
<style>
.sc-breadcrumb__nav {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  margin: 0 2px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--sc-primary);
  cursor: pointer;
}

.sc-breadcrumb__nav:disabled {
  color: var(--sc-on-surface-hint);
  cursor: default;
}

.sc-breadcrumb__nav:active:not(:disabled) {
  background: rgb(0 0 0 / 8%);
}
</style>
