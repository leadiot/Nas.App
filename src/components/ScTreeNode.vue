<!--
 * ScTreeNode —— ScTree 的递归行节点。只负责展示与事件上抛，
 * 展开状态 / 子节点缓存 / 加载逻辑全部由 ScTree 容器持有，避免每级实例各存一份状态。
 -->
<script setup>
import { computed } from "vue";
import ScButton from "./ScButton.vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  node: { type: Object, required: true },
  depth: { type: Number, default: 0 },
  expandedMap: { type: Object, required: true },
  stateMap: { type: Object, required: true },
  selectedId: { type: String, default: "" },
  busy: { type: Boolean, default: false },
  indent: { type: Number, default: 16 },
  isSelectable: { type: Function, default: () => true },
  nodeLabel: { type: Function, default: null },
});

const emit = defineEmits(["toggle", "select", "load-more"]);

const key = computed(() => String(props.node?.key ?? props.node?.id ?? ""));
const expanded = computed(() => Boolean(props.expandedMap[key.value]));
const state = computed(() => props.stateMap[key.value] || null);
const selected = computed(() => Boolean(props.selectedId) && props.selectedId === key.value);
const selectable = computed(() => props.isSelectable(props.node));
const label = computed(() =>
  props.nodeLabel
    ? props.nodeLabel(props.node)
    : (props.node.label || props.node.name || ""),
);
</script>

<template>
  <div class="sc-tree-node">
    <div class="sc-tree-node__row" :style="{ paddingLeft: `${depth * indent}px` }">
      <button
        type="button"
        class="sc-tree-node__toggle"
        :aria-expanded="expanded"
        @click="emit('toggle', node)"
      >
        <ScIcon name="chevron_right" :size="16"
          :class="{ 'sc-tree-node__chevron--expanded': expanded }" />
      </button>
      <ScIcon name="folder" :size="18" color="var(--sc-highlight)" />
      <button
        type="button"
        class="sc-tree-node__label"
        :class="{ 'sc-tree-node__label--selected': selected }"
        :disabled="!selectable || busy"
        @click="emit('select', node)"
      >
        <span class="sc-tree-node__text">{{ label }}</span>
        <ScIcon v-if="selected" name="radio_button_checked" :size="16"
          color="var(--sc-primary)" />
        <ScIcon v-else-if="selectable" name="radio_button_unchecked" :size="16"
          color="var(--sc-on-surface-hint)" />
      </button>
    </div>
    <div v-if="expanded" class="sc-tree-node__children">
      <div v-if="state?.loading && !state?.items?.length" class="sc-tree-node__hint">
        {{ $t("common.state.loading") }}
      </div>
      <ScTreeNode
        v-for="child in state?.items || []"
        :key="child.id"
        :node="child"
        :depth="depth + 1"
        :expanded-map="expandedMap"
        :state-map="stateMap"
        :selected-id="selectedId"
        :busy="busy"
        :indent="indent"
        :is-selectable="isSelectable"
        :node-label="nodeLabel"
        @toggle="(n) => emit('toggle', n)"
        @select="(n) => emit('select', n)"
        @load-more="(n) => emit('load-more', n)"
      />
      <ScButton
        v-if="state?.hasMore"
        class="sc-tree-node__more"
        text
        :disabled="state.loading || busy"
        :loading="state.loading"
        @click="emit('load-more', node)"
      >
        {{ $t("common.action.loadMore") }}
      </ScButton>
    </div>
  </div>
</template>

<style scoped>
.sc-tree-node__row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 34px;
  padding-right: var(--sc-space-2);
  border-radius: 6px;
}

.sc-tree-node__row:hover {
  background: var(--sc-surface-container-low);
}

.sc-tree-node__toggle {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 28px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.sc-tree-node__chevron--expanded {
  transform: rotate(90deg);
}

.sc-tree-node__label {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-2);
  min-height: 30px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.sc-tree-node__label:disabled {
  color: var(--sc-on-surface-hint);
  cursor: not-allowed;
}

.sc-tree-node__text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-tree-node__label--selected .sc-tree-node__text {
  color: var(--sc-primary);
  font-weight: 600;
}

.sc-tree-node__hint {
  padding: 4px 0 4px 24px;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.sc-tree-node__more {
  margin-left: 24px;
}
</style>
