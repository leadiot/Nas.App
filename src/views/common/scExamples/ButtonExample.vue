<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";

const code = `<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
<\/script>

<template>
  <!-- 语义色 -->
  <ScButton>默认</ScButton>
  <ScButton type="primary">主要</ScButton>
  <ScButton type="success">成功</ScButton>
  <ScButton type="danger">危险</ScButton>

  <!-- 外观变体 -->
  <ScButton type="primary" variant="plain">浅底</ScButton>
  <ScButton type="primary" variant="text">文字</ScButton>

  <!-- 尺寸与状态 -->
  <ScButton size="large">大号</ScButton>
  <ScButton size="small">小号</ScButton>
  <ScButton loading>加载中</ScButton>
  <ScButton disabled>禁用</ScButton>

  <!-- 圆角 / 圆形图标 -->
  <ScButton round>圆角</ScButton>
  <ScButton circle><ScIcon name="plus" /></ScButton>

  <!-- 图标按钮：等宽方形，可叠加 variant="text" 去掉描边 -->
  <ScButton icon><ScIcon name="columns" /></ScButton>
  <ScButton icon variant="text"><ScIcon name="close" /></ScButton>
  <ScButton block>块级</ScButton>
</template>`;

const propsInfo = [
  { name: "type", type: "default | primary | success | warning | danger | info", default: "default", desc: "语义色" },
  { name: "variant", type: "solid | plain | text", default: "solid", desc: "填充 / 浅底描边 / 纯文字" },
  { name: "size", type: "default | large | small", default: "default", desc: "尺寸" },
  { name: "icon", type: "boolean", default: "false", desc: "等宽方形图标按钮（30px / 6px 圆角），对齐旧 .icon-btn" },
  { name: "round / circle", type: "boolean", default: "false", desc: "胶囊圆角 / 正圆形按钮" },
  { name: "dashed / block", type: "boolean", default: "false", desc: "虚线描边 / 占满整行" },
  { name: "loading / disabled", type: "boolean", default: "false", desc: "加载态 / 禁用态" },
  { name: "nativeType", type: "string", default: "button", desc: "原生 button 的 type" },
];
</script>

<template>
  <ScExampleBlock
    title="ScButton"
    description="sc 体系按钮，对齐旧 .btn 的视觉与尺寸，语义色与状态统一走 sc 令牌。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScButton>默认</ScButton>
    <ScButton type="primary">主要</ScButton>
    <ScButton type="success">成功</ScButton>
    <ScButton type="warning">警告</ScButton>
    <ScButton type="danger">危险</ScButton>
    <ScButton type="info">信息</ScButton>
    <ScButton type="primary" variant="plain">浅底</ScButton>
    <ScButton type="primary" variant="text">文字</ScButton>
    <ScButton size="large">大号</ScButton>
    <ScButton size="small">小号</ScButton>
    <ScButton loading>加载中</ScButton>
    <ScButton disabled>禁用</ScButton>
    <ScButton round>圆角</ScButton>
    <ScButton circle><ScIcon name="plus" /></ScButton>
    <ScButton icon><ScIcon name="columns" /></ScButton>
    <ScButton icon variant="text"><ScIcon name="close" /></ScButton>
    <ScButton dashed>虚线</ScButton>
    <ScButton type="primary" block>块级按钮</ScButton>
  </ScExampleBlock>
</template>
