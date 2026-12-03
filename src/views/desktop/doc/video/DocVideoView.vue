<!-- 视频库（桌面端）：对应移动端 DocVideo。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.VIDEO" viewer="video" />
</template>
