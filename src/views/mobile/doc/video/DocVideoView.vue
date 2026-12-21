<!-- 视频库：对应 Nas.Android views/doc/video/DocVideoActivity。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.VIDEO" viewer="video" :title="$t('common.type.video')" :back="true" />
</template>
