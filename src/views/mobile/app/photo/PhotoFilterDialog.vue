<!-- 移动端智能筛选全屏页：映射 /NasDocImage/Pages 的现成筛选参数。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import { reactive, watch } from "vue";
import { emptyPhotoFilter, hasActiveFilter } from "@/composables/usePhotoLibrary";

const open = defineModel("open", { type: Boolean, default: false });
const props = defineProps({
  filter: { type: Object, default: () => emptyPhotoFilter() },
});
const emit = defineEmits(["apply", "reset"]);

const form = reactive(emptyPhotoFilter());

watch(
  () => props.filter,
  (value) => {
    Object.assign(form, emptyPhotoFilter(), value);
    form.fromSize = value.fromSize ? Math.round(value.fromSize / 1024) : null;
    form.toSize = value.toSize ? Math.round(value.toSize / 1024) : null;
  },
  { deep: true, immediate: true },
);

function apply() {
  emit("apply", {
    startDate: form.startDate,
    endDate: form.endDate,
    formats: form.formats,
    ratios: form.ratios,
    colors: form.colors,
    fromSize: form.fromSize === "" || form.fromSize == null ? null : Number(form.fromSize) * 1024,
    toSize: form.toSize === "" || form.toSize == null ? null : Number(form.toSize) * 1024,
    order: form.order,
    prop: form.order && form.order !== "name" ? "shoot_time" : "",
  });
  open.value = false;
}

function reset() {
  Object.assign(form, emptyPhotoFilter());
  emit("reset");
  open.value = false;
}
</script>

<template>
  <ScFullscreenDialog v-model:open="open" :title="$t('photo.filter.title')">
    <div class="mf-body">
      <label class="mf-field">
        <span>{{ $t("photo.filter.startDate") }}</span>
        <input v-model="form.startDate" type="date" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.endDate") }}</span>
        <input v-model="form.endDate" type="date" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.format") }}</span>
        <input v-model="form.formats" type="text" placeholder="JPG, PNG" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.ratio") }}</span>
        <input v-model="form.ratios" type="text" placeholder="16:9, 4:3" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.colors") }}</span>
        <input v-model="form.colors" type="text" placeholder="#RRGGBB" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.fromSize") }}</span>
        <input v-model="form.fromSize" type="number" min="0" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.toSize") }}</span>
        <input v-model="form.toSize" type="number" min="0" />
      </label>
      <label class="mf-field">
        <span>{{ $t("photo.filter.order") }}</span>
        <select v-model="form.order">
          <option value="">{{ $t("photo.filter.orderNewest") }}</option>
          <option value="asc">{{ $t("photo.filter.orderOldest") }}</option>
          <option value="name">{{ $t("photo.filter.orderName") }}</option>
        </select>
      </label>

      <div class="mf-actions">
        <ScButton @click="reset">{{ $t("photo.filter.reset") }}</ScButton>
        <ScButton type="primary" :disabled="!hasActiveFilter(form) && !form.fromSize && !form.toSize" @click="apply">
          {{ $t("photo.filter.apply") }}
        </ScButton>
      </div>
    </div>
  </ScFullscreenDialog>
</template>

<style scoped>
.mf-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 16px;
}

.mf-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.mf-field span {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.mf-field input,
.mf-field select {
  min-height: 40px;
  padding: 6px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 14px;
}

.mf-actions {
  display: flex;
  gap: 10px;
  margin-top: 8px;
}

.mf-actions :deep(.sc-button) {
  flex: 1;
}
</style>
