<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScTag from "@/components/ScTag.vue";

const code = `<script setup>
import ScTag from "@/components/ScTag.vue";
<\/script>

<template>
  <!-- 语义色（默认 soft 浅底） -->
  <ScTag>默认</ScTag>
  <ScTag type="primary">主要</ScTag>
  <ScTag type="success">成功</ScTag>
  <ScTag type="warning">警告</ScTag>
  <ScTag type="danger">危险</ScTag>

  <!-- 外观变体 -->
  <ScTag type="primary" variant="solid">实心</ScTag>
  <ScTag type="primary" variant="outline">描边</ScTag>
  <ScTag type="primary" :round="false">方角</ScTag>
</template>`;

const propsInfo = [
  { name: "type", type: "default | primary | success | warning | danger | info", default: "default", desc: "语义色" },
  { name: "variant", type: "soft | solid | outline", default: "soft", desc: "浅底 / 填充 / 描边" },
  { name: "round", type: "boolean", default: "true", desc: "胶囊圆角" },
];
</script>

<template>
  <ScExampleBlock
    title="ScTag"
    description="sc 体系标签 / 徽标，对齐旧 .chip 的视觉，用于状态、分类与计数标记。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScTag>默认</ScTag>
    <ScTag type="primary">主要</ScTag>
    <ScTag type="success">成功</ScTag>
    <ScTag type="warning">警告</ScTag>
    <ScTag type="danger">危险</ScTag>
    <ScTag type="info">信息</ScTag>
    <ScTag type="primary" variant="solid">实心</ScTag>
    <ScTag type="success" variant="solid">实心</ScTag>
    <ScTag type="primary" variant="outline">描边</ScTag>
    <ScTag type="primary" :round="false">方角</ScTag>
  </ScExampleBlock>
</template>
