<!--
 * ScTree —— 通用懒加载树（单选目录 / 节点选择）。
 * 容器统一持有展开态与子节点缓存，节点递归渲染见 ScTreeNode；
 * 数据加载由调用方提供 loadChildren(node, page) => { items, total, hasMore }，
 * 组件不含业务请求、文案或路径规则，可直接复用于其它目录选择场景。
 -->
<script setup>
import { computed, reactive } from "vue";
import ScTreeNode from "./ScTreeNode.vue";

const selectedId = defineModel("selectedId", { type: String, default: "" });

const props = defineProps({
  /** 顶层节点（可为空；由调用方按空间/分组构造） */
  nodes: { type: Array, default: () => [] },
  busy: { type: Boolean, default: false },
  /** 树可视宽度（留空则由容器决定） */
  width: { type: String, default: "" },
  /** 树可视高度，超出后内部纵向滚动 */
  height: { type: String, default: "320px" },
  /** 每层缩进像素 */
  indent: { type: Number, default: 16 },
  /** 懒加载指定节点的第 page 页直接子节点 */
  loadChildren: { type: Function, required: true },
  /** 节点是否可选中；不可选节点仍可展开 */
  isSelectable: { type: Function, default: () => true },
  /** 节点展示文案覆盖 */
  nodeLabel: { type: Function, default: null },
});

const emit = defineEmits(["select", "error"]);

const treeStyle = computed(() => ({
  width: props.width || undefined,
  height: props.height || undefined,
  overflowY: "auto",
}));

const expandedMap = reactive({});
const stateMap = reactive({});

function nodeKey(node) {
  return String(node?.key ?? node?.id ?? "");
}

async function load(node, page) {
  const key = nodeKey(node);
  let entry = stateMap[key];
  if (!entry) {
    entry = reactive({ items: [], page: 0, hasMore: false, loading: false });
    stateMap[key] = entry;
  }
  if (entry.loading) return;
  entry.loading = true;
  try {
    const result = await props.loadChildren(node, page);
    const items = result?.items || [];
    entry.items = page === 1 ? items : [...entry.items, ...items];
    entry.hasMore = Boolean(result?.hasMore);
    entry.page = page;
  } catch (e) {
    emit("error", e);
  } finally {
    entry.loading = false;
  }
}

function toggle(node) {
  const key = nodeKey(node);
  if (expandedMap[key]) {
    expandedMap[key] = false;
    return;
  }
  expandedMap[key] = true;
  if (!stateMap[key]) load(node, 1);
}

function loadMore(node) {
  const key = nodeKey(node);
  const entry = stateMap[key];
  if (!entry || entry.loading || !entry.hasMore) return;
  load(node, entry.page + 1);
}

function select(node) {
  if (props.busy || !props.isSelectable(node)) return;
  selectedId.value = nodeKey(node);
  emit("select", node);
}

function reset() {
  for (const key of Object.keys(expandedMap)) delete expandedMap[key];
  for (const key of Object.keys(stateMap)) delete stateMap[key];
}

defineExpose({ reset });
</script>

<template>
  <div class="sc-tree" :style="treeStyle">
    <ScTreeNode v-for="node in nodes" :key="node.id" :node="node" :depth="0" :expanded-map="expandedMap"
      :state-map="stateMap" :selected-id="selectedId" :busy="busy" :indent="indent" :is-selectable="isSelectable"
      :node-label="nodeLabel" @toggle="toggle" @select="select" @load-more="loadMore" />
    <p v-if="!nodes.length" class="sc-tree__empty">{{ $t("common.state.empty") }}</p>
  </div>
</template>

<style scoped>
.sc-tree {
  min-width: 0;
  padding: var(--sc-space-1) 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-background);
}

.sc-tree__empty {
  margin: 0;
  padding: var(--sc-space-4);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
  text-align: center;
}
</style>
