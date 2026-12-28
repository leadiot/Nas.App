<!-- 移动端照片信息独立全屏页：只展示后台解析结果与 EXIF，标签/备注在查看器信息侧栏或各自窗口维护。 -->
<script setup>
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import PhotoInfoContent from "./PhotoInfoContent.vue";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  item: { type: Object, default: null },
});
const emit = defineEmits(["viewLocation", "viewPerson", "locateDir"]);
</script>

<template>
  <ScFullscreenDialog v-model:open="open" :title="$t('photo.info.title')">
    <div class="mi-body">
      <PhotoInfoContent
        :item="props.item"
        @view-location="(payload) => emit('viewLocation', payload)"
        @view-person="() => emit('viewPerson')"
        @locate-dir="(item) => emit('locateDir', item)"
      />
    </div>
  </ScFullscreenDialog>
</template>

<style scoped>
.mi-body {
  padding: 16px;
}
</style>
