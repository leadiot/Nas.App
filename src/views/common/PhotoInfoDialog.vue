<!-- 公共照片信息独立对话框：只展示后台解析结果与 EXIF，标签/备注在查看器信息侧栏或各自窗口维护。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import PhotoInfoContent from "./PhotoInfoContent.vue";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  item: { type: Object, default: null },
});
const emit = defineEmits(["viewLocation", "viewPerson", "locateDir"]);
</script>

<template>
  <ScDialog
    v-model:open="open"
    :title="$t('photo.info.title')"
    width="min(420px, calc(100vw - 32px))"
    @close="open = false"
  >
    <div class="pi-body">
      <PhotoInfoContent
        :item="props.item"
        @view-location="(payload) => emit('viewLocation', payload)"
        @view-person="() => emit('viewPerson')"
        @locate-dir="(item) => emit('locateDir', item)"
      />
    </div>

    <template #actions>
      <ScButton type="primary" @click="open = false">{{ $t("common.action.close") }}</ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.pi-body {
  max-height: 62vh;
  overflow-y: auto;
}
</style>
