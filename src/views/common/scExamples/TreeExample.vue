<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScTree from "@/components/ScTree.vue";

const PAGE_SIZE = 2;
const TREE = {
  "root-public": [
    { id: "docs", name: "文档", children: [
      { id: "docs-a", name: "合同" },
      { id: "docs-b", name: "报表" },
      { id: "docs-c", name: "归档" },
    ] },
    { id: "media", name: "媒体", children: [
      { id: "media-a", name: "照片" },
    ] },
  ],
  "root-devices": [
    { id: "pc-01", name: "PC-01", readonly: true, children: [
      { id: "pc-01-backup", name: "Backup" },
      { id: "pc-01-share", name: "Share" },
      { id: "pc-01-tmp", name: "Temp" },
    ] },
  ],
};

const roots = ref([
  { id: "root-public", name: "公共空间 / 根目录" },
  { id: "root-devices", name: "设备空间 / 根目录" },
]);
const selectedId = ref("");

// 模拟服务端按父节点分页返回直接子目录
async function loadChildren(node, page) {
  await new Promise((resolve) => setTimeout(resolve, 250));
  const all = TREE[node.id] || [];
  const start = (page - 1) * PAGE_SIZE;
  const items = all.slice(start, start + PAGE_SIZE).map((item) => ({
    id: item.id,
    name: item.name,
    readonly: Boolean(item.readonly),
    path: `/${node.id}/${item.id}`,
  }));
  return { items, total: all.length, hasMore: start + items.length < all.length };
}

function isSelectable(node) {
  return !node.readonly;
}

const code = `<script setup>
import ScTree from "@/components/ScTree.vue";

const selectedId = ref("");
// loadChildren(node, page) => Promise<{ items, total, hasMore }>
// 由调用方按空间 / 权限构造顶层 nodes
<\/script>

<template>
  <ScTree
    v-model:selected-id="selectedId"
    :nodes="roots"
    :load-children="loadChildren"
    :is-selectable="isSelectable"
    @error="onError"
  />
</template>`;

const propsInfo = [
  { name: "nodes", type: "array", default: "[]", desc: "顶层节点数组，由调用方按空间 / 分组构造" },
  { name: "selectedId", type: "string (v-model)", default: '""', desc: "当前选中的节点 id" },
  { name: "loadChildren", type: "function", default: "必填", desc: "(node, page) => Promise<{ items, total, hasMore }>，按需懒加载直接子节点" },
  { name: "isSelectable", type: "function", default: "() => true", desc: "节点是否可选；不可选节点仍可展开" },
  { name: "nodeLabel", type: "function", default: "null", desc: "覆盖节点展示文案" },
  { name: "width", type: "string", default: "—", desc: "树可视宽度，留空由容器决定" },
  { name: "height", type: "string", default: "320px", desc: "树可视高度，超出后内部纵向滚动" },
  { name: "indent", type: "number", default: "16", desc: "每层缩进像素" },
  { name: "@select / @error", type: "event", default: "—", desc: "选中节点 / 子节点加载失败（交由调用方按状态键渲染错误）" },
];
</script>

<template>
  <ScExampleBlock
    title="ScTree"
    description="通用懒加载树（单选）。容器统一持有展开态与子节点缓存，ScTreeNode 仅做递归展示与事件上抛；每层按需分页拉取直接子节点，适用于数十万文件级别的远端目录选择。不可选节点（如设备终端一级目录）仍可展开进入下一层。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="tree-demo">
      <ScTree
        v-model:selected-id="selectedId"
        :nodes="roots"
        :load-children="loadChildren"
        :is-selectable="isSelectable"
      />
      <p class="tree-demo__hint">选中：{{ selectedId || "—" }}（PC-01 不可选但可展开）</p>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.tree-demo {
  width: 100%;
  max-width: 420px;
}
.tree-demo__hint {
  margin: 8px 0 0;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-hint);
}
</style>
