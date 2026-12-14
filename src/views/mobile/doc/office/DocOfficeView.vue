<!-- 办公库：对应 Nas.Android views/doc/office/DocOfficeActivity（原生点击文件仅提示不支持）。 -->
<script setup>
import DocLibraryView from "../DocLibraryView.vue";
import { FILE_KIND } from "@/enums";
</script>

<template>
  <DocLibraryView :kind="FILE_KIND.OFFICE" viewer="unsupported" :title="$t('doc.office')" :back="true" />
</template>
