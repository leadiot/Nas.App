<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";

const code = `<script setup>
import ScCard from "@/components/ScCard.vue";
<\/script>

<template>
  <ScCard hoverable>
    <template #header><strong>卡片标题</strong></template>
    卡片内容：圆角 + 描边 + 轻阴影，对齐 Android MaterialCardView。
    <template #footer>
      <!-- 底部操作区 -->
    </template>
  </ScCard>
</template>`;

const propsInfo = [
  { name: "hoverable", type: "boolean", default: "false", desc: "悬停时抬升阴影" },
  { name: "header", type: "slot", default: "—", desc: "卡片头部" },
  { name: "default", type: "slot", default: "—", desc: "卡片主体内容" },
  { name: "footer", type: "slot", default: "—", desc: "卡片底部操作区" },
];
</script>

<template>
  <ScExampleBlock
    title="ScCard"
    description="sc 体系卡片容器，圆角 + 描边 + 轻阴影，对齐 Android MaterialCardView。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScCard hoverable style="width: 240px">
      <template #header><strong>卡片标题</strong></template>
      <span>卡片内容区，可放任意结构与 Sc 组件。</span>
      <template #footer>
        <ScButton type="primary" size="small" block>操作</ScButton>
      </template>
    </ScCard>
    <ScCard style="width: 240px">
      <template #header><strong>静态卡片</strong></template>
      <span>不加 hoverable 时无悬停效果。</span>
    </ScCard>
  </ScExampleBlock>
</template>
