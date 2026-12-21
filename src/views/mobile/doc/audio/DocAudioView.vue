<!-- 音频库：对应 Nas.Android views/doc/audio/DocAudioActivity。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.AUDIO" viewer="audio" :title="$t('common.type.audio')" :back="true" />
</template>
