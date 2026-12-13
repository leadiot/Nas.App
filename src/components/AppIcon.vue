<!--
 * 兼容别名：图标组件已统一更名为 ScIcon（sc 前缀体系）。
 * 保留本文件仅为兜底任何未迁移的动态引用；新代码请直接使用 @/components/ScIcon.vue。
-->
<script setup>
import ScIcon from "./ScIcon.vue";

defineProps({
  name: { type: String, required: true },
});
</script>

<template>
  <ScIcon :name="name" />
</template>
