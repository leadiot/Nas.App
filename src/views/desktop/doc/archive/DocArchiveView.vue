<!-- 归档库（桌面端）：对应移动端 DocArchive，点击文件提示不支持。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.ARCHIVE" viewer="unsupported" />
</template>
