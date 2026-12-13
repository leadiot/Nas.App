<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

const open = ref(false);

const code = `<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

const open = ref(false);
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
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel）" },
  { name: "title", type: "string", default: '""', desc: "标题，也可用 #header 插槽" },
  { name: "width", type: "string", default: '""', desc: "自定义宽度（如 480px）" },
  { name: "closeOnMask", type: "boolean", default: "true", desc: "点击遮罩是否关闭" },
  { name: "default", type: "slot", default: "—", desc: "对话框内容" },
  { name: "actions", type: "slot", default: "—", desc: "底部操作区" },
  { name: "@close", type: "event", default: "—", desc: "请求关闭时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScDialog"
    description="sc 体系对话框，只负责对话框一致性（遮罩 / 标题 / 关闭语义 / 返回键），不接管 Activity 职责。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScButton type="primary" @click="open = true">打开对话框</ScButton>
    <ScDialog v-model:open="open" title="示例对话框">
      <p>ScDialog 只管理对话框本身：遮罩、标题、关闭按钮与返回键语义。</p>
      <p>页面跳转、压栈返回这类「Activity」职责由 ScPage 负责。</p>
      <template #actions>
        <ScButton @click="open = false">取消</ScButton>
        <ScButton type="primary" @click="open = false">确定</ScButton>
      </template>
    </ScDialog>
  </ScExampleBlock>
</template>
