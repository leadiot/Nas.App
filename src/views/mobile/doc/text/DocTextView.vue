<!-- 文本库：对应 Nas.Android views/doc/text/DocTextActivity。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.TEXT" viewer="text" :title="$t('common.type.text')" :back="true" />
</template>
