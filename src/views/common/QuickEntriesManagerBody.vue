<!--
 * 快捷入口管理列表（双端共用，纯内容组件）：勾选首页显示项、置顶、上下移调整自定义顺序。
 * 由双端「全部应用」页管理态嵌入 ScPanel 的滚动内容区，提示条与操作栏由页面固定槽承载；
 * 包装方通过 expose 的 init / collect 获取与提交草稿，通过 update:selected 同步已选数量。
-->
<script setup>
import { computed, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";

const props = defineProps({
  entries: { type: Array, default: () => [] },
});

const emit = defineEmits(["update:selected"]);

const draft = ref([]);
const selectedCount = computed(() => draft.value.filter((item) => item.visible !== false).length);
watch(selectedCount, (count) => emit("update:selected", count), { immediate: true });

function init() {
  // 列表顺序由 resolveEntries({ all: true, sort: "custom" }) 提供（置顶优先 + 自定义顺序 + 内置兜底）。
  draft.value = props.entries.map((item) => ({ ...item }));
}

function collect() {
  return draft.value.map((item, index) => ({
    code: item.code,
    visible: item.visible !== false,
    pinned: Boolean(item.pinned),
    sortOrder: index,
  }));
}

function move(index, offset) {
  const next = index + offset;
  if (next < 0 || next >= draft.value.length) return;
  const list = [...draft.value];
  [list[index], list[next]] = [list[next], list[index]];
  draft.value = list;
}

defineExpose({ init, collect });
</script>

<template>
  <div class="qm-list">
    <div v-for="(item, index) in draft" :key="item.code" class="qm-row">
      <button
        type="button"
        class="qm-check"
        :aria-label="$t('quick.manager.visible')"
        :aria-pressed="item.visible !== false"
        @click="item.visible = item.visible === false"
      >
        <ScIcon :name="item.visible !== false ? 'check_box_outline' : 'check_box_outline_blank'" :size="20" />
      </button>
      <span class="qm-icon"><ScIcon :name="item.icon" :size="20" /></span>
      <span class="qm-copy">
        <span class="qm-name">{{ $t(item.titleKey) }}</span>
        <span class="qm-usage">{{ $t("quick.manager.uses", { count: item.useCount || 0 }) }}</span>
      </span>
      <button
        type="button"
        class="qm-tool"
        :class="{ 'is-active': item.pinned }"
        :title="$t('quick.manager.pin')"
        :aria-label="$t('quick.manager.pin')"
        :aria-pressed="Boolean(item.pinned)"
        @click="item.pinned = !item.pinned"
      >
        <ScIcon name="push_pin" :size="18" :filled="Boolean(item.pinned)" />
      </button>
      <button
        type="button"
        class="qm-tool"
        :title="$t('common.action.prev')"
        :aria-label="$t('common.action.prev')"
        :disabled="index === 0"
        @click="move(index, -1)"
      >
        <ScIcon name="arrow_upward" :size="18" />
      </button>
      <button
        type="button"
        class="qm-tool"
        :title="$t('common.action.next')"
        :aria-label="$t('common.action.next')"
        :disabled="index === draft.length - 1"
        @click="move(index, 1)"
      >
        <ScIcon name="arrow_downward" :size="18" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.qm-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.qm-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 48px;
  padding: 6px 8px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
}

.qm-check,
.qm-tool {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.qm-check:hover,
.qm-tool:hover:not(:disabled) {
  background: var(--sc-primary-soft);
  color: var(--sc-primary-strong);
}

.qm-tool.is-active {
  color: var(--sc-primary);
}

.qm-tool:disabled {
  opacity: 0.35;
  cursor: default;
}

.qm-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary-strong);
}

.qm-copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
}

.qm-name {
  overflow: hidden;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.qm-usage {
  color: var(--sc-on-surface-variant);
  font-size: 11px;
}
</style>
