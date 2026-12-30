<!-- 移动同名冲突覆盖确认弹层（桌面 / 移动端共用）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

defineProps({
  open: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  names: { type: Array, default: () => [] },
});

const emit = defineEmits(["confirm", "cancel"]);
</script>

<template>
  <ScDialog :open="open" :title="$t('files.remote.overwriteTitle')" @close="emit('cancel')">
    <p class="dialog-text">{{ $t("files.remote.overwriteMessage") }}</p>
    <ul v-if="names.length" class="conflict-names">
      <li v-for="name in names" :key="name">{{ name }}</li>
    </ul>
    <template #actions>
      <ScButton :disabled="busy" @click="emit('cancel')">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="busy" :loading="busy" :aria-busy="busy"
        @click="emit('confirm')">
        {{ $t("common.action.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.conflict-names {
  max-height: 160px;
  overflow-y: auto;
  margin: 8px 0 0;
  padding-left: 18px;
  font-size: 13px;
  color: var(--sc-on-surface-variant);
}
</style>
