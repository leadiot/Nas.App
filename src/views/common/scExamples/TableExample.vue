<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScTable from "@/components/ScTable.vue";

const selected = ref([]);

const columns = [
  { key: "name", label: "名称", minWidth: 160 },
  { key: "size", label: "大小", width: 110 },
  { key: "type", label: "类型", width: 100 },
];
const rows = [
  { id: 1, name: "照片.zip", size: "12.4 MB", type: "ZIP" },
  { id: 2, name: "旅行计划.md", size: "8 KB", type: "MD" },
  { id: 3, name: "会议录像.mp4", size: "326 MB", type: "MP4" },
  { id: 4, name: "记账表.xlsx", size: "54 KB", type: "XLSX" },
];

const code = `<script setup>
import { ref } from "vue";
import ScTable from "@/components/ScTable.vue";

const selected = ref([]);
const columns = [
  { key: "name", label: "名称", minWidth: 160 },
  { key: "size", label: "大小", width: 110 },
];
const rows = [
  { id: 1, name: "照片.zip", size: "12.4 MB" },
  { id: 2, name: "旅行计划.md", size: "8 KB" },
];
<\/script>

<template>
  <!-- 列定义 columns + 数据 rows；v-model 接收选中行 key -->
  <ScTable
    :columns="columns"
    :rows="rows"
    row-key="id"
    v-model="selected"
    :selectable="true"
    @row-click="(row) => console.log(row)"
  />
</template>`;

const propsInfo = [
  { name: "columns", type: "Array", default: "必填", desc: "列定义 [{ key, label, width?, minWidth? }]" },
  { name: "rows", type: "Array", default: "必填", desc: "数据行数组" },
  { name: "rowKey", type: "string", default: "id", desc: "行唯一键字段" },
  { name: "v-model", type: "Array", default: "[]", desc: "选中行 key 集合" },
  { name: "selectable", type: "boolean", default: "true", desc: "是否显示选择列" },
  { name: "clickable", type: "boolean", default: "false", desc: "行是否可点击高亮" },
  { name: "loading", type: "boolean", default: "false", desc: "加载态" },
  { name: "emptyText", type: "string", default: '""', desc: "空数据文案" },
  { name: "@row-click / @row-dblclick", type: "event", default: "—", desc: "行点击 / 双击" },
];
</script>

<template>
  <ScExampleBlock
    title="ScTable"
    :description="`桌面端列表组件（sc 前缀样式），columns 定义列、rows 提供数据，配色走 sc 令牌。已选中 ${selected.length} 行。`"
    :code="code"
    :props-info="propsInfo"
  >
    <ScTable
      :columns="columns"
      :rows="rows"
      row-key="id"
      v-model="selected"
      :selectable="true"
      style="width: 100%"
    />
  </ScExampleBlock>
</template>
