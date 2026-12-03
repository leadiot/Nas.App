<!-- 音频库（桌面端）：对应移动端 DocAudio。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.AUDIO" viewer="audio" />
</template>
