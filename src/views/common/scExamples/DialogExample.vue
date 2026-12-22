<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

const open = ref(false);
const floatingOpen = ref(false);

const code = `<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

const open = ref(false);
const floatingOpen = ref(false);
<\/script>

<template>
  <ScButton type="primary" @click="open = true">打开对话框</ScButton>

  <!-- v-model:open 控制显隐；只负责对话框一致性，不接管 Activity -->
  <ScDialog v-model:open="open" title="示例对话框">
    <p>遮罩、标题、关闭语义由 ScDialog 统一管理。</p>
    <template #actions>
      <ScButton @click="open = false">取消</ScButton>
      <ScButton type="primary" @click="open = false">确定</ScButton>
    </template>
  </ScDialog>

  <!-- 非模态 + 关闭按钮 + 标题栏拖拽 + 点击外部关闭 -->
  <ScButton @click="floatingOpen = true">可拖拽非模态</ScButton>
  <ScDialog v-model:open="floatingOpen" title="可拖拽" :modal="false" draggable>
    <p>按住标题栏拖动；点击对话框外部或右上角 × 关闭。</p>
  </ScDialog>
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel）" },
  { name: "title", type: "string", default: '""', desc: "标题，也可用 #header 插槽" },
  { name: "width", type: "string", default: '""', desc: "自定义宽度（如 480px）" },
  { name: "modal", type: "boolean", default: "true", desc: "是否模态（false 时不显示遮罩、不阻断背景）" },
  { name: "showClose", type: "boolean", default: "true", desc: "标题栏是否显示关闭按钮" },
  { name: "closeOnMask", type: "boolean", default: "true", desc: "模态点遮罩 / 非模态点外部是否关闭" },
  { name: "draggable", type: "boolean", default: "false", desc: "是否允许按住标题栏拖动" },
  { name: "default", type: "slot", default: "—", desc: "对话框内容" },
  { name: "actions", type: "slot", default: "—", desc: "底部操作区" },
  { name: "@close", type: "event", default: "—", desc: "请求关闭时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScDialog"
    description="sc 体系对话框，只负责对话框一致性（模态 / 标题 / 关闭语义 / 拖拽 / 返回键），不接管 Activity 职责。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScButton type="primary" @click="open = true">打开对话框</ScButton>
    <ScDialog v-model:open="open" title="示例对话框">
      <p>ScDialog 只管理对话框本身：遮罩、标题、关闭语义与返回键。</p>
      <p>页面跳转、压栈返回这类「Activity」职责由 ScPage 负责。</p>
      <template #actions>
        <ScButton @click="open = false">取消</ScButton>
        <ScButton type="primary" @click="open = false">确定</ScButton>
      </template>
    </ScDialog>

    <ScButton @click="floatingOpen = true">可拖拽非模态</ScButton>
    <ScDialog v-model:open="floatingOpen" title="可拖拽" :modal="false" draggable>
      <p>按住标题栏拖动；点击对话框外部或右上角 × 关闭。</p>
    </ScDialog>
  </ScExampleBlock>
</template>
