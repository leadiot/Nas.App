<!-- 远端「移动到…」/「移入私密」目标目录选择对话框（桌面 / 移动端共用，懒加载树）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScTree from "@/components/ScTree.vue";

const targetId = defineModel("selectedId", { type: String, default: "" });

defineProps({
  open: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  loading: { type: Boolean, default: false },
  title: { type: String, default: "" },
  nodes: { type: Array, default: () => [] },
  treeKey: { type: Number, default: 0 },
  /** 透传 ScTree 的可视高度（超出部分内部滚动），默认 320px */
  treeHeight: { type: String, default: "320px" },
  loadChildren: { type: Function, required: true },
  isSelectable: { type: Function, default: () => true },
  nodeLabel: { type: Function, default: null },
});

const emit = defineEmits(["confirm", "close", "tree-select", "tree-error"]);
</script>

<template>
  <ScDialog :open="open" :title="title || $t('files.remote.moveToTitle')" @close="emit('close')">
    <div v-if="loading" class="dialog-text">{{ $t("common.state.loading") }}</div>
    <ScTree
      v-else
      :key="treeKey"
      v-model:selected-id="targetId"
      :nodes="nodes"
      :busy="busy"
      :height="treeHeight"
      :load-children="loadChildren"
      :is-selectable="isSelectable"
      :node-label="nodeLabel"
      @select="(node) => emit('tree-select', node)"
      @error="(e) => emit('tree-error', e)"
    />
    <template #actions>
      <ScButton :disabled="busy" @click="emit('close')">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="busy || !targetId" :loading="busy" :aria-busy="busy"
        @click="emit('confirm')">
        {{ $t("common.action.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>
