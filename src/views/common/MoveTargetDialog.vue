<!-- 远端「移动到…」/「移入私密」目标目录选择对话框（桌面 / 移动端共用）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";

const targetId = defineModel("targetId", { type: String, default: "" });

defineProps({
  open: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  loading: { type: Boolean, default: false },
  loadingMore: { type: Boolean, default: false },
  hasMore: { type: Boolean, default: false },
  secretHint: { type: Boolean, default: false },
  title: { type: String, default: "" },
  dirs: { type: Array, default: () => [] },
  dirLabel: { type: Function, required: true },
});

const emit = defineEmits(["confirm", "close", "load-more", "unlock-secret"]);
</script>

<template>
  <ScDialog :open="open" :title="title || $t('files.remote.moveToTitle')" @close="emit('close')">
    <div v-if="loading" class="dialog-text">{{ $t("common.state.loading") }}</div>
    <div v-else class="move-dir-list">
      <label v-for="dir in dirs" :key="dir.id" class="move-dir-item">
        <input v-model="targetId" type="radio" name="move-target" :value="dir.id" />
        <span class="move-dir-name">{{ dirLabel(dir) }}</span>
      </label>
      <p v-if="!dirs.length" class="dialog-text">{{ $t("files.list.empty") }}</p>
      <ScButton v-if="hasMore" text :disabled="loadingMore || busy" :loading="loadingMore"
        @click="emit('load-more')">
        {{ $t("common.action.loadMore") }}
      </ScButton>
    </div>
    <p v-if="secretHint" class="move-secret-hint">
      {{ $t("files.private.moveToSecretTip") }}
      <ScButton text :disabled="busy" @click="emit('unlock-secret')">
        {{ $t("files.private.unlock") }}
      </ScButton>
    </p>
    <template #actions>
      <ScButton :disabled="busy" @click="emit('close')">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="primary" :disabled="busy || !targetId" :loading="busy" :aria-busy="busy"
        @click="emit('confirm')">
        {{ $t("common.action.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.move-dir-list {
  max-height: 260px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.move-dir-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-radius: 6px;
  cursor: pointer;
  font-size: 13px;
}

.move-dir-item:hover {
  background: var(--sc-surface-container-low);
}

.move-dir-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.move-secret-hint {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--sc-on-surface-variant);
}
</style>
