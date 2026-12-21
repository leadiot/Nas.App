<!-- 图片库：对应 Nas.Android views/doc/image/DocImageActivity。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.IMAGE" viewer="image" :title="$t('common.type.image')" :back="true" />
</template>
