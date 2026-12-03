<!-- 文本文档库（桌面端）：对应移动端 DocText。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.TEXT" viewer="text" />
</template>
