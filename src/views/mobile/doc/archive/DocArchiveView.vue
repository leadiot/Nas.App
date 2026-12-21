<!-- 归档库：对应 Nas.Android views/doc/archive/DocArchiveActivity（原生点击文件仅提示不支持）。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.ARCHIVE" viewer="unsupported" :title="$t('common.type.archive')" :back="true" />
</template>
